//! Finger gestures own one axis and a stable scroll chain for their entire lifetime.
use bbui_core::{UiHitBox, UiInputEvent as Event, UiInputQueue, UiParent, UiPointerButton};
use bbui_layout::{UiLayoutResult, UiScroll, UiScrollWindow, consume_scroll_delta};
use bbui_widgets::{NumericField, RangeSlider, Slider};
use bevy::{
    ecs::message::MessageCursor,
    input::touch::{TouchInput, TouchPhase},
    prelude::*,
};
use std::collections::{HashMap, HashSet};

/// Logical pixels and seconds. Insert as a resource or override on an individual scroll pane.
#[derive(Resource, Clone, Copy, Debug)]
pub struct UiScrollPhysics {
    pub momentum: bool,
    /// Exponential velocity decay per second.
    pub friction: f32,
    pub minimum_speed: f32,
    pub maximum_speed: f32,
    pub drag_threshold: f32,
    /// Window-wide minimum hit span in unoccupied space.
    pub minimum_target: f32,
    pub long_press_seconds: f32,
}
impl Default for UiScrollPhysics {
    fn default() -> Self {
        Self {
            momentum: true,
            friction: 4.2,
            minimum_speed: 65.,
            maximum_speed: 6500.,
            drag_threshold: 7.,
            minimum_target: 44.,
            long_press_seconds: 0.48,
        }
    }
}

/// Last touch scroll frame and cumulative work. Times are in milliseconds.
#[derive(Resource, Default, Debug)]
pub struct UiScrollMetrics {
    pub frames: u64,
    pub frame_ms: f64,
    /// CPU time between consuming the touch batch and publishing layout.
    pub input_to_layout_ms: f64,
    pub worst_input_to_layout_ms: f64,
    pub worst_frame_ms: f64,
    pub full_layout_frames: u64,
    pub layout_nodes: u64,
    pub translated_nodes: u64,
}
#[derive(Resource, Default)]
pub(crate) struct TouchBridgeState {
    pub(crate) active: HashMap<Entity, u64>,
    fingers: HashMap<Entity, Finger>,
    flings: HashMap<Entity, Fling>,
}
impl TouchBridgeState {
    pub fn stop(&mut self, w: Entity) {
        self.flings.remove(&w);
    }
    pub fn cancel(&mut self, w: Entity) {
        self.fingers.remove(&w);
        self.stop(w);
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Pending,
    Pointer,
    Pan(usize),
    Select,
}
struct Finger {
    start: Vec2,
    last: Vec2,
    down: f64,
    latest: f64,
    velocity: f32,
    interrupted: bool,
    mode: Mode,
    target: Option<Entity>,
    pane: Option<Entity>,
    point: Vec2,
    settings: UiScrollPhysics,
}
struct Fling {
    pane: Entity,
    axis: usize,
    speed: f32,
}
fn physics(world: &World, pane: Option<Entity>) -> UiScrollPhysics {
    pane.and_then(|p| world.get::<UiScrollPhysics>(p))
        .or_else(|| world.get_resource::<UiScrollPhysics>())
        .copied()
        .unwrap_or_default()
}
fn scroll_ancestor(world: &World, mut e: Entity, axis: Option<usize>) -> Option<Entity> {
    for _ in 0..world.entities().len() {
        if world.get::<UiScroll>(e).is_some()
            && axis.is_none_or(|i| {
                (i == 1
                    && world
                        .get::<UiScrollWindow>(e)
                        .is_some_and(|w| w.maximum > 0.))
                    || world
                        .get::<UiLayoutResult>(e)
                        .is_none_or(|l| l.content_size[i] > [l.rect.width, l.rect.height][i] + 0.01)
            })
        {
            return Some(e);
        }
        e = world.get::<UiParent>(e)?.0;
    }
    None
}
fn pan(world: &mut World, mut pane: Entity, axis: usize, amount: f32) -> bool {
    let mut delta = [0.; 2];
    delta[axis] = amount;
    let mut changed = false;
    for _ in 0..world.entities().len() {
        if world.get::<UiScroll>(pane).is_none() {
            break;
        }
        let (remaining, moved) = consume_scroll_delta(world, pane, delta);
        changed |= moved;
        delta = remaining;
        if delta[axis].abs() < 0.001 {
            break;
        }
        let Some(next) = world
            .get::<UiParent>(pane)
            .and_then(|p| scroll_ancestor(world, p.0, Some(axis)))
        else {
            break;
        };
        pane = next;
    }
    changed
}
fn button(world: &mut World, window: Entity, p: Vec2, pressed: bool, time_seconds: f64) {
    let mut q = world.resource_mut::<UiInputQueue>();
    if pressed {
        q.push(Event::PointerMove {
            window,
            position: p.to_array(),
            time_seconds,
        });
    }
    q.push(Event::PointerButtonWithModifiers {
        window,
        button: UiPointerButton::Primary,
        pressed,
        position: p.to_array(),
        time_seconds,
        modifiers: default(),
    });
}
fn target(world: &mut World, w: Entity, p: Vec2, size: f32) -> (Option<Entity>, Vec2) {
    let exact = bbui_core::hit_test(world, w, p.to_array());
    if !size.is_finite()
        || size <= 0.
        || exact.is_some_and(|e| {
            world.get::<bbui_core::UiFocusable>(e).is_some()
                || world
                    .get::<bbui_widgets::document::SelectableText>(e)
                    .is_some()
        })
    {
        return (exact, p);
    }
    // Expand only into empty space. Recheck the nearest physical point against clipping and modal occlusion.
    let mut nearest = None;
    let mut best = f32::INFINITY;
    for (e, b) in world
        .query_filtered::<(Entity, &UiHitBox), With<bbui_core::UiFocusable>>()
        .iter(world)
    {
        if b.window.is_some_and(|v| v != w) {
            continue;
        }
        let r = b.rect;
        if r.width < 1. || r.height < 1. {
            continue;
        }
        let min = Vec2::new(r.x, r.y);
        let extent = Vec2::new(r.width, r.height);
        let gap =
            ((p - min - extent * 0.5).abs() - extent.max(Vec2::splat(size)) * 0.5).max_element();
        if gap > 0. {
            continue;
        }
        let q = p.clamp(min + 0.4, min + extent - 0.4);
        let d = q.distance_squared(p);
        if d < best
            && b.contains(q.to_array())
            && b.clip.is_none_or(|c| c.contains(p.x, p.y))
            && bbui_core::is_interactable_in_window(world, e, w)
        {
            nearest = Some((e, q));
            best = d;
        }
    }
    if let Some((e, q)) = nearest
        && bbui_core::hit_test(world, w, q.to_array()) == Some(e)
    {
        return (Some(e), q);
    }
    (exact, p)
}
fn step(speed: &mut f32, dt: f32, friction: f32) -> f32 {
    let k = friction.clamp(0.1, 100.);
    let distance = -*speed * (-k * dt).exp_m1() / k;
    *speed -= distance * k;
    distance
}
fn reduced(world: &World) -> bool {
    if world
        .get_resource::<bbui_style::UiReducedMotion>()
        .is_some_and(|v| v.0)
    {
        return true;
    }
    #[cfg(target_arch = "wasm32")]
    return web_sys::window()
        .and_then(|w| {
            w.match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|q| q.matches());
    #[cfg(not(target_arch = "wasm32"))]
    false
}
impl Finger {
    fn moved(&mut self, world: &mut World, w: Entity, p: Vec2, now: f64) -> bool {
        let total = p - self.start;
        let mut delta = p - self.last;
        if self.mode == Mode::Pending {
            if total.abs().max_element() < self.settings.drag_threshold.max(1.) {
                return false;
            }
            let axis = usize::from(total.y.abs() >= total.x.abs());
            let control = axis == 0
                && self.target.is_some_and(|e| {
                    world.get::<Slider>(e).is_some()
                        || world.get::<RangeSlider>(e).is_some()
                        || world.get::<NumericField>(e).is_some()
                });
            if !control
                && let Some(pane) = self
                    .pane
                    .and_then(|e| scroll_ancestor(world, e, Some(axis)))
            {
                self.pane = Some(pane);
                self.settings = physics(world, self.pane);
                self.mode = Mode::Pan(axis);
            } else {
                self.mode = Mode::Pointer;
                button(world, w, self.point, true, self.down);
            }
            delta = total;
        }
        self.last = p;
        match self.mode {
            Mode::Pan(i) => {
                let dt = (now - self.latest) as f32;
                if dt > 0. {
                    let speed = -delta[i] / dt.max(0.004);
                    self.velocity += (speed - self.velocity) * (1. - (-dt / 0.035).exp());
                }
                self.latest = now;
                self.pane.is_some_and(|pane| pan(world, pane, i, -delta[i]))
            }
            Mode::Pointer => {
                world
                    .resource_mut::<UiInputQueue>()
                    .push(Event::PointerMove {
                        window: w,
                        position: p.to_array(),
                        time_seconds: now,
                    });
                false
            }
            Mode::Select => {
                bbui_widgets::actions::touch_drag(world, w, p.to_array());
                false
            }
            _ => false,
        }
    }
}
pub(crate) fn bridge_touch(world: &mut World, mut cursor: Local<MessageCursor<TouchInput>>) {
    // Bevy timestamps a batch at frame granularity. Integrate the whole
    // displacement when several samples share that timestamp.
    let mut events: Vec<TouchInput> = Vec::new();
    for &sample in cursor.read(world.resource::<Messages<TouchInput>>()) {
        if sample.phase == TouchPhase::Moved
            && let Some(prev) = events.last_mut()
            && prev.phase == TouchPhase::Moved
            && prev.window == sample.window
            && prev.id == sample.id
        {
            *prev = sample;
        } else {
            events.push(sample);
        }
    }
    let state = world.resource::<TouchBridgeState>();
    if events.is_empty() && state.active.is_empty() && state.flings.is_empty() {
        return;
    }
    let clock = world
        .get_resource::<Time<Real>>()
        .map(|t| (t.elapsed_secs_f64(), t.delta_secs()))
        .unwrap_or_else(|| {
            let t = world.resource::<Time>();
            (t.elapsed_secs_f64(), t.delta_secs())
        });
    let (now, dt) = clock;
    let started = bevy::platform::time::Instant::now();
    let mut changed = false;
    world.resource_scope(|world, mut state: Mut<TouchBridgeState>| {
        // A finger used as a brake must not activate the control underneath.
        let mut brakes = HashSet::new();
        for event in &events {
            if event.phase == TouchPhase::Started && state.flings.remove(&event.window).is_some() {
                brakes.insert(event.window);
            }
        }
        if !state.flings.is_empty() && (reduced(world) || dt > 0.4) {
            state.flings.clear()
        }
        state.flings.retain(|&w, f| {
            let config = physics(world, Some(f.pane));
            if !config.momentum
                || !config.friction.is_finite()
                || f.speed.abs() < 6.
                || !bbui_core::is_interactable_in_window(world, f.pane, w)
            {
                return false;
            }
            if dt <= 0. {
                return true;
            }
            let moved = pan(
                world,
                f.pane,
                f.axis,
                step(&mut f.speed, dt, config.friction),
            );
            changed |= moved;
            moved
        });
        for event in events {
            let w = event.window;
            let p = event.position;
            if event.phase == TouchPhase::Started {
                if state.active.contains_key(&w) {
                    continue;
                }
                state.active.insert(w, event.id);
                let interrupted = brakes.remove(&w) || state.flings.remove(&w).is_some();
                let (target, point) = target(world, w, p, physics(world, None).minimum_target);
                #[cfg(target_arch = "wasm32")]
                crate::keyboard::web::arm(
                    target
                        .filter(|&e| !interrupted && crate::keyboard::editable(world, e))
                        .map(|e| (w, e, p)),
                    false,
                );
                let pane = target.and_then(|e| scroll_ancestor(world, e, None));
                let mode = if !interrupted
                    && bbui_widgets::actions::touch_handle(world, w, p.to_array())
                {
                    Mode::Select
                } else {
                    Mode::Pending
                };
                state.fingers.insert(
                    w,
                    Finger {
                        interrupted,
                        start: p,
                        last: p,
                        down: now,
                        latest: now,
                        velocity: 0.,
                        mode,
                        target,
                        pane,
                        point,
                        settings: physics(world, pane),
                    },
                );
                continue;
            }
            if state.active.get(&w) != Some(&event.id) {
                continue;
            }
            let Some(f) = state.fingers.get_mut(&w) else {
                continue;
            };
            if event.phase == TouchPhase::Moved {
                #[cfg(target_arch = "wasm32")]
                if p.distance(f.start) > f.settings.drag_threshold {
                    crate::keyboard::web::arm(None, false);
                }
                changed |= f.moved(world, w, p, now);
                continue;
            }
            let Some(f) = state.fingers.remove(&w) else {
                continue;
            };
            state.active.remove(&w);
            if f.mode == Mode::Select {
                bbui_widgets::actions::touch_release(world, w);
            }
            if event.phase == TouchPhase::Canceled || (f.interrupted && f.mode == Mode::Pending) {
                if f.mode == Mode::Pointer {
                    world
                        .resource_mut::<UiInputQueue>()
                        .push(Event::PointerCancel { window: w });
                }
                continue;
            }
            match f.mode {
                Mode::Pending => {
                    #[cfg(target_arch = "wasm32")]
                    crate::keyboard::web::arm(
                        f.target
                            .filter(|&e| crate::keyboard::editable(world, e))
                            .map(|e| (w, e, p)),
                        true,
                    );
                    button(world, w, f.point, true, now);
                    button(world, w, f.point, false, now);
                }
                Mode::Pointer => button(world, w, p, false, now),
                Mode::Pan(axis)
                    if f.settings.momentum
                        && f.velocity.abs() >= f.settings.minimum_speed.max(1.)
                        && now - f.latest < 0.115
                        && !reduced(world) =>
                {
                    let max = f.settings.maximum_speed.max(0.);
                    if let Some(pane) = f.pane {
                        state.flings.insert(
                            w,
                            Fling {
                                pane,
                                axis,
                                speed: f.velocity.clamp(-max, max),
                            },
                        );
                    }
                }
                _ => {}
            }
        }
        for (&w, f) in &mut state.fingers {
            if !f.interrupted
                && f.mode == Mode::Pending
                && now - f.down >= f64::from(f.settings.long_press_seconds)
                && let Some(e) = f.target
            {
                if bbui_widgets::actions::touch_select(world, w, e, f.point.to_array()) {
                    f.mode = Mode::Select
                } else {
                    f.settings.long_press_seconds = f32::INFINITY;
                }
            }
        }
    });
    if changed {
        bbui_layout::compute_layout(world);
        bbui_core::refresh_ui_hover(world);
        let stats = world
            .get_resource::<bbui_layout::UiLayoutStats>()
            .copied()
            .unwrap_or_default();
        let mut m = world.get_resource_or_init::<UiScrollMetrics>();
        m.frames += 1;
        m.frame_ms = f64::from(dt) * 1000.;
        m.worst_frame_ms = m.worst_frame_ms.max(m.frame_ms);
        m.input_to_layout_ms = started.elapsed().as_secs_f64() * 1000.;
        m.worst_input_to_layout_ms = m.worst_input_to_layout_ms.max(m.input_to_layout_ms);
        m.full_layout_frames += u64::from(stats.nodes_processed > 0);
        m.layout_nodes += stats.nodes_processed as u64;
        m.translated_nodes += stats.scroll_translated_nodes as u64;
    }
}

#[cfg(test)]
mod tests;
