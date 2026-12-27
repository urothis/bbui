use super::*;
use crate::WidgetPlugin;
use crate::WidgetStatus;
use crate::{ListItem, PanelOrderStore, WidgetNode, WidgetTree};
use bbui_core::{
    CorePlugin, UiChildren, UiFocusable, UiHitBox, UiInputEvent, UiInputQueue, UiKey, UiKeyCode,
    UiModifiers, UiNode, UiRect, UiRoutedEvent, UiRoutedEvents, UiTabIndex,
};
use bbui_style::{UiStyleDeclaration, UiStyleRule, UiStyleSelector};
use bevy_app::App;

#[test]
fn button_pointer_status_tracks_press_leave_reentry_and_cancel() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let button = app
        .world_mut()
        .spawn((Button::new("Open"), crate::PressVisualScale(0.97)))
        .id();
    let send = |app: &mut App, event| {
        app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![event];
        app.update();
    };
    send(
        &mut app,
        UiRoutedEvent::PointerEnter {
            window,
            target: button,
        },
    );
    assert_eq!(
        app.world().get::<Button>(button).unwrap().status,
        WidgetStatus::Hovered
    );
    send(
        &mut app,
        UiRoutedEvent::PointerDown {
            window,
            target: button,
            button: UiPointerButton::Primary,
            position: [4.0, 4.0],
        },
    );
    assert_eq!(
        app.world().get::<Button>(button).unwrap().status,
        WidgetStatus::Pressed
    );
    assert_eq!(
        app.world().get::<bbui_render::UiVisualScale>(button),
        Some(&bbui_render::UiVisualScale(0.97))
    );
    send(
        &mut app,
        UiRoutedEvent::PointerLeave {
            window,
            target: button,
        },
    );
    assert_eq!(
        app.world().get::<Button>(button).unwrap().status,
        WidgetStatus::Idle
    );
    assert!(
        app.world()
            .get::<bbui_render::UiVisualScale>(button)
            .is_none()
    );
    send(
        &mut app,
        UiRoutedEvent::PointerEnter {
            window,
            target: button,
        },
    );
    assert_eq!(
        app.world().get::<Button>(button).unwrap().status,
        WidgetStatus::Pressed
    );
    assert_eq!(
        app.world().get::<bbui_render::UiVisualScale>(button),
        Some(&bbui_render::UiVisualScale(0.97))
    );
    send(
        &mut app,
        UiRoutedEvent::PointerCancel {
            window,
            target: button,
        },
    );
    assert_eq!(
        app.world().get::<Button>(button).unwrap().status,
        WidgetStatus::Idle
    );
    assert!(
        app.world()
            .get::<bbui_render::UiVisualScale>(button)
            .is_none()
    );
    assert!(
        app.world()
            .resource::<WidgetInteractionState>()
            .pressed_buttons
            .is_empty()
    );
    app.world_mut().entity_mut(button).insert(UiHitBox {
        window: Some(window),
        rect: UiRect::new(0.0, 0.0, 20.0, 20.0),
        clip: None,
        z_index: 0,
    });
    send(
        &mut app,
        UiRoutedEvent::PointerDown {
            window,
            target: button,
            button: UiPointerButton::Primary,
            position: [4.0, 4.0],
        },
    );
    send(
        &mut app,
        UiRoutedEvent::PointerUp {
            window,
            target: button,
            button: UiPointerButton::Primary,
            position: [4.0, 4.0],
            cancelled: false,
        },
    );
    assert_eq!(
        app.world().get::<Button>(button).unwrap().status,
        WidgetStatus::Hovered
    );
    app.world_mut().get_mut::<Button>(button).unwrap().enabled = false;
    send(
        &mut app,
        UiRoutedEvent::PointerDown {
            window,
            target: button,
            button: UiPointerButton::Primary,
            position: [4.0, 4.0],
        },
    );
    assert_eq!(
        app.world().get::<Button>(button).unwrap().status,
        WidgetStatus::Disabled
    );
}

#[test]
fn removing_meter_value_text_invalidates_accessibility_only() {
    let mut world = World::new();
    let meter = world
        .spawn((
            UiNode,
            MeterValue {
                value: 34.0,
                min: 0.0,
                max: 80.0,
            },
            MeterValueText("43%, below threshold".into()),
        ))
        .id();
    collect_widget_paint_changes(&mut world);
    world.resource_mut::<UiDirty>().take(UiDirtyDomain::Paint);
    world
        .resource_mut::<UiDirty>()
        .take(UiDirtyDomain::Accessibility);
    world.clear_trackers();

    world.entity_mut(meter).remove::<MeterValueText>();
    collect_widget_paint_changes(&mut world);
    let dirty = world.resource::<UiDirty>();
    assert!(dirty.is_marked(UiDirtyDomain::Accessibility, meter));
    assert!(!dirty.is_marked(UiDirtyDomain::Paint, meter));
}

#[test]
fn switch_animates_state_changes_and_snaps_for_reduced_motion() {
    for role in ["switch", "switch-square", "switch-row", "switch-row-square"] {
        let mut world = World::new();
        world.insert_resource(Theme::default());
        world.init_resource::<UiDirty>();
        world.init_resource::<SwitchRoleRegistry>();
        let switch = world
            .spawn((Checkbox::new("", true), UiRole(role.into())))
            .id();

        sync_switch_animations(&mut world);
        assert_eq!(world.get::<SwitchAnimation>(switch).unwrap().progress, 1.0);

        world.get_mut::<Checkbox>(switch).unwrap().toggle();
        sync_switch_animations(&mut world);
        let moving = world.get::<SwitchAnimation>(switch).unwrap().progress;
        assert!(moving > 0.0 && moving < 1.0);

        world.insert_resource(bbui_style::UiReducedMotion(true));
        sync_switch_animations(&mut world);
        assert_eq!(world.get::<SwitchAnimation>(switch).unwrap().progress, 0.0);

        world.get_mut::<Checkbox>(switch).unwrap().toggle();
        sync_switch_animations(&mut world);
        assert_eq!(world.get::<SwitchAnimation>(switch).unwrap().progress, 1.0);
    }
}

#[test]
fn settled_switch_has_no_idle_work() {
    let mut world = World::new();
    world.insert_resource(Theme::default());
    world.init_resource::<UiDirty>();
    world.init_resource::<SwitchRoleRegistry>();
    let switch = world
        .spawn((Checkbox::new("", true), UiRole("switch".into())))
        .id();
    sync_switch_animations(&mut world);
    world.clear_trackers();
    assert!(switch_work_items(&mut world).is_empty());
    world.get_mut::<Checkbox>(switch).unwrap().toggle();
    sync_switch_animations(&mut world);
    assert!(world.get::<SwitchAnimating>(switch).is_some());
    let first = world.get::<SwitchAnimation>(switch).unwrap().progress;
    world.clear_trackers();
    sync_switch_animations(&mut world);
    assert!(world.get::<SwitchAnimating>(switch).is_some());
    assert!(world.get::<SwitchAnimation>(switch).unwrap().progress < first);
    world.insert_resource(bbui_style::UiReducedMotion(true));
    sync_switch_animations(&mut world);
    assert!(world.get::<SwitchAnimating>(switch).is_none());
    world.clear_trackers();
    assert!(switch_work_items(&mut world).is_empty());
}

#[test]
fn stepper_buttons_use_numeric_action_and_emit_value_changes() {
    let mut world = World::new();
    let stepper = WidgetTree::new(WidgetNode::stepper(
        "Panel width",
        320.0,
        300.0,
        330.0,
        10.0,
    ))
    .spawn(&mut world, None)
    .unwrap();
    let children = world.get::<UiChildren>(stepper).unwrap().0.clone();
    let (decrease, field, increase) = (children[0], children[1], children[2]);
    let mut events = Vec::new();

    apply_action(
        &mut world,
        WidgetAction::new(increase, WidgetActionKind::Activate),
        &mut events,
    );
    assert_eq!(
        world.get::<NumericField>(field).unwrap().value_projection(),
        330.0
    );
    assert!(events.iter().any(|event| matches!(
        event,
        WidgetEvent::ValueChanged {
            target,
            before: WidgetValue::Number(320.0),
            after: WidgetValue::Number(330.0),
        } if *target == field
    )));

    events.clear();
    activate_target(&mut world, increase, 1, &mut events);
    assert_eq!(
        world.get::<NumericField>(field).unwrap().value_projection(),
        330.0
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, WidgetEvent::ValueChanged { .. }))
    );

    events.clear();
    activate_target(&mut world, decrease, 1, &mut events);
    assert_eq!(
        world.get::<NumericField>(field).unwrap().value_projection(),
        320.0
    );
}

fn browser_items(world: &mut World, owner: Entity) -> Vec<(Entity, FileBrowserItem)> {
    let mut query = world.query::<(Entity, &FileBrowserItem)>();
    query
        .iter(world)
        .filter(|(entity, item)| {
            item.owner == owner
                && world
                    .get::<UiVisible>(*entity)
                    .is_some_and(|visible| visible.0)
        })
        .map(|(entity, item)| (entity, item.clone()))
        .collect()
}

fn collection_items(world: &mut World, owner: Entity) -> Vec<(Entity, CollectionItemControl)> {
    let mut query = world.query::<(Entity, &CollectionItemControl)>();
    query
        .iter(world)
        .filter(|(_, item)| item.owner == owner)
        .map(|(entity, item)| (entity, item.clone()))
        .collect()
}

fn data_table_cells(world: &mut World, owner: Entity) -> Vec<(Entity, DataTableCellControl)> {
    let mut query = world.query::<(Entity, &DataTableCellControl)>();
    query
        .iter(world)
        .filter(|(_, cell)| cell.owner == owner)
        .map(|(entity, cell)| (entity, cell.clone()))
        .collect()
}

fn data_table_headers(world: &mut World, owner: Entity) -> Vec<(Entity, DataTableHeaderControl)> {
    let mut query = world.query::<(Entity, &DataTableHeaderControl)>();
    query
        .iter(world)
        .filter(|(_, header)| header.owner == owner)
        .map(|(entity, header)| (entity, header.clone()))
        .collect()
}

fn sample_table(rows: usize) -> DataTable {
    DataTable {
        columns: vec![
            crate::TableColumn::new("Name", 104.0),
            crate::TableColumn::new("Type", 92.0),
        ],
        rows: (0..rows)
            .map(|index| crate::TableRow {
                id: index as u64 + 1,
                cells: vec![
                    format!("Object {index:03}"),
                    if index % 2 == 0 {
                        "Mesh".into()
                    } else {
                        "Light".into()
                    },
                ],
            })
            .collect(),
        ..DataTable::default()
    }
}

#[path = "tests/browser_input.rs"]
mod browser_input;
#[path = "tests/checkbox_gestures.rs"]
mod checkbox_gestures;
#[path = "tests/collection_browser_input.rs"]
mod collection_browser_input;
#[path = "tests/collections_tree_preview.rs"]
mod collections_tree_preview;
#[path = "tests/color_editor_paint.rs"]
mod color_editor_paint;
#[path = "tests/curve_input.rs"]
mod curve_input;
#[path = "tests/data_table_views.rs"]
mod data_table_views;
#[path = "tests/editor_semantic_paint.rs"]
mod editor_semantic_paint;
#[path = "tests/file_browser_history.rs"]
mod file_browser_history;
#[path = "tests/focus_text_history.rs"]
mod focus_text_history;
#[path = "tests/graph_input.rs"]
mod graph_input;
#[path = "tests/graph_views_and_ports.rs"]
mod graph_views_and_ports;
#[path = "tests/incremental_paint_cache.rs"]
mod incremental_paint_cache;
#[path = "tests/initial_paint.rs"]
mod initial_paint;
#[path = "tests/menu_keyboard.rs"]
mod menu_keyboard;
#[path = "tests/menu_tooltip_routing.rs"]
mod menu_tooltip_routing;
#[path = "tests/numeric_slider_gestures.rs"]
mod numeric_slider_gestures;
#[path = "tests/option_controls.rs"]
mod option_controls;
#[path = "tests/paint_controls.rs"]
mod paint_controls;
#[path = "tests/paint_order_and_theme.rs"]
mod paint_order_and_theme;
#[path = "tests/panel_gestures.rs"]
mod panel_gestures;
#[path = "tests/panel_runtime.rs"]
mod panel_runtime;
#[path = "tests/ramp_input.rs"]
mod ramp_input;
#[path = "tests/table_input.rs"]
mod table_input;
#[path = "tests/text_editing_history.rs"]
mod text_editing_history;
#[path = "tests/textarea_layout_input.rs"]
mod textarea_layout_input;
#[path = "tests/tooltip_menu_paint.rs"]
mod tooltip_menu_paint;
#[path = "tests/virtual_view_sync.rs"]
mod virtual_view_sync;

use ramp_input::*;
use text_editing_history::*;
use virtual_view_sync::*;
