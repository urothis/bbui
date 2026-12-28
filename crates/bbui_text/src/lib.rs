//! Text editing, numeric expressions, display formatting, and shared metrics.

use bbui_core::{
    UiDirty, UiDirtyDomain, UiKeyCode, UiModifiers, UiRoutedEvent, UiRoutedEvents, UiSystems,
};
use bevy_app::{App, Plugin, Update};
use bevy_asset::Assets;
use bevy_ecs::prelude::*;
use bevy_ecs::{lifecycle::Remove, observer::On};
use bevy_text::{Font, FontCx, LayoutCx, TextPipeline};
use bevy_time::Time;
use std::collections::HashSet;

/// Regular DejaVu Sans Mono shared by terminal views and code blocks.
/// See assets/fonts/dejavu/LICENSE-DejaVu.
pub static UI_MONO_FONT_DATA: &[u8] = &MONO_BYTES;
// Give the backing array a single symbol even for downstream const slices.
static MONO_BYTES: [u8; include_bytes!("../../../assets/fonts/dejavu/DejaVuSansMono.ttf").len()] =
    *include_bytes!("../../../assets/fonts/dejavu/DejaVuSansMono.ttf");

mod embedded_fonts;
pub mod expression;
pub mod font_assets;
pub use embedded_fonts::{
    UiEmbeddedFontCatalog, barlow_condensed_medium, register_barlow_condensed_medium,
    register_embedded_ui_font, register_ui_font_face_if_used,
};
pub mod formatting;
pub mod layout;
mod text_buffer;
use text_buffer::TextBuffer;
// ECS components must be nameable by the widget crate. Keep this bridge
// separate from the application API and out of generated documentation.
#[doc(hidden)]
pub mod __private {
    pub use super::text_buffer::TextBuffer;

    // The text and widget plugins can also be installed independently.
    pub fn install_editor_sync(app: &mut bevy_app::App) {
        use bevy_ecs::schedule::IntoScheduleConfigs;
        #[derive(bevy_ecs::resource::Resource)]
        struct Installed;
        if !app.world().contains_resource::<Installed>() {
            app.insert_resource(Installed).add_systems(
                bevy_app::Update,
                super::text_document::sync_editors
                    .in_set(bbui_core::UiSystems::TextMeasure)
                    .before(super::sync_ui_font_assets),
            );
        }
    }
}
mod text_document;
pub use text_document::{DocumentLink, EditorState, TextDocument};
pub mod ui_layout;

pub use font_assets::{
    UI_DEFAULT_FONT_DATA, UI_DEFAULT_FONT_FAMILY, UI_SYMBOL_FONT_DATA, UI_SYMBOL_FONT_FAMILY,
    UiFontAsset, UiFontAssetState, UiFontAssetStatus, UiFontFace, register_default_ui_font,
    resolve_text_font, sync_ui_font_assets, ui_default_text_font,
};
pub use formatting::format_float;
pub use layout::{
    BevyTextLayoutConfig, GlyphPlacement, MonospaceMeasurer, TextBounds, TextLayout, TextMeasurer,
    TextRect, UiTextRun, UiTextRuns,
};
pub use text_buffer::{
    AnchorBias, CaretAffinity, ImeComposition, InvalidTextEdit, TextAnchor, TextCaretPosition,
    TextEdit, TextRange, UiExternalClipboard, UiMultiline, UiReadOnly, UiSubmitOnEnter,
};
pub use ui_layout::{
    UiCaption, UiTextLayout, collect_text_widget_changes, measure_text_intrinsics, take_text_sync,
    update_text_layouts, update_text_layouts_if_dirty,
};

#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct UiClipboard(pub String);

#[derive(Resource, Debug, Default)]
pub struct UiTextUndoFallback {
    targets: HashSet<Entity>,
}

impl UiTextUndoFallback {
    pub fn needs_global_undo(&self, target: Entity) -> bool {
        self.targets.contains(&target)
    }
}

pub struct TextPlugin;

impl Plugin for TextPlugin {
    fn build(&self, app: &mut App) {
        __private::install_editor_sync(app);
        app.init_resource::<UiClipboard>()
            .init_resource::<UiDirty>()
            .init_resource::<ui_layout::TextWorkCache>()
            .init_resource::<UiTextUndoFallback>()
            .init_resource::<UiRoutedEvents>()
            .init_resource::<Assets<Font>>()
            .init_resource::<TextPipeline>()
            .init_resource::<FontCx>()
            .init_resource::<LayoutCx>()
            .init_resource::<bbui_style::Theme>()
            .add_systems(
                Update,
                (
                    sync_ui_font_assets,
                    ui_layout::collect_text_changes,
                    measure_text_intrinsics,
                )
                    .chain()
                    .in_set(UiSystems::TextMeasure),
            )
            .add_systems(
                Update,
                register_default_ui_font
                    .in_set(UiSystems::TextMeasure)
                    .before(measure_text_intrinsics),
            )
            .add_systems(
                Update,
                (
                    process_text_events,
                    ui_layout::collect_text_changes,
                    update_text_layouts,
                )
                    .chain()
                    .in_set(UiSystems::Text),
            );
        register_default_ui_font(app.world_mut());
        app.add_observer(embedded_fonts::register_ui_font_face_on_insert);
        macro_rules! register_text_removals {
            ($($component:ty),+ $(,)?) => {
                $(app.add_observer(mark_text_component_removed::<$component>);)+
            };
        }
        register_text_removals!(
            TextBuffer,
            UiTextLayout,
            bbui_layout::UiLayoutNode,
            bbui_layout::UiLayoutResult,
            bbui_style::UiComputedStyle,
            bbui_core::UiParent,
        );
    }
}

fn mark_text_component_removed<T: Component>(on: On<Remove<T>>, mut dirty: ResMut<UiDirty>) {
    for domain in [
        UiDirtyDomain::TextMeasure,
        UiDirtyDomain::TextLayout,
        UiDirtyDomain::TextSync,
    ] {
        dirty.mark(domain, on.entity);
    }
}

/// Apply routed text, IME, editing, and clipboard commands to focused text
/// buffers. Widget systems run afterward and observe the updated buffer.
pub fn process_text_events(world: &mut World) {
    let edit_time = world
        .get_resource::<Time>()
        .map(|time| time.elapsed_secs_f64());
    if let Some(mut fallback) = world.get_resource_mut::<UiTextUndoFallback>() {
        fallback.targets.clear();
    }
    let events = world
        .get_resource::<UiRoutedEvents>()
        .map(|events| events.events.clone())
        .unwrap_or_default();
    for event in events {
        match event {
            UiRoutedEvent::Text { target, text, .. } if !text.is_empty() => {
                if !is_read_only(world, target) {
                    with_text_buffer_mut(world, target, |buffer| {
                        if let Some(now) = edit_time {
                            buffer.begin_timed_edit(now);
                        }
                        buffer.insert_text(&text);
                    });
                }
            }
            UiRoutedEvent::ImePreedit {
                target,
                text,
                cursor_range,
                ..
            } => {
                with_text_buffer_mut(world, target, |buffer| {
                    buffer.break_undo_group();
                    buffer.set_composition(
                        text,
                        cursor_range.map(|range| TextRange::new(range[0], range[1])),
                    );
                });
            }
            UiRoutedEvent::ImeCommit { target, text, .. } => {
                if !is_read_only(world, target) {
                    with_text_buffer_mut(world, target, |buffer| {
                        if let Some(now) = edit_time {
                            buffer.begin_timed_edit(now);
                        }
                        buffer.commit_composition(Some(&text));
                    });
                }
            }
            UiRoutedEvent::ImeDisabled { target, .. } => {
                with_text_buffer_mut(world, target, |buffer| {
                    buffer.cancel_composition();
                    buffer.break_undo_group();
                });
            }
            UiRoutedEvent::Key {
                target,
                key,
                pressed: true,
                modifiers,
                ..
            } if world.get::<bbui_core::UiSelectionAnchor>(target).is_none() => {
                // Document buffers are projections. Their selection model owns navigation.
                process_key(world, target, key, modifiers, edit_time);
            }
            _ => {}
        }
    }
}

fn process_key(
    world: &mut World,
    target: Entity,
    key: UiKeyCode,
    modifiers: UiModifiers,
    edit_time: Option<f64>,
) {
    let primary = modifiers.control || modifiers.super_key;
    if key == UiKeyCode::Enter
        && !modifiers.shift
        && !primary
        && world.get::<UiSubmitOnEnter>(target).is_some()
    {
        return;
    }
    let read_only = is_read_only(world, target);
    let external_clipboard = world.get::<UiExternalClipboard>(target).is_some();
    let mut text_layout = world.get::<UiTextLayout>(target).cloned();
    let multiline = world.get::<UiMultiline>(target).is_some()
        || text_layout.as_ref().is_some_and(|layout| layout.multiline);
    let retain_visual_x = multiline && matches!(key, UiKeyCode::ArrowUp | UiKeyCode::ArrowDown);
    if !retain_visual_x && let Some(layout) = text_layout.as_mut() {
        layout.reset_visual_navigation();
    }
    let clipboard = world
        .get_resource::<UiClipboard>()
        .map(|clipboard| clipboard.0.clone())
        .unwrap_or_default();
    let mut clipboard_update = None;
    let mut local_history_result = None;
    let has_buffer = with_text_buffer_mut(world, target, |buffer| {
        if matches!(
            key,
            UiKeyCode::Backspace | UiKeyCode::Delete | UiKeyCode::Enter
        ) && let Some(now) = edit_time
        {
            buffer.begin_timed_edit(now);
        }
        match (key, primary, modifiers.shift) {
            (UiKeyCode::A, true, _) => buffer.select_all(),
            (UiKeyCode::C, true, _) if !external_clipboard => clipboard_update = buffer.copy(),
            (UiKeyCode::X, true, _) if !read_only && !external_clipboard => {
                clipboard_update = buffer.cut()
            }
            (UiKeyCode::V, true, _) if !read_only && !external_clipboard => {
                buffer.paste(&clipboard);
            }
            (UiKeyCode::Z, true, true) | (UiKeyCode::Y, true, _) => {
                local_history_result = Some(if read_only { false } else { buffer.redo() });
            }
            (UiKeyCode::Z, true, false) => {
                local_history_result = Some(if read_only { false } else { buffer.undo() });
            }
            (UiKeyCode::ArrowLeft, true, extend) => buffer.move_word_left(extend),
            (UiKeyCode::ArrowRight, true, extend) => buffer.move_word_right(extend),
            (UiKeyCode::ArrowLeft, false, extend) if multiline => {
                let moved = text_layout
                    .as_mut()
                    .and_then(|layout| layout.move_caret_visual_horizontal(buffer, false, extend));
                if moved.is_none() && buffer.composition().is_none() {
                    buffer.move_left(extend);
                }
            }
            (UiKeyCode::ArrowRight, false, extend) if multiline => {
                let moved = text_layout
                    .as_mut()
                    .and_then(|layout| layout.move_caret_visual_horizontal(buffer, true, extend));
                if moved.is_none() && buffer.composition().is_none() {
                    buffer.move_right(extend);
                }
            }
            (UiKeyCode::ArrowLeft, _, extend) => buffer.move_left(extend),
            (UiKeyCode::ArrowRight, _, extend) => buffer.move_right(extend),
            (UiKeyCode::ArrowUp, _, extend) if multiline => {
                let moved = text_layout
                    .as_mut()
                    .and_then(|layout| layout.move_caret_visual_line(buffer, false, extend));
                if moved.is_none() && buffer.composition().is_none() {
                    buffer.move_vertical(false, extend);
                }
            }
            (UiKeyCode::ArrowDown, _, extend) if multiline => {
                let moved = text_layout
                    .as_mut()
                    .and_then(|layout| layout.move_caret_visual_line(buffer, true, extend));
                if moved.is_none() && buffer.composition().is_none() {
                    buffer.move_vertical(true, extend);
                }
            }
            (UiKeyCode::ArrowUp, _, extend) => buffer.move_vertical(false, extend),
            (UiKeyCode::ArrowDown, _, extend) => buffer.move_vertical(true, extend),
            (UiKeyCode::Home, true, extend) => buffer.move_document_start(extend),
            (UiKeyCode::End, true, extend) => buffer.move_document_end(extend),
            (UiKeyCode::Home, false, extend) if multiline => {
                let moved = text_layout
                    .as_mut()
                    .and_then(|layout| layout.move_caret_visual_line_edge(buffer, false, extend));
                if moved.is_none() {
                    buffer.move_home(extend);
                }
            }
            (UiKeyCode::End, false, extend) if multiline => {
                let moved = text_layout
                    .as_mut()
                    .and_then(|layout| layout.move_caret_visual_line_edge(buffer, true, extend));
                if moved.is_none() {
                    buffer.move_end(extend);
                }
            }
            (UiKeyCode::Home, _, extend) => buffer.move_home(extend),
            (UiKeyCode::End, _, extend) => buffer.move_end(extend),
            (UiKeyCode::Backspace, true, _) if !read_only => {
                buffer.delete_word_backward();
            }
            (UiKeyCode::Delete, true, _) if !read_only => {
                buffer.delete_word_forward();
            }
            (UiKeyCode::Backspace, false, _) if !read_only => {
                buffer.delete_backward();
            }
            (UiKeyCode::Delete, false, _) if !read_only => {
                buffer.delete_forward();
            }
            (UiKeyCode::Enter, false, _) if !read_only && multiline => {
                buffer.insert_text("\n");
            }
            _ => {}
        }
    });
    if world.get::<UiTextLayout>(target).is_some()
        && let Some(layout) = text_layout
    {
        world.entity_mut(target).insert(layout);
    }
    if has_buffer
        && primary
        && matches!(key, UiKeyCode::Z | UiKeyCode::Y)
        && local_history_result == Some(false)
        && let Some(mut fallback) = world.get_resource_mut::<UiTextUndoFallback>()
    {
        fallback.targets.insert(target);
    }
    if let Some(value) = clipboard_update
        && let Some(mut clipboard) = world.get_resource_mut::<UiClipboard>()
    {
        clipboard.0 = value;
    }
}

fn is_read_only(world: &World, entity: Entity) -> bool {
    world.get::<UiReadOnly>(entity).is_some()
}

fn with_text_buffer_mut(
    world: &mut World,
    entity: Entity,
    update: impl FnOnce(&mut TextBuffer),
) -> bool {
    if let Some(mut buffer) = world.get_mut::<TextBuffer>(entity) {
        update(&mut buffer);
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn key(target: Entity, key: UiKeyCode, modifiers: UiModifiers) -> UiRoutedEvent {
        UiRoutedEvent::Key {
            window: Entity::PLACEHOLDER,
            target,
            key,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn submit_on_enter_preserves_shift_enter_newline() {
        let mut world = World::new();
        world.init_resource::<UiRoutedEvents>();
        let target = world
            .spawn((TextBuffer::new("hello"), UiMultiline, UiSubmitOnEnter))
            .id();
        world.resource_mut::<UiRoutedEvents>().events =
            vec![key(target, UiKeyCode::Enter, UiModifiers::default())];
        process_text_events(&mut world);
        assert_eq!(world.get::<TextBuffer>(target).unwrap().as_str(), "hello");

        world.resource_mut::<UiRoutedEvents>().events = vec![key(
            target,
            UiKeyCode::Enter,
            UiModifiers {
                shift: true,
                ..UiModifiers::default()
            },
        )];
        process_text_events(&mut world);
        assert_eq!(world.get::<TextBuffer>(target).unwrap().as_str(), "hello\n");
    }

    #[test]
    fn routed_typing_uses_elapsed_time_for_local_undo_boundaries() {
        let mut world = World::new();
        world.init_resource::<UiRoutedEvents>();
        world.init_resource::<Time>();
        let target = world.spawn(TextBuffer::default()).id();
        for (delay, text) in [(0, "a"), (200, "b"), (900, "c")] {
            world
                .resource_mut::<Time>()
                .advance_by(Duration::from_millis(delay));
            world.resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Text {
                window: Entity::PLACEHOLDER,
                target,
                text: text.to_owned(),
            }];
            process_text_events(&mut world);
        }
        let mut buffer = world.get_mut::<TextBuffer>(target).unwrap();
        assert_eq!(buffer.as_str(), "abc");
        assert_eq!(buffer.undo_len(), 2);
        assert!(buffer.undo());
        assert_eq!(buffer.as_str(), "ab");
    }

    #[test]
    fn routed_text_and_clipboard_commands_update_component_before_widgets() {
        let mut world = World::new();
        world.init_resource::<UiRoutedEvents>();
        world.init_resource::<UiClipboard>();
        let target = world.spawn(TextBuffer::new("hello")).id();
        world
            .get_mut::<TextBuffer>(target)
            .unwrap()
            .set_selection(0, 5);
        world.resource_mut::<UiRoutedEvents>().events = vec![key(
            target,
            UiKeyCode::C,
            UiModifiers {
                control: true,
                ..UiModifiers::default()
            },
        )];
        process_text_events(&mut world);
        assert_eq!(world.resource::<UiClipboard>().0, "hello");

        world
            .get_mut::<TextBuffer>(target)
            .unwrap()
            .set_selection(0, 5);
        world.resource_mut::<UiRoutedEvents>().events[0] = key(
            target,
            UiKeyCode::X,
            UiModifiers {
                control: true,
                ..UiModifiers::default()
            },
        );
        process_text_events(&mut world);
        assert_eq!(world.get::<TextBuffer>(target).unwrap().as_str(), "");

        world.resource_mut::<UiRoutedEvents>().events[0] = key(
            target,
            UiKeyCode::V,
            UiModifiers {
                control: true,
                ..UiModifiers::default()
            },
        );
        process_text_events(&mut world);
        assert_eq!(world.get::<TextBuffer>(target).unwrap().as_str(), "hello");
    }

    #[test]
    fn multiline_clipboard_and_local_undo_preserve_newlines_and_selection_direction() {
        let mut world = World::new();
        world.init_resource::<UiRoutedEvents>();
        world.init_resource::<UiClipboard>();
        let original = "first line\nsecond line";
        let target = world.spawn((TextBuffer::new(original), UiMultiline)).id();
        world
            .get_mut::<TextBuffer>(target)
            .unwrap()
            .set_selection_with_affinity(
                original.len(),
                0,
                CaretAffinity::Upstream,
                CaretAffinity::Downstream,
            );
        let control = UiModifiers {
            control: true,
            ..UiModifiers::default()
        };

        world.resource_mut::<UiRoutedEvents>().events = vec![key(target, UiKeyCode::C, control)];
        process_text_events(&mut world);
        assert_eq!(world.resource::<UiClipboard>().0, original);

        world.resource_mut::<UiRoutedEvents>().events = vec![key(target, UiKeyCode::X, control)];
        process_text_events(&mut world);
        assert_eq!(world.get::<TextBuffer>(target).unwrap().as_str(), "");
        world.resource_mut::<UiRoutedEvents>().events = vec![key(target, UiKeyCode::Z, control)];
        process_text_events(&mut world);
        let buffer = world.get::<TextBuffer>(target).unwrap();
        assert_eq!(buffer.as_str(), original);
        assert_eq!(buffer.anchor(), original.len());
        assert_eq!(buffer.caret(), 0, "undo restores the backward selection");
        assert_eq!(buffer.anchor_affinity(), CaretAffinity::Upstream);
        assert_eq!(buffer.caret_affinity(), CaretAffinity::Downstream);

        world.resource_mut::<UiRoutedEvents>().events = vec![key(
            target,
            UiKeyCode::Z,
            UiModifiers {
                shift: true,
                ..control
            },
        )];
        process_text_events(&mut world);
        assert_eq!(world.get::<TextBuffer>(target).unwrap().as_str(), "");

        world.resource_mut::<UiClipboard>().0 = "pasted\ntext\nwith lines".into();
        world.resource_mut::<UiRoutedEvents>().events = vec![key(target, UiKeyCode::V, control)];
        process_text_events(&mut world);
        assert_eq!(
            world.get::<TextBuffer>(target).unwrap().as_str(),
            "pasted\ntext\nwith lines"
        );
        world.resource_mut::<UiRoutedEvents>().events = vec![key(target, UiKeyCode::Z, control)];
        process_text_events(&mut world);
        assert_eq!(world.get::<TextBuffer>(target).unwrap().as_str(), "");
    }

    #[test]
    fn routed_ime_commit_and_read_only_behavior_are_respected() {
        let mut world = World::new();
        world.init_resource::<UiRoutedEvents>();
        world.init_resource::<UiClipboard>();
        let target = world.spawn((TextBuffer::default(), UiReadOnly)).id();
        world
            .resource_mut::<UiRoutedEvents>()
            .events
            .push(UiRoutedEvent::ImePreedit {
                window: Entity::PLACEHOLDER,
                target,
                text: "仮".into(),
                cursor_range: Some([0, 3]),
            });
        world
            .resource_mut::<UiRoutedEvents>()
            .events
            .push(UiRoutedEvent::ImeCommit {
                window: Entity::PLACEHOLDER,
                target,
                text: "仮".into(),
            });
        process_text_events(&mut world);
        assert_eq!(world.get::<TextBuffer>(target).unwrap().as_str(), "");
        assert!(
            world
                .get::<TextBuffer>(target)
                .unwrap()
                .composition()
                .is_some()
        );
    }

    #[test]
    fn direct_text_buffer_component_uses_external_clipboard_bridge() {
        let mut world = World::new();
        world.init_resource::<UiRoutedEvents>();
        world.init_resource::<UiClipboard>();
        let target = world
            .spawn((TextBuffer::new("abc"), UiExternalClipboard))
            .id();
        world.resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Text {
            window: Entity::PLACEHOLDER,
            target,
            text: "!".into(),
        }];
        process_text_events(&mut world);
        assert_eq!(world.get::<TextBuffer>(target).unwrap().as_str(), "abc!");
        world
            .get_mut::<TextBuffer>(target)
            .unwrap()
            .set_selection(0, 3);
        world.resource_mut::<UiRoutedEvents>().events = vec![key(
            target,
            UiKeyCode::X,
            UiModifiers {
                control: true,
                ..UiModifiers::default()
            },
        )];
        process_text_events(&mut world);
        assert_eq!(world.get::<TextBuffer>(target).unwrap().as_str(), "abc!");
        assert!(world.resource::<UiClipboard>().0.is_empty());
    }
}
