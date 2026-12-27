use std::collections::{HashMap, VecDeque};

use bbui_core::{
    UiFocusable, UiKeyCode, UiModifiers, UiRawKeyboard, UiRoutedEvent, UiRoutedEvents, UiSystems,
};
use bbui_layout::UiLayoutResult;
use bbui_render::{ClipRect, DisplayList, TextRenderStyle, WidgetRenderFragment};
use bevy::prelude::*;
use bevy::text::{FontCx, FontSource, Justify, LetterSpacing, LineBreak, LineHeight};

use crate::{
    CellMetrics, Key, MAX_TERMINAL_CELLS, MAX_TERMINAL_COLUMNS, MAX_TERMINAL_ROWS, MONOSPACE_FONT,
    MONOSPACE_FONT_BOLD, MONOSPACE_FONT_BOLD_OBLIQUE, MONOSPACE_FONT_OBLIQUE, Modifiers,
    MouseButton, Terminal,
};

const FONT_FAMILY: &str = "DejaVu Sans Mono";

/// A focusable BBUI host node with a retained terminal row renderer.
/// Add `UiFocusable` to the same entity. The host owns PTY and transport I/O.
#[derive(Component)]
#[require(UiFocusable, UiRawKeyboard)]
pub struct TerminalView {
    pub terminal: Terminal,
    pub metrics: CellMetrics,
    pub font_size: f32,
    /// The host can provide a fallback list for scripts absent from DejaVu.
    pub font: FontSource,
    pressed_button: Option<MouseButton>,
    wheel_remainder: f32,
}

impl TerminalView {
    pub fn new(terminal: Terminal, metrics: CellMetrics, font_size: f32) -> Self {
        Self {
            terminal,
            metrics,
            font_size,
            font: FontSource::Family(FONT_FAMILY.into()),
            pressed_button: None,
            wheel_remainder: 0.0,
        }
    }
}

/// Bytes encoded from focused BBUI input, keyed by the host entity.
#[derive(Resource, Default)]
pub struct TerminalInputQueue(VecDeque<(Entity, Vec<u8>)>);

impl TerminalInputQueue {
    pub fn drain(&mut self) -> impl Iterator<Item = (Entity, Vec<u8>)> + '_ {
        self.0.drain(..)
    }
}

/// Cell dimensions the PTY owner must apply after a BBUI layout change.
#[derive(Resource, Default)]
pub struct TerminalResizeQueue(VecDeque<(Entity, u16, u16)>);

impl TerminalResizeQueue {
    pub fn drain(&mut self) -> impl Iterator<Item = (Entity, u16, u16)> + '_ {
        self.0.drain(..)
    }
}

#[derive(Default)]
struct ViewPaintState {
    rows: Vec<Entity>,
    last_bounds: Option<ClipRect>,
    last_clip: Option<ClipRect>,
    last_camera: Option<Entity>,
    last_z: Option<i32>,
    last_metrics: Option<CellMetrics>,
    last_font_size: Option<f32>,
    last_font: Option<FontSource>,
}

#[derive(Resource, Default)]
struct TerminalRenderState(HashMap<Entity, ViewPaintState>);

pub struct TerminalViewPlugin;

impl Plugin for TerminalViewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TerminalInputQueue>()
            .init_resource::<TerminalResizeQueue>()
            .init_resource::<TerminalRenderState>()
            .add_systems(
                Update,
                (
                    route_terminal_input,
                    render_terminal_views,
                    remove_terminal_views,
                )
                    .chain()
                    .in_set(UiSystems::Widgets),
            );
        app.world_mut().init_resource::<FontCx>();
        let mut fonts = app.world_mut().resource_mut::<FontCx>();
        if fonts.collection.family_id(FONT_FAMILY).is_none() {
            for bytes in [
                MONOSPACE_FONT,
                MONOSPACE_FONT_BOLD,
                MONOSPACE_FONT_OBLIQUE,
                MONOSPACE_FONT_BOLD_OBLIQUE,
            ] {
                let font = bevy::text::Font::from_bytes(bytes.to_vec());
                fonts.collection.register_fonts(font.data, None);
            }
        }
    }
}

fn map_key(code: UiKeyCode) -> Option<Key> {
    Some(match code {
        UiKeyCode::Enter => Key::Enter,
        UiKeyCode::Tab => Key::Tab,
        UiKeyCode::Backspace => Key::Backspace,
        UiKeyCode::Escape => Key::Escape,
        UiKeyCode::ArrowUp => Key::Up,
        UiKeyCode::ArrowDown => Key::Down,
        UiKeyCode::ArrowRight => Key::Right,
        UiKeyCode::ArrowLeft => Key::Left,
        UiKeyCode::Home => Key::Home,
        UiKeyCode::End => Key::End,
        UiKeyCode::Delete => Key::Delete,
        UiKeyCode::Insert => Key::Insert,
        UiKeyCode::PageUp => Key::PageUp,
        UiKeyCode::PageDown => Key::PageDown,
        UiKeyCode::F1 => Key::Function(1),
        UiKeyCode::F2 => Key::Function(2),
        UiKeyCode::F3 => Key::Function(3),
        UiKeyCode::F4 => Key::Function(4),
        UiKeyCode::F5 => Key::Function(5),
        UiKeyCode::F6 => Key::Function(6),
        UiKeyCode::F7 => Key::Function(7),
        UiKeyCode::F8 => Key::Function(8),
        UiKeyCode::F9 => Key::Function(9),
        UiKeyCode::F10 => Key::Function(10),
        UiKeyCode::F11 => Key::Function(11),
        UiKeyCode::F12 => Key::Function(12),
        UiKeyCode::F13 => Key::Function(13),
        UiKeyCode::F14 => Key::Function(14),
        UiKeyCode::F15 => Key::Function(15),
        UiKeyCode::F16 => Key::Function(16),
        UiKeyCode::F17 => Key::Function(17),
        UiKeyCode::F18 => Key::Function(18),
        UiKeyCode::F19 => Key::Function(19),
        UiKeyCode::F20 => Key::Function(20),
        UiKeyCode::F21 => Key::Function(21),
        UiKeyCode::F22 => Key::Function(22),
        UiKeyCode::F23 => Key::Function(23),
        UiKeyCode::F24 => Key::Function(24),
        UiKeyCode::F25 => Key::Function(25),
        UiKeyCode::F26 => Key::Function(26),
        UiKeyCode::F27 => Key::Function(27),
        UiKeyCode::F28 => Key::Function(28),
        UiKeyCode::F29 => Key::Function(29),
        UiKeyCode::F30 => Key::Function(30),
        UiKeyCode::F31 => Key::Function(31),
        UiKeyCode::F32 => Key::Function(32),
        UiKeyCode::F33 => Key::Function(33),
        UiKeyCode::F34 => Key::Function(34),
        UiKeyCode::F35 => Key::Function(35),
        UiKeyCode::Function(number) => Key::Function(number),
        UiKeyCode::Character(c) => Key::Character(c),
        UiKeyCode::A => Key::Character('a'),
        UiKeyCode::B => Key::Character('b'),
        UiKeyCode::C => Key::Character('c'),
        UiKeyCode::D => Key::Character('d'),
        UiKeyCode::E => Key::Character('e'),
        UiKeyCode::F => Key::Character('f'),
        UiKeyCode::G => Key::Character('g'),
        UiKeyCode::H => Key::Character('h'),
        UiKeyCode::I => Key::Character('i'),
        UiKeyCode::J => Key::Character('j'),
        UiKeyCode::K => Key::Character('k'),
        UiKeyCode::L => Key::Character('l'),
        UiKeyCode::M => Key::Character('m'),
        UiKeyCode::N => Key::Character('n'),
        UiKeyCode::O => Key::Character('o'),
        UiKeyCode::P => Key::Character('p'),
        UiKeyCode::Q => Key::Character('q'),
        UiKeyCode::R => Key::Character('r'),
        UiKeyCode::S => Key::Character('s'),
        UiKeyCode::T => Key::Character('t'),
        UiKeyCode::U => Key::Character('u'),
        UiKeyCode::V => Key::Character('v'),
        UiKeyCode::W => Key::Character('w'),
        UiKeyCode::X => Key::Character('x'),
        UiKeyCode::Y => Key::Character('y'),
        UiKeyCode::Z => Key::Character('z'),
        UiKeyCode::Digit0 => Key::Character('0'),
        UiKeyCode::Digit1 => Key::Character('1'),
        UiKeyCode::Digit2 => Key::Character('2'),
        UiKeyCode::Digit3 => Key::Character('3'),
        UiKeyCode::Digit4 => Key::Character('4'),
        UiKeyCode::Digit5 => Key::Character('5'),
        UiKeyCode::Digit6 => Key::Character('6'),
        UiKeyCode::Digit7 => Key::Character('7'),
        UiKeyCode::Digit8 => Key::Character('8'),
        UiKeyCode::Digit9 => Key::Character('9'),
        UiKeyCode::Space => Key::Character(' '),
        UiKeyCode::Comma => Key::Character(','),
        UiKeyCode::Backquote => Key::Character('`'),
        UiKeyCode::Backslash => Key::Character('\\'),
        UiKeyCode::BracketLeft => Key::Character('['),
        UiKeyCode::BracketRight => Key::Character(']'),
        UiKeyCode::Equal => Key::Character('='),
        UiKeyCode::Minus => Key::Character('-'),
        UiKeyCode::Period => Key::Character('.'),
        UiKeyCode::Quote => Key::Character('\''),
        UiKeyCode::Semicolon => Key::Character(';'),
        UiKeyCode::Slash => Key::Character('/'),
        _ => return None,
    })
}

fn modifiers(value: UiModifiers) -> Modifiers {
    Modifiers {
        shift: value.shift,
        alt: value.alt,
        control: value.control,
    }
}

fn route_terminal_input(
    events: Res<UiRoutedEvents>,
    mut views: Query<(&mut TerminalView, &UiLayoutResult)>,
    mut output: ResMut<TerminalInputQueue>,
) {
    for event in &events.events {
        match event {
            UiRoutedEvent::Key {
                target,
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                let Ok((view, _)) = views.get_mut(*target) else {
                    continue;
                };
                let Some(key) = map_key(*key) else {
                    continue;
                };
                if matches!(key, Key::Character(_)) && !modifiers.control && !modifiers.alt {
                    continue;
                }
                let bytes = view.terminal.key(key, self::modifiers(*modifiers));
                if !bytes.is_empty() {
                    output.0.push_back((*target, bytes));
                }
            }
            UiRoutedEvent::Text { target, text, .. }
            | UiRoutedEvent::ImeCommit { target, text, .. } => {
                if views.contains(*target) {
                    output.0.push_back((*target, text.as_bytes().to_vec()));
                }
            }
            UiRoutedEvent::PointerDownWithModifiers {
                target,
                button,
                position,
                modifiers,
                ..
            } => {
                mouse_event(
                    *target,
                    *button,
                    *position,
                    true,
                    *modifiers,
                    &mut views,
                    &mut output,
                );
            }
            UiRoutedEvent::PointerUpWithModifiers {
                target,
                button,
                position,
                modifiers,
                ..
            } => {
                mouse_event(
                    *target,
                    *button,
                    *position,
                    false,
                    *modifiers,
                    &mut views,
                    &mut output,
                );
            }
            UiRoutedEvent::PointerMoved {
                target, position, ..
            } => {
                let Ok((view, layout)) = views.get_mut(*target) else {
                    continue;
                };
                let x = position[0] - layout.rect.x;
                let y = position[1] - layout.rect.y;
                if x < 0.0 || y < 0.0 {
                    continue;
                }
                let column = (x / view.metrics.width) as usize;
                let row = (y / view.metrics.height) as usize;
                if let Some(bytes) = view.terminal.mouse_motion(view.pressed_button, column, row) {
                    output.0.push_back((*target, bytes));
                }
            }
            UiRoutedEvent::Wheel {
                target,
                position,
                delta,
                unit,
                ..
            } => {
                let Ok((mut view, layout)) = views.get_mut(*target) else {
                    continue;
                };
                if !delta[1].is_finite() || delta[1] == 0.0 {
                    continue;
                }
                let x = position[0] - layout.rect.x;
                let y = position[1] - layout.rect.y;
                if x < 0.0 || y < 0.0 {
                    continue;
                }
                let column = (x / view.metrics.width) as usize;
                let row = (y / view.metrics.height) as usize;
                if view
                    .terminal
                    .mode()
                    .intersects(rio_vt::crosswords::Mode::MOUSE_MODE)
                {
                    view.wheel_remainder = 0.0;
                    let button = if delta[1] > 0.0 {
                        MouseButton::WheelUp
                    } else {
                        MouseButton::WheelDown
                    };
                    if let Some(bytes) =
                        view.terminal
                            .mouse_button(button, column, row, true, Modifiers::default())
                    {
                        output.0.push_back((*target, bytes));
                    }
                } else {
                    let lines = match unit {
                        bbui_core::UiWheelUnit::Lines => delta[1],
                        bbui_core::UiWheelUnit::Pixels => delta[1] / view.metrics.height,
                    };
                    let amount = accumulate_wheel_lines(&mut view.wheel_remainder, lines);
                    if amount != 0 {
                        view.terminal.scroll_lines(amount);
                    }
                }
            }
            _ => {}
        }
    }
}

fn accumulate_wheel_lines(remainder: &mut f32, lines: f32) -> i32 {
    let total = *remainder + lines;
    let whole = total.trunc() as i32;
    *remainder = total - whole as f32;
    whole
}

fn mouse_event(
    target: Entity,
    button: bbui_core::UiPointerButton,
    position: [f32; 2],
    pressed: bool,
    modifiers: UiModifiers,
    views: &mut Query<(&mut TerminalView, &UiLayoutResult)>,
    output: &mut TerminalInputQueue,
) {
    let Ok((mut view, layout)) = views.get_mut(target) else {
        return;
    };
    let button = match button {
        bbui_core::UiPointerButton::Primary => MouseButton::Left,
        bbui_core::UiPointerButton::Middle => MouseButton::Middle,
        bbui_core::UiPointerButton::Secondary => MouseButton::Right,
        _ => return,
    };
    view.pressed_button = if pressed { Some(button) } else { None };
    let x = position[0] - layout.rect.x;
    let y = position[1] - layout.rect.y;
    if x < 0.0 || y < 0.0 {
        return;
    }
    let column = (x / view.metrics.width) as usize;
    let row = (y / view.metrics.height) as usize;
    if let Some(bytes) =
        view.terminal
            .mouse_button(button, column, row, pressed, self::modifiers(modifiers))
    {
        output.0.push_back((target, bytes));
    }
}

fn render_terminal_views(
    mut commands: Commands,
    mut views: Query<(Entity, Option<&UiLayoutResult>, &mut TerminalView)>,
    cameras: Query<(), With<Camera>>,
    mut states: ResMut<TerminalRenderState>,
    mut display_list: ResMut<DisplayList>,
    mut resize_queue: ResMut<TerminalResizeQueue>,
) {
    for (host, layout, mut view) in &mut views {
        let Some(layout) = layout else {
            if let Some(state) = states.0.remove(&host) {
                for row in state.rows {
                    display_list.remove_widget_fragment(row);
                    commands.entity(row).despawn();
                }
            }
            continue;
        };
        let bounds = ClipRect::from(layout.rect);
        if !view.metrics.is_valid()
            || !view.font_size.is_finite()
            || view.font_size <= 0.0
            || ![bounds.x, bounds.y, bounds.width, bounds.height]
                .into_iter()
                .all(f32::is_finite)
            || bounds.width <= 0.0
            || bounds.height <= 0.0
        {
            if let Some(state) = states.0.remove(&host) {
                for row in state.rows {
                    display_list.remove_widget_fragment(row);
                    commands.entity(row).despawn();
                }
            }
            continue;
        }
        let target_camera = cameras.get(layout.window).ok().map(|()| layout.window);
        let clip = layout.clip.map(ClipRect::from).map_or(bounds, |parent| {
            let x = bounds.x.max(parent.x);
            let y = bounds.y.max(parent.y);
            ClipRect {
                x,
                y,
                width: (bounds.x + bounds.width)
                    .min(parent.x + parent.width)
                    .max(x)
                    - x,
                height: (bounds.y + bounds.height)
                    .min(parent.y + parent.height)
                    .max(y)
                    - y,
            }
        });
        let columns =
            ((bounds.width / view.metrics.width).floor() as usize).clamp(1, MAX_TERMINAL_COLUMNS);
        let rows = ((bounds.height / view.metrics.height).floor() as usize)
            .clamp(1, MAX_TERMINAL_ROWS)
            .min(MAX_TERMINAL_CELLS / columns);
        let old_size = view.terminal.dimensions();
        if old_size != (columns, rows) {
            if let Err(error) = view.terminal.resize(columns, rows) {
                error!("Terminal resize failed for {host:?}: {error:?}");
                continue;
            }
            resize_queue
                .0
                .push_back((host, columns as u16, rows as u16));
        }
        let state = states.0.entry(host).or_default();
        while state.rows.len() > rows {
            if let Some(row) = state.rows.pop() {
                display_list.remove_widget_fragment(row);
                commands.entity(row).despawn();
            }
        }
        while state.rows.len() < rows {
            state.rows.push(commands.spawn_empty().id());
        }
        let force_full = state.last_bounds != Some(bounds)
            || state.last_clip != Some(clip)
            || state.last_camera != target_camera
            || state.last_z != Some(layout.z)
            || state.last_metrics != Some(view.metrics)
            || state.last_font_size != Some(view.font_size)
            || state.last_font.as_ref() != Some(&view.font);
        let style = TextRenderStyle {
            font: Some(bevy::text::TextFont {
                font: view.font.clone(),
                ..bevy::text::TextFont::from_font_size(view.font_size)
            }),
            line_height: Some(LineHeight::RelativeToFont(1.0)),
            letter_spacing: LetterSpacing::default(),
            justify: Justify::Left,
            line_break: LineBreak::NoWrap,
            effect: None,
            horizontal_scale: 1.0,
            transform: None,
        };
        let metrics = view.metrics;
        let delta =
            view.terminal
                .paint_delta(bounds, metrics, layout.z + 1, Some(&style), force_full);
        for mut row in delta.rows {
            if let Some(entity) = state.rows.get(row.row).copied() {
                for item in &mut row.items {
                    item.clip = clip;
                }
                display_list.upsert_widget_fragment(WidgetRenderFragment {
                    entity,
                    order: u64::MAX / 2 + row.row as u64,
                    target_camera,
                    items: row.items,
                });
            }
        }
        state.last_bounds = Some(bounds);
        state.last_clip = Some(clip);
        state.last_camera = target_camera;
        state.last_z = Some(layout.z);
        state.last_metrics = Some(view.metrics);
        state.last_font_size = Some(view.font_size);
        state.last_font = Some(view.font.clone());
    }
}

fn remove_terminal_views(
    mut removed: RemovedComponents<TerminalView>,
    mut states: ResMut<TerminalRenderState>,
    mut display_list: ResMut<DisplayList>,
    mut commands: Commands,
) {
    for host in removed.read() {
        if let Some(state) = states.0.remove(&host) {
            for row in state.rows {
                display_list.remove_widget_fragment(row);
                commands.entity(row).despawn();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_layout::Rect;

    #[test]
    fn native_named_shortcut_keys_reach_the_terminal() {
        assert!(matches!(map_key(UiKeyCode::B), Some(Key::Character('b'))));
        assert!(matches!(
            map_key(UiKeyCode::Digit7),
            Some(Key::Character('7'))
        ));
        assert!(matches!(
            map_key(UiKeyCode::Slash),
            Some(Key::Character('/'))
        ));
        assert!(matches!(map_key(UiKeyCode::F12), Some(Key::Function(12))));
        assert!(matches!(map_key(UiKeyCode::Insert), Some(Key::Insert)));
    }

    #[test]
    fn fractional_wheel_events_accumulate_before_scrolling() {
        let mut remainder = 0.0;
        for _ in 0..3 {
            assert_eq!(accumulate_wheel_lines(&mut remainder, 0.25), 0);
        }
        assert_eq!(accumulate_wheel_lines(&mut remainder, 0.25), 1);
        assert!(remainder.abs() < 0.0001);
        assert_eq!(accumulate_wheel_lines(&mut remainder, -0.5), 0);
        assert_eq!(accumulate_wheel_lines(&mut remainder, -0.5), -1);
    }

    #[test]
    fn fragments_follow_camera_clip_and_invalid_layout() -> Result<(), String> {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<UiRoutedEvents>()
            .init_resource::<DisplayList>()
            .add_plugins(TerminalViewPlugin);
        let camera = app.world_mut().spawn(Camera::default()).id();
        let host = app
            .world_mut()
            .spawn((
                TerminalView::new(
                    Terminal::new(4, 2).map_err(|error| format!("{error:?}"))?,
                    CellMetrics::new(10.0, 20.0).ok_or("valid cell metrics")?,
                    16.0,
                ),
                UiLayoutResult {
                    window: camera,
                    rect: Rect::new(0.0, 0.0, 40.0, 40.0),
                    clip: Some(Rect::new(10.0, 0.0, 20.0, 40.0)),
                    z: 0,
                    content_size: [40.0, 40.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        app.update();
        let list = app.world().resource::<DisplayList>();
        assert_eq!(list.widget_fragments().len(), 2);
        assert!(list.widget_fragments().values().all(|fragment| {
            fragment.target_camera == Some(camera)
                && fragment.items.iter().all(|item| {
                    item.clip
                        == ClipRect {
                            x: 10.0,
                            y: 0.0,
                            width: 20.0,
                            height: 40.0,
                        }
                })
        }));
        let mut layout = app
            .world_mut()
            .get_mut::<UiLayoutResult>(host)
            .ok_or("terminal layout missing")?;
        layout.z = 7;
        app.update();
        assert!(
            app.world()
                .resource::<DisplayList>()
                .widget_fragments()
                .values()
                .all(|fragment| fragment.items.iter().all(|item| item.z >= 8))
        );
        let mut view = app
            .world_mut()
            .get_mut::<TerminalView>(host)
            .ok_or("terminal view missing")?;
        view.metrics.width = f32::NAN;
        app.update();
        assert!(
            app.world()
                .resource::<DisplayList>()
                .widget_fragments()
                .is_empty()
        );
        let mut view = app
            .world_mut()
            .get_mut::<TerminalView>(host)
            .ok_or("terminal view missing after invalid layout")?;
        view.metrics.width = 10.0;
        app.update();
        assert_eq!(
            app.world()
                .resource::<DisplayList>()
                .widget_fragments()
                .len(),
            2
        );
        app.world_mut().entity_mut(host).remove::<UiLayoutResult>();
        app.update();
        assert!(
            app.world()
                .resource::<DisplayList>()
                .widget_fragments()
                .is_empty()
        );
        Ok(())
    }
}
