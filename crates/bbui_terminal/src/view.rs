use std::collections::{HashMap, VecDeque};

use bbui_core::{
    UiFocusable, UiKeyCode, UiModifiers, UiRawKeyboard, UiRoutedEvent, UiRoutedEvents, UiSystems,
};
use bbui_layout::UiLayoutResult;
use bbui_render::{ClipRect, DisplayList, TextRenderStyle, WidgetRenderFragment};
use bevy::prelude::*;
use bevy::text::{FontCx, FontSource, Justify, LetterSpacing, LineBreak, LineHeight};

use crate::{
    CellMetrics, Key, MONOSPACE_FONT, MONOSPACE_FONT_BOLD, MONOSPACE_FONT_BOLD_OBLIQUE,
    MONOSPACE_FONT_OBLIQUE, Modifiers, MouseButton, Terminal,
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
}

impl TerminalView {
    pub fn new(terminal: Terminal, metrics: CellMetrics, font_size: f32) -> Self {
        Self {
            terminal,
            metrics,
            font_size,
            font: FontSource::Family(FONT_FAMILY.into()),
            pressed_button: None,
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
        UiKeyCode::F2 => Key::Function(2),
        UiKeyCode::Function(number) => Key::Function(number),
        UiKeyCode::Character(c) => Key::Character(c),
        UiKeyCode::A => Key::Character('a'),
        UiKeyCode::C => Key::Character('c'),
        UiKeyCode::N => Key::Character('n'),
        UiKeyCode::V => Key::Character('v'),
        UiKeyCode::X => Key::Character('x'),
        UiKeyCode::Y => Key::Character('y'),
        UiKeyCode::Z => Key::Character('z'),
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
                if delta[1] == 0.0 {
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
                    let amount = match unit {
                        bbui_core::UiWheelUnit::Lines => delta[1].round() as i32,
                        bbui_core::UiWheelUnit::Pixels => {
                            (delta[1] / view.metrics.height).round() as i32
                        }
                    };
                    view.terminal.scroll_lines(if amount == 0 {
                        delta[1].signum() as i32
                    } else {
                        amount
                    });
                }
            }
            _ => {}
        }
    }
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
    mut views: Query<(Entity, &UiLayoutResult, &mut TerminalView)>,
    mut states: ResMut<TerminalRenderState>,
    mut display_list: ResMut<DisplayList>,
    mut resize_queue: ResMut<TerminalResizeQueue>,
) {
    for (host, layout, mut view) in &mut views {
        let bounds = ClipRect::from(layout.rect);
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            continue;
        }
        let columns =
            ((bounds.width / view.metrics.width).floor() as usize).clamp(1, u16::MAX as usize);
        let rows =
            ((bounds.height / view.metrics.height).floor() as usize).clamp(1, u16::MAX as usize);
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
        };
        let metrics = view.metrics;
        let delta =
            view.terminal
                .paint_delta(bounds, metrics, layout.z + 1, Some(&style), force_full);
        for row in delta.rows {
            if let Some(entity) = state.rows.get(row.row).copied() {
                display_list.upsert_widget_fragment(WidgetRenderFragment {
                    entity,
                    order: u64::MAX / 2 + row.row as u64,
                    target_camera: None,
                    items: row.items,
                });
            }
        }
        state.last_bounds = Some(bounds);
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
