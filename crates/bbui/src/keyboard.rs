//! Ask the platform for text input and reveal focused editors after keyboard resize.
use bbui_core::{UiFocus, UiParent};
use bbui_layout::{UiLayoutResult, UiScroll, consume_scroll_delta};
use bbui_widgets::{TextArea, TextField};
use bevy::prelude::*;
use std::collections::HashMap;

pub fn editable(world: &World, e: Entity) -> bool {
    world
        .get::<TextField>(e)
        .or_else(|| world.get::<TextArea>(e).map(|a| &a.field))
        .is_some_and(|f| f.enabled && !f.read_only)
}

pub fn reveal(world: &mut World, mut previous: Local<HashMap<Entity, (Entity, f32)>>) {
    let Some(focus) = world.get_resource::<UiFocus>() else {
        return;
    };
    let current: Vec<_> = focus
        .windows
        .iter()
        .filter_map(|(&w, s)| {
            let e = s.focused.filter(|&e| editable(world, e))?;
            let window = world.get::<Window>(w)?;
            Some((w, e, visible_height(window.height())))
        })
        .collect();
    previous.retain(|&w, _| {
        if current.iter().any(|entry| entry.0 == w) {
            return true;
        }
        if let Some(mut window) = world.get_mut::<Window>(w) {
            window.ime_enabled = false;
        }
        false
    });
    for (w, e, h) in current {
        let Some(l) = world.get::<UiLayoutResult>(e) else {
            continue;
        };
        let mut rect = l.rect;
        if let Some(mut window) = world.get_mut::<Window>(w) {
            let point = Vec2::new(rect.x, rect.y + rect.height);
            if !window.ime_enabled || window.ime_position != point {
                window.ime_enabled = true;
                window.ime_position = point;
            }
        }
        if previous.insert(w, (e, h)) == Some((e, h)) {
            continue;
        }
        let mut node = e;
        for _ in 0..world.entities().len() {
            let Some(parent) = world.get::<UiParent>(node) else {
                break;
            };
            node = parent.0;
            if world.get::<UiScroll>(node).is_none() {
                continue;
            }
            let Some(bounds) = world.get::<UiLayoutResult>(node).map(|l| l.rect) else {
                break;
            };
            let bottom = (bounds.y + bounds.height).min(h);
            let padding = ((bottom - bounds.y - rect.height) * 0.5).clamp(0., 12.);
            let delta = (rect.y + rect.height + padding - bottom).max(0.)
                + (rect.y - padding - bounds.y).min(0.);
            if delta.abs() > 0.1 {
                let (rest, _) = consume_scroll_delta(world, node, [0., delta]);
                rect.y -= delta - rest[1];
            }
        }
    }
}
pub fn visible_height(height: f32) -> f32 {
    #[cfg(target_arch = "wasm32")]
    if let Some(v) = web_sys::window().and_then(|w| w.visual_viewport())
        && v.height() > 0.
        && (v.scale() - 1.).abs() < 0.01
    {
        return height.min(v.height() as f32);
    }
    height
}
#[cfg(target_arch = "wasm32")]
pub mod web;

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_layout::Rect;

    #[test]
    fn keyboard_resize_reveals_through_both_panes_once() {
        let mut app = App::new();
        app.init_resource::<UiFocus>().add_systems(Update, reveal);
        let w = app.world_mut().spawn(Window::default()).id();
        let layout = |y, h, content| UiLayoutResult {
            window: w,
            rect: Rect::new(0., y, 320., h),
            content_size: [320., content],
            clip: None,
            z: 0,
            dpi_scale: 1.,
        };
        let outer = app
            .world_mut()
            .spawn((UiScroll::default(), layout(0., 600., 1200.)))
            .id();
        let inner = app
            .world_mut()
            .spawn((
                UiParent(outer),
                UiScroll::default(),
                layout(230., 240., 320.),
            ))
            .id();
        let field = app
            .world_mut()
            .spawn((UiParent(inner), TextField::new(""), layout(460., 36., 36.)))
            .id();
        app.world_mut()
            .resource_mut::<UiFocus>()
            .state_mut(w)
            .focused = Some(field);
        app.update();
        assert!(app.world().get::<Window>(w).unwrap().ime_enabled);
        assert_eq!(app.world().get::<UiScroll>(inner).unwrap().offset[1], 38.);
        app.world_mut()
            .get_mut::<Window>(w)
            .unwrap()
            .resolution
            .set(320., 340.);
        app.world_mut()
            .get_mut::<UiLayoutResult>(field)
            .unwrap()
            .rect
            .y = 422.;
        app.world_mut()
            .get_mut::<UiLayoutResult>(outer)
            .unwrap()
            .rect
            .height = 340.;
        app.update();
        let offset = |app: &App, e| app.world().get::<UiScroll>(e).unwrap().offset[1];
        assert_eq!(offset(&app, inner) + offset(&app, outer), 168.);
        app.world_mut().get_mut::<UiScroll>(outer).unwrap().offset[1] = 0.;
        app.update();
        assert_eq!(offset(&app, outer), 0.);
        app.world_mut()
            .resource_mut::<UiFocus>()
            .state_mut(w)
            .focused = None;
        app.update();
        assert!(!app.world().get::<Window>(w).unwrap().ime_enabled);
    }
}
