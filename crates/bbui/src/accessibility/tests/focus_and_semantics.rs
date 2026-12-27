use super::*;

#[test]
fn virtual_choice_tab_and_panel_expose_tab_roles() {
    let mut world = World::new();
    let list = world.spawn((UiNode, UiTabList)).id();
    let tab = world
        .spawn((
            UiNode,
            UiTab { selected: true },
            RadioOptionControl {
                owner: list,
                index: 0,
                label: "SYSTEM".into(),
                enabled: true,
                selected: true,
            },
        ))
        .id();
    let panel = world
        .spawn((
            UiNode,
            bbui_style::UiRole::new("tabpanel"),
            UiAccessibleName("SYSTEM panel".into()),
        ))
        .id();
    sync_accessibility(&mut world);
    assert_eq!(
        world.get::<AccessibilityNode>(list).unwrap().0.role(),
        Role::TabList
    );
    let tab_node = &world.get::<AccessibilityNode>(tab).unwrap().0;
    assert_eq!(tab_node.role(), Role::Tab);
    assert_eq!(tab_node.is_selected(), Some(true));
    assert_eq!(
        world.get::<AccessibilityNode>(panel).unwrap().0.role(),
        Role::TabPanel
    );
}

#[test]
fn emergency_hex_exposes_one_image_or_no_decorative_nodes() {
    use bbui_eva::overlays::{EmergencyHexOptions, emergency_hex_with};
    use bbui_eva::{EvaTheme, EvaVisuals};
    use bbui_widgets::WidgetTree;

    let theme = EvaTheme::default();
    let visuals = EvaVisuals::default();
    let mut world = World::new();
    let tile = WidgetTree::new(emergency_hex_with(
        &theme,
        "EMERGENCY",
        EmergencyHexOptions::default(),
        &visuals,
    ))
    .spawn(&mut world, None)
    .unwrap();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(tile).unwrap().0;
    assert_eq!(node.role(), Role::Image);
    assert_eq!(node.label(), Some("EMERGENCY"));
    let child = world.get::<UiChildren>(tile).unwrap().0[0];
    assert!(world.get::<AccessibilityNode>(child).is_none());

    let decorative = WidgetTree::new(emergency_hex_with(
        &theme,
        "EMERGENCY",
        EmergencyHexOptions {
            decorative: true,
            ..Default::default()
        },
        &visuals,
    ))
    .spawn(&mut world, None)
    .unwrap();
    sync_accessibility(&mut world);
    assert!(world.get::<AccessibilityNode>(decorative).is_none());
    let child = world.get::<UiChildren>(decorative).unwrap().0[0];
    assert!(world.get::<AccessibilityNode>(child).is_none());
}

#[test]
fn numeric_meter_uses_meter_role_and_preserves_host_bounds() {
    use bbui_widgets::{MeterValue, MeterValueText, WidgetNode, WidgetTree};

    let mut world = World::new();
    let value = WidgetNode::label("34")
        .with_meter_value(MeterValue {
            value: 34.0,
            min: 0.0,
            max: 80.0,
        })
        .with_component(MeterValueText("43%, below threshold".into()))
        .with_accessible_name("Disk 1");
    let root = WidgetTree::new(value).spawn(&mut world, None).unwrap();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(root).unwrap().0;
    assert_eq!(node.role(), Role::Meter);
    assert_eq!(node.label(), Some("Disk 1"));
    assert_eq!(node.value(), Some("43%, below threshold"));
    assert_eq!(node.numeric_value(), Some(34.0));
    assert_eq!(node.min_numeric_value(), Some(0.0));
    assert_eq!(node.max_numeric_value(), Some(80.0));
}

#[test]
fn eva_composed_readout_keeps_nested_button_accessible() {
    use bbui_eva::display::{StatTileOptions, stat_tile_with};
    use bbui_eva::{EvaTheme, EvaVisuals};
    use bbui_widgets::{WidgetNode, WidgetTree};

    let mut world = World::new();
    let root = WidgetTree::new(stat_tile_with(
        &EvaTheme::default(),
        &StatTileOptions {
            label: Some("SYSTEM".into()),
            value: Some(WidgetNode::button("Inspect").with_key("inspect").into()),
            ..Default::default()
        },
        &EvaVisuals::default(),
    ))
    .spawn(&mut world, None)
    .unwrap();
    sync_accessibility(&mut world);
    assert_eq!(
        world.get::<AccessibilityNode>(root).unwrap().0.label(),
        Some("SYSTEM")
    );
    assert!(world.iter_entities().any(|entry| {
        entry
            .get::<bbui_core::UiKey>()
            .is_some_and(|key| key.0 == "inspect")
            && entry.get::<AccessibilityNode>().is_some_and(|node| {
                node.0.role() == Role::Button && node.0.label() == Some("Inspect")
            })
    }));
}

#[test]
fn eva_composed_level_label_preserves_meter_name_and_nested_action() {
    use bbui_eva::telemetry::{LevelBarColumn, LevelBarsOptions, level_bars_with};
    use bbui_eva::{EvaTheme, EvaVisuals};
    use bbui_widgets::{WidgetNode, WidgetTree};

    let mut world = World::new();
    let root = WidgetTree::new(
        level_bars_with(
            &EvaTheme::default(),
            &[LevelBarColumn {
                id: "power".into(),
                label: Some(
                    WidgetNode::button("Inspect")
                        .with_key("inspect-power")
                        .into(),
                ),
                value: 62.0,
                max: None,
                tone: None,
                color: None,
            }],
            &LevelBarsOptions::default(),
            &EvaVisuals::default(),
        )
        .unwrap(),
    )
    .spawn(&mut world, None)
    .unwrap();
    sync_accessibility(&mut world);
    assert_eq!(
        world.get::<AccessibilityNode>(root).unwrap().0.label(),
        Some("Level bars")
    );
    assert!(world.iter_entities().any(|entry| {
        entry
            .get::<AccessibilityNode>()
            .is_some_and(|node| node.0.role() == Role::Meter && node.0.label() == Some("power"))
    }));
    assert!(world.iter_entities().any(|entry| {
        entry
            .get::<bbui_core::UiKey>()
            .is_some_and(|key| key.0 == "inspect-power")
            && entry.get::<AccessibilityNode>().is_some_and(|node| {
                node.0.role() == Role::Button && node.0.label() == Some("Inspect")
            })
    }));
}

#[test]
fn source_style_level_bars_keep_column_meters_without_visual_numbers() {
    use bbui_eva::telemetry::{LevelBarColumn, LevelBarsHandle, LevelBarsOptions, level_bars_with};
    use bbui_eva::{EvaTheme, EvaVisuals};
    use bbui_widgets::WidgetTree;

    let theme = EvaTheme::default();
    let columns = [
        LevelBarColumn {
            id: "one".into(),
            label: Some("One".into()),
            value: 18.0,
            max: None,
            tone: None,
            color: None,
        },
        LevelBarColumn {
            id: "two".into(),
            label: Some("Two".into()),
            value: 62.0,
            max: None,
            tone: None,
            color: None,
        },
    ];
    let mut world = World::new();
    let options = LevelBarsOptions {
        threshold: Some(55.0),
        ..Default::default()
    };
    let node = level_bars_with(&theme, &columns, &options, &EvaVisuals::default()).unwrap();
    let root = WidgetTree::new(node).spawn(&mut world, None).unwrap();
    sync_accessibility(&mut world);
    let meters: Vec<_> = world
        .iter_entities()
        .filter_map(|entry| {
            entry
                .get::<AccessibilityNode>()
                .filter(|node| node.0.role() == Role::Meter)
                .map(|node| {
                    (
                        node.0.label().unwrap_or_default().to_owned(),
                        node.0.value().unwrap_or_default().to_owned(),
                    )
                })
        })
        .collect();
    assert!(meters.contains(&("One".into(), "18%, below threshold".into())));
    assert!(meters.contains(&("Two".into(), "62%".into())));
    let mut bound = LevelBarsHandle::bind(
        &world,
        root,
        &columns,
        &options,
        &theme,
        &EvaVisuals::default(),
    )
    .unwrap();
    assert_eq!(bound.set_value(&mut world, 0, 70.0), Ok(true));
    sync_accessibility(&mut world);
    let updated = world
        .iter_entities()
        .filter_map(|entry| entry.get::<AccessibilityNode>())
        .find(|node| node.0.role() == Role::Meter && node.0.label() == Some("One"))
        .unwrap();
    assert_eq!(updated.0.value(), Some("70%"));
}

#[test]
pub(super) fn switch_uses_switch_semantics_and_row_label() {
    use bbui_widgets::{WidgetNode, WidgetTree};

    let mut world = World::new();
    for control_node in [
        WidgetNode::switch("Line numbers", true),
        WidgetNode::switch_square("Line numbers", true),
    ] {
        let row = WidgetTree::new(WidgetNode::settings_row(
            "Line numbers",
            "Show line numbers in the editor.",
            control_node,
        ))
        .spawn(&mut world, None)
        .unwrap();
        let control = world.get::<UiChildren>(row).unwrap().0[1];
        sync_accessibility(&mut world);
        let node = &world.get::<AccessibilityNode>(control).unwrap().0;
        assert_eq!(node.role(), Role::Switch);
        assert_eq!(node.label(), Some("Line numbers"));
        assert_eq!(node.toggled(), Some(Toggled::True));
    }
}

#[test]
pub(super) fn toggle_group_buttons_expose_pressed_state() {
    use bbui_widgets::{WidgetNode, WidgetTree};

    let mut world = World::new();
    let button = WidgetTree::new(WidgetNode::button("Amygdala").with_toggle_pressed(true))
        .spawn(&mut world, None)
        .unwrap();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(button).unwrap().0;
    assert_eq!(node.role(), Role::Button);
    assert_eq!(node.toggled(), Some(Toggled::True));
    WidgetTree::new(WidgetNode::button("Amygdala").with_toggle_pressed(false))
        .reconcile(&mut world, button)
        .unwrap();
    sync_accessibility(&mut world);
    assert_eq!(
        world.get::<AccessibilityNode>(button).unwrap().0.toggled(),
        Some(Toggled::False)
    );
}

#[test]
pub(super) fn compact_choice_tabs_expose_current_choice() {
    use bbui_widgets::{WidgetNode, WidgetTree};

    let mut world = World::new();
    let tabs = WidgetTree::new(
        WidgetNode::choice_tabs(ChoiceTabs::new(["Grid", "List", "Compact"], 1))
            .with_accessible_name("View mode"),
    )
    .spawn(&mut world, None)
    .unwrap();
    let window = world.spawn_empty().id();
    world.entity_mut(tabs).insert(UiLayoutResult {
        window,
        rect: bbui_layout::Rect::new(0.0, 0.0, 300.0, 34.0),
        clip: None,
        z: 0,
        content_size: [300.0, 34.0],
        dpi_scale: 1.0,
    });
    bbui_widgets::actions::sync_control_option_views(&mut world);
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(tabs).unwrap().0;
    assert_eq!(node.role(), Role::RadioGroup);
    assert_eq!(node.label(), Some("View mode"));
    assert_eq!(node.value(), Some("List"));
    let choices: Vec<_> = world
        .get::<UiChildren>(tabs)
        .unwrap()
        .0
        .iter()
        .filter_map(|entity| world.get::<AccessibilityNode>(*entity).map(|node| &node.0))
        .collect();
    assert_eq!(choices.len(), 3);
    assert_eq!(choices[0].role(), Role::RadioButton);
    assert_eq!(choices[0].label(), Some("Grid"));
    assert_eq!(choices[1].toggled(), Some(Toggled::True));
    assert_eq!(choices[2].label(), Some("Compact"));
    world.get_mut::<ChoiceTabs>(tabs).unwrap().select(2);
    bbui_widgets::actions::sync_control_option_views(&mut world);
    sync_accessibility(&mut world);
    let last_choice = world.get::<UiChildren>(tabs).unwrap().0[2];
    assert_eq!(
        world
            .get::<AccessibilityNode>(last_choice)
            .unwrap()
            .0
            .toggled(),
        Some(Toggled::True)
    );
}

#[test]
pub(super) fn searchable_combobox_exposes_selection_and_popup() {
    use bbui_widgets::{WidgetNode, WidgetTree};

    let mut world = World::new();
    let combo = WidgetTree::new(
        WidgetNode::combobox(
            Combobox::new(["Rust", "Bevy", "WebGPU"])
                .multiple()
                .with_selected([0, 1]),
        )
        .with_accessible_name("Targets"),
    )
    .spawn(&mut world, None)
    .unwrap();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(combo).unwrap().0;
    assert_eq!(node.role(), Role::ComboBox);
    assert_eq!(node.label(), Some("Targets"));
    assert_eq!(node.value(), Some("Rust, Bevy"));
    assert_eq!(node.has_popup(), Some(HasPopup::Listbox));
    assert_eq!(node.is_expanded(), Some(false));
}

#[test]
pub(super) fn property_rows_and_tabs_keep_accessible_names_and_selection() {
    use bbui_widgets::{WidgetNode, WidgetTree};

    let mut world = World::new();
    let row = WidgetTree::new(WidgetNode::property_row_with_decorator(
        "Scale",
        WidgetNode::number("", 1.0, 0.0, 4.0, 0.1),
    ))
    .spawn(&mut world, None)
    .unwrap();
    let children = world.get::<UiChildren>(row).unwrap().0.clone();
    let control = children[1];
    let decorator = children[2];
    let tabs = WidgetTree::new(
        WidgetNode::column([WidgetNode::icon_button("◇", "Object").with_tab_selected(true)])
            .with_tab_list(),
    )
    .spawn(&mut world, None)
    .unwrap();
    let tab = world.get::<UiChildren>(tabs).unwrap().0[0];
    let vector = WidgetTree::new(WidgetNode::property_row(
        "Location",
        WidgetNode::row([
            WidgetNode::number("X", 0.0, -1.0, 1.0, 0.1),
            WidgetNode::number("Y", 0.0, -1.0, 1.0, 0.1),
        ]),
    ))
    .spawn(&mut world, None)
    .unwrap();
    let axes = world.get::<UiChildren>(vector).unwrap().0[1];
    let axes = world.get::<UiChildren>(axes).unwrap().0.clone();

    sync_accessibility(&mut world);
    assert_eq!(
        world.get::<AccessibilityNode>(control).unwrap().0.label(),
        Some("Scale")
    );
    assert_eq!(
        world.get::<AccessibilityNode>(decorator).unwrap().0.label(),
        Some("Scale keyframe")
    );
    assert_eq!(
        world.get::<AccessibilityNode>(tabs).unwrap().0.role(),
        Role::TabList
    );
    let tab_node = &world.get::<AccessibilityNode>(tab).unwrap().0;
    assert_eq!(tab_node.role(), Role::Tab);
    assert_eq!(tab_node.is_selected(), Some(true));
    assert_eq!(
        world.get::<AccessibilityNode>(axes[0]).unwrap().0.label(),
        Some("Location X")
    );
    assert_eq!(
        world.get::<AccessibilityNode>(axes[1]).unwrap().0.label(),
        Some("Location Y")
    );

    world.get_mut::<UiTab>(tab).unwrap().selected = false;
    sync_accessibility(&mut world);
    assert_eq!(
        world.get::<AccessibilityNode>(tab).unwrap().0.is_selected(),
        Some(false)
    );
}

#[test]
pub(super) fn keyboard_focus_is_mirrored_to_bevys_accessible_focus() {
    let mut app = App::new();
    app.init_resource::<UiFocus>()
        .init_resource::<BbuiFocusMirror>()
        .init_resource::<InputFocus>()
        .add_systems(Update, sync_accessible_focus);
    let window = app.world_mut().spawn_empty().id();
    let control = app.world_mut().spawn((UiNode, UiFocusable)).id();
    {
        let mut focus = app.world_mut().resource_mut::<UiFocus>();
        focus.active_window = Some(window);
        focus.focused = Some(control);
        focus.state_mut(window).focused = Some(control);
    }
    app.update();
    assert_eq!(app.world().resource::<InputFocus>().get(), Some(control));

    {
        let mut focus = app.world_mut().resource_mut::<UiFocus>();
        focus.focused = None;
        focus.state_mut(window).focused = None;
    }
    app.update();
    assert_eq!(app.world().resource::<InputFocus>().get(), None);
}

#[test]
pub(super) fn checkbox_semantics_follow_value_and_inherited_visibility() {
    let mut world = World::new();
    let parent = world.spawn((UiNode, UiVisible(false))).id();
    let child = world
        .spawn((
            UiNode,
            UiFocusable,
            UiParent(parent),
            Checkbox::new("Visible", true),
        ))
        .id();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(child).unwrap().0;
    assert_eq!(node.role(), Role::CheckBox);
    assert_eq!(node.label(), Some("Visible"));
    assert_eq!(node.toggled(), Some(Toggled::True));
    assert!(node.is_hidden());
    assert!(!node.supports_action(Action::Click));
    assert!(!node.supports_action(Action::Focus));
    world.get_mut::<UiVisible>(parent).unwrap().0 = true;
    world.get_mut::<Checkbox>(child).unwrap().value = CheckboxValue::Off;
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(child).unwrap().0;
    assert_eq!(node.toggled(), Some(Toggled::False));
    assert!(!node.is_hidden());
    assert!(node.supports_action(Action::Click));
    world.entity_mut(parent).insert(UiEnabled(false));
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(child).unwrap().0;
    assert!(node.is_disabled());
    assert!(!node.supports_action(Action::Click));
    assert!(!node.supports_action(Action::Focus));
    world.entity_mut(parent).insert(UiEnabled(true));
    world.entity_mut(child).insert(UiHitBox {
        window: None,
        rect: bbui_core::UiRect::new(0.0, 0.0, 20.0, 20.0),
        clip: Some(bbui_core::UiRect::ZERO),
        z_index: 0,
    });
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(child).unwrap().0;
    assert!(node.is_hidden());
    assert!(!node.supports_action(Action::Focus));
    world.get_mut::<UiHitBox>(child).unwrap().clip = None;
    sync_accessibility(&mut world);
    assert!(!world.get::<AccessibilityNode>(child).unwrap().0.is_hidden());
}

#[test]
pub(super) fn numeric_expression_error_is_exposed_to_screen_readers() {
    let mut world = World::new();
    let mut field = NumericField::float(3.0).unwrap();
    assert!(field.evaluate_input("1/0", &Default::default()).is_err());
    let entity = world.spawn((UiNode, field)).id();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(entity).unwrap().0;
    assert_eq!(node.role(), Role::SpinButton);
    assert_eq!(node.description(), Some("division by zero"));
    assert_eq!(node.live(), Some(Live::Assertive));
    assert_eq!(node.numeric_value(), Some(3.0));

    world.get_mut::<NumericField>(entity).unwrap().cancel_edit();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(entity).unwrap().0;
    assert_eq!(node.description(), None);
    assert_eq!(node.live(), None);
}

#[test]
pub(super) fn wide_integer_spin_button_does_not_publish_rounded_range() {
    let mut world = World::new();
    let mut field = NumericField::unsigned(u64::MAX - 1);
    field
        .set_typed_bounds(
            Some(bbui_core::NumericValue::Unsigned(u64::MAX - 10)),
            Some(bbui_core::NumericValue::Unsigned(u64::MAX)),
        )
        .unwrap();
    let entity = world.spawn((UiNode, field)).id();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(entity).unwrap().0;
    assert_eq!(node.value(), Some((u64::MAX - 1).to_string().as_str()));
    assert_eq!(node.numeric_value(), None);
    assert_eq!(node.min_numeric_value(), None);
    assert_eq!(node.max_numeric_value(), None);
    assert_eq!(node.numeric_value_step(), None);
}

#[test]
pub(super) fn live_status_label_announces_changed_value_atomically() {
    let mut world = World::new();
    let status = world
        .spawn((
            UiNode,
            Label::new("Waiting"),
            UiLiveRegion::polite().atomic(),
        ))
        .id();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(status).unwrap().0;
    assert_eq!(node.live(), Some(Live::Polite));
    assert!(node.is_live_atomic());
    assert_eq!(node.value(), Some("Waiting"));

    world.get_mut::<Label>(status).unwrap().text = "Saved".to_owned();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(status).unwrap().0;
    assert_eq!(node.value(), Some("Saved"));
    assert_eq!(node.live(), Some(Live::Polite));
    assert!(node.is_live_atomic());
}

#[test]
pub(super) fn menu_popup_and_tooltip_semantics_track_runtime_state() {
    use bbui_widgets::{MenuDisplay, MenuEntry, MenuTree};

    let mut world = World::new();
    let tree = MenuTree::new(vec![MenuEntry::submenu(
        "add",
        "Add",
        vec![MenuEntry::command("cube", "Cube")],
    )]);
    let owner = world
        .spawn((
            UiNode,
            MenuControl::new("Tools", tree, MenuDisplay::Dropdown),
            Tooltip::new("Open tools"),
        ))
        .id();
    let item = world
        .spawn((
            UiNode,
            MenuItemControl {
                owner,
                id: "add".to_owned(),
                label: "Add".to_owned(),
                parent_path: Vec::new(),
                index: 0,
                enabled: true,
                separator: false,
                has_submenu: true,
                shortcut: None,
                check: Default::default(),
            },
        ))
        .id();
    let separator = world
        .spawn((
            UiNode,
            MenuItemControl {
                owner,
                id: String::new(),
                label: String::new(),
                parent_path: Vec::new(),
                index: 1,
                enabled: false,
                separator: true,
                has_submenu: false,
                shortcut: None,
                check: Default::default(),
            },
        ))
        .id();
    let tooltip = world.spawn((UiNode, Tooltip::new("More options"))).id();
    sync_accessibility(&mut world);
    let menu_node = &world.get::<AccessibilityNode>(owner).unwrap().0;
    assert_eq!(menu_node.has_popup(), Some(HasPopup::Menu));
    assert_eq!(menu_node.is_expanded(), Some(false));
    assert_eq!(menu_node.tooltip(), Some("Open tools"));
    let item_node = &world.get::<AccessibilityNode>(item).unwrap().0;
    assert_eq!(item_node.has_popup(), Some(HasPopup::Menu));
    assert_eq!(item_node.is_expanded(), Some(false));
    assert!(item_node.supports_action(Action::Click));
    world.get_mut::<MenuItemControl>(item).unwrap().check = MenuCheckState::Mixed;
    sync_accessibility(&mut world);
    assert_eq!(
        world.get::<AccessibilityNode>(item).unwrap().0.toggled(),
        Some(Toggled::Mixed)
    );
    let separator_node = &world.get::<AccessibilityNode>(separator).unwrap().0;
    assert_eq!(separator_node.role(), Role::Splitter);
    assert!(!separator_node.supports_action(Action::Click));
    world.get_mut::<MenuItemControl>(item).unwrap().enabled = false;
    sync_accessibility(&mut world);
    let item_node = &world.get::<AccessibilityNode>(item).unwrap().0;
    assert!(item_node.is_disabled());
    assert!(!item_node.supports_action(Action::Click));
    let tooltip_node = &world.get::<AccessibilityNode>(tooltip).unwrap().0;
    assert_eq!(tooltip_node.role(), Role::Tooltip);
    assert!(tooltip_node.is_hidden());

    let mut menu = world.get_mut::<MenuControl>(owner).unwrap();
    menu.open(None);
    menu.session.path = vec![0, 0];
    world.get_mut::<Tooltip>(tooltip).unwrap().visible = true;
    sync_accessibility(&mut world);
    assert_eq!(
        world
            .get::<AccessibilityNode>(owner)
            .unwrap()
            .0
            .is_expanded(),
        Some(true)
    );
    assert_eq!(
        world
            .get::<AccessibilityNode>(item)
            .unwrap()
            .0
            .is_expanded(),
        Some(true)
    );
    assert!(
        !world
            .get::<AccessibilityNode>(tooltip)
            .unwrap()
            .0
            .is_hidden()
    );
}

#[test]
pub(super) fn dropdown_panel_and_progress_expose_named_live_values() {
    let mut world = World::new();
    let dropdown = world
        .spawn((
            UiNode,
            Label::new("Mode"),
            Dropdown::new(vec!["Fast".to_owned(), "Careful".to_owned()], Some(0)),
        ))
        .id();
    let panel = world.spawn((UiNode, Panel::new("Settings", true))).id();
    let progress = world.spawn((UiNode, Progress::new(0.4))).id();
    sync_accessibility(&mut world);

    let dropdown_node = &world.get::<AccessibilityNode>(dropdown).unwrap().0;
    assert_eq!(dropdown_node.label(), Some("Mode"));
    assert_eq!(dropdown_node.value(), Some("Fast"));
    assert_eq!(dropdown_node.has_popup(), Some(HasPopup::Listbox));
    assert_eq!(dropdown_node.is_expanded(), Some(false));
    let panel_node = &world.get::<AccessibilityNode>(panel).unwrap().0;
    assert_eq!(panel_node.label(), Some("Settings"));
    assert_eq!(panel_node.is_expanded(), Some(true));
    let progress_node = &world.get::<AccessibilityNode>(progress).unwrap().0;
    assert_eq!(progress_node.label(), Some("Progress"));
    assert_eq!(progress_node.numeric_value(), Some(f64::from(0.4_f32)));

    world.get_mut::<Progress>(progress).unwrap().indeterminate = true;
    sync_accessibility(&mut world);
    let progress_node = &world.get::<AccessibilityNode>(progress).unwrap().0;
    assert_eq!(progress_node.value(), Some("In progress"));
    assert_eq!(progress_node.numeric_value(), None);

    world.get_mut::<Dropdown>(dropdown).unwrap().open();
    world.get_mut::<Panel>(panel).unwrap().state.target_expanded = false;
    sync_accessibility(&mut world);
    assert_eq!(
        world
            .get::<AccessibilityNode>(dropdown)
            .unwrap()
            .0
            .is_expanded(),
        Some(true)
    );
    assert_eq!(
        world
            .get::<AccessibilityNode>(panel)
            .unwrap()
            .0
            .is_expanded(),
        Some(false)
    );
}

#[test]
pub(super) fn removing_a_control_removes_its_stale_accessibility_node() {
    let mut world = World::new();
    let entity = world.spawn((UiNode, Button::new("Transient"))).id();
    sync_accessibility(&mut world);
    assert!(world.get::<AccessibilityNode>(entity).is_some());
    world.entity_mut(entity).remove::<Button>();
    sync_accessibility(&mut world);
    assert!(world.get::<AccessibilityNode>(entity).is_none());
}

#[test]
pub(super) fn screen_reader_click_queues_the_same_widget_action_as_pointer_input() {
    let mut app = App::new();
    app.add_message::<ActionRequest>()
        .init_resource::<UiFocus>()
        .init_resource::<WidgetActionQueue>()
        .add_systems(Update, route_accessibility_actions);
    let target = app.world_mut().spawn((UiNode, Button::new("Apply"))).id();
    app.world_mut()
        .write_message(ActionRequest(AccessKitActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(target.to_bits()),
            data: None,
        }));
    app.update();
    assert_eq!(app.world().resource::<WidgetActionQueue>().len(), 1);
}

#[test]
pub(super) fn screen_reader_menu_item_click_emits_the_selected_command() {
    use bbui_widgets::{MenuDisplay, MenuEntry, MenuTree};

    let mut app = App::new();
    app.add_message::<ActionRequest>()
        .init_resource::<UiFocus>()
        .init_resource::<WidgetActionQueue>()
        .init_resource::<bbui_widgets::WidgetEventQueue>()
        .add_systems(
            Update,
            (
                route_accessibility_actions,
                bbui_widgets::actions::apply_widget_actions,
            )
                .chain(),
        );
    let mut menu = MenuControl::new(
        "Add",
        MenuTree::new(vec![MenuEntry::command("cube", "Cube")]),
        MenuDisplay::Dropdown,
    );
    menu.open(None);
    let owner = app.world_mut().spawn((UiNode, menu)).id();
    let item = app
        .world_mut()
        .spawn((
            UiNode,
            UiParent(owner),
            MenuItemControl {
                owner,
                id: "cube".to_owned(),
                label: "Cube".to_owned(),
                parent_path: Vec::new(),
                index: 0,
                enabled: true,
                separator: false,
                has_submenu: false,
                shortcut: None,
                check: Default::default(),
            },
        ))
        .id();
    app.world_mut()
        .get_mut::<MenuControl>(owner)
        .unwrap()
        .session
        .path = vec![0];
    sync_accessibility(app.world_mut());
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(item)
            .unwrap()
            .0
            .is_selected(),
        Some(true)
    );
    app.world_mut()
        .write_message(ActionRequest(AccessKitActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(item.to_bits()),
            data: None,
        }));
    app.update();
    assert!(!app.world().get::<MenuControl>(owner).unwrap().session.open);
    assert!(
        app.world()
            .resource::<bbui_widgets::WidgetEventQueue>()
            .0
            .iter()
            .any(
                |event| matches!(event, bbui_widgets::WidgetEvent::MenuCommand { target, command_id }
                if *target == owner && command_id == "cube")
            )
    );
}

#[test]
pub(super) fn radio_group_screen_reader_step_queues_a_selection_change() {
    let mut app = App::new();
    app.add_plugins(bbui_widgets::WidgetPlugin)
        .add_message::<ActionRequest>()
        .init_resource::<UiFocus>()
        .add_systems(
            Update,
            route_accessibility_actions.before(bbui_widgets::actions::apply_widget_actions),
        );
    let target = app
        .world_mut()
        .spawn((
            UiNode,
            Label::new("Mode"),
            RadioGroup::new(["Fast", "Careful"], Some(0)),
        ))
        .id();
    app.world_mut()
        .write_message(ActionRequest(AccessKitActionRequest {
            action: Action::Increment,
            target_tree: TreeId::ROOT,
            target_node: NodeId(target.to_bits()),
            data: None,
        }));
    app.update();
    assert_eq!(
        app.world().get::<RadioGroup>(target).unwrap().selected,
        Some(1)
    );
}

#[test]
pub(super) fn radio_and_dropdown_options_expose_and_route_individual_actions() {
    let mut app = App::new();
    app.add_message::<ActionRequest>()
        .init_resource::<UiFocus>()
        .init_resource::<WidgetActionQueue>()
        .add_systems(Update, route_accessibility_actions);
    let radio = app
        .world_mut()
        .spawn((UiNode, RadioGroup::new(["Fast", "Careful"], Some(0))))
        .id();
    let radio_option = app
        .world_mut()
        .spawn((
            UiNode,
            UiParent(radio),
            RadioOptionControl {
                owner: radio,
                index: 1,
                label: "Careful".to_owned(),
                enabled: true,
                selected: false,
            },
        ))
        .id();
    let dropdown = app
        .world_mut()
        .spawn((UiNode, Dropdown::new(["One", "Two"], Some(0))))
        .id();
    let window = app.world_mut().spawn_empty().id();
    for owner in [radio, dropdown] {
        app.world_mut().entity_mut(owner).insert(UiLayoutResult {
            window,
            rect: bbui_layout::Rect::new(0.0, 0.0, 120.0, 40.0),
            clip: None,
            z: 0,
            content_size: [120.0, 40.0],
            dpi_scale: 1.0,
        });
    }
    let dropdown_option = app
        .world_mut()
        .spawn((
            UiNode,
            UiParent(dropdown),
            DropdownOptionControl {
                owner: dropdown,
                index: 1,
                label: "Two".to_owned(),
                selected: false,
                highlighted: true,
                enabled: true,
            },
        ))
        .id();
    sync_accessibility(app.world_mut());
    let radio_node = &app
        .world()
        .get::<AccessibilityNode>(radio_option)
        .unwrap()
        .0;
    assert_eq!(radio_node.role(), Role::RadioButton);
    assert_eq!(radio_node.label(), Some("Careful"));
    assert_eq!(radio_node.toggled(), Some(Toggled::False));
    assert_eq!(radio_node.position_in_set(), Some(2));
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(radio)
            .unwrap()
            .0
            .size_of_set(),
        Some(2)
    );
    let dropdown_node = &app
        .world()
        .get::<AccessibilityNode>(dropdown_option)
        .unwrap()
        .0;
    assert_eq!(dropdown_node.role(), Role::ListBoxOption);
    assert_eq!(dropdown_node.label(), Some("Two"));
    assert_eq!(dropdown_node.is_selected(), Some(false));
    assert_eq!(dropdown_node.position_in_set(), Some(2));
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(dropdown)
            .unwrap()
            .0
            .size_of_set(),
        Some(2)
    );
    for entity in [radio_option, dropdown_option] {
        app.world_mut()
            .write_message(ActionRequest(AccessKitActionRequest {
                action: Action::Click,
                target_tree: TreeId::ROOT,
                target_node: NodeId(entity.to_bits()),
                data: None,
            }));
    }
    app.update();
    assert_eq!(app.world().resource::<WidgetActionQueue>().len(), 2);

    app.world_mut()
        .write_message(ActionRequest(AccessKitActionRequest {
            action: Action::Focus,
            target_tree: TreeId::ROOT,
            target_node: NodeId(dropdown_option.to_bits()),
            data: None,
        }));
    app.update();
    assert_eq!(app.world().resource::<UiFocus>().focused, Some(dropdown));
    app.world_mut()
        .write_message(ActionRequest(AccessKitActionRequest {
            action: Action::Blur,
            target_tree: TreeId::ROOT,
            target_node: NodeId(dropdown_option.to_bits()),
            data: None,
        }));
    app.update();
    assert_eq!(app.world().resource::<UiFocus>().focused, None);

    app.world_mut()
        .get_mut::<RadioOptionControl>(radio_option)
        .unwrap()
        .enabled = false;
    sync_accessibility(app.world_mut());
    assert!(
        app.world()
            .get::<AccessibilityNode>(radio_option)
            .unwrap()
            .0
            .is_disabled()
    );
    app.world_mut()
        .write_message(ActionRequest(AccessKitActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(radio_option.to_bits()),
            data: None,
        }));
    app.update();
    assert_eq!(app.world().resource::<WidgetActionQueue>().len(), 2);
}

#[test]
fn connector_link_exposes_pressed_button_and_routes_focus_and_click_to_wall() {
    use bbui_eva::EvaTheme;
    use bbui_eva::connectors::{ConnectorChanged, ConnectorLinkControl, EvaConnectors};

    let mut app = App::new();
    bbui_eva::accessibility::register(&mut app);
    app.add_message::<ActionRequest>()
        .add_message::<crate::AccessibleProxyAction>()
        .init_resource::<UiFocus>()
        .init_resource::<WidgetActionQueue>()
        .init_resource::<bbui_eva::connectors::ConnectorProxyActions>()
        .init_resource::<bbui_eva::flow::FlowProxyActions>()
        .add_message::<ConnectorChanged>()
        .init_resource::<bbui_eva::system_map::SystemMapProxyActions>()
        .init_resource::<bbui_widgets::actions::WidgetEventQueue>()
        .add_systems(
            Update,
            (
                route_accessibility_actions,
                bbui_eva::accessibility::process_proxy_actions,
                bbui_eva::connectors::process_connector_proxy_actions,
                bbui_widgets::actions::apply_widget_actions,
            )
                .chain(),
        );
    let window = app.world_mut().spawn_empty().id();
    let owner = app
        .world_mut()
        .spawn((
            UiNode,
            EvaConnectors::new(EvaTheme::default()),
            UiLayoutResult {
                window,
                rect: bbui_layout::Rect::new(0.0, 0.0, 1060.0, 520.0),
                clip: None,
                z: 1,
                content_size: [1060.0, 520.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    let initially_seated = app
        .world()
        .get::<EvaConnectors>(owner)
        .is_some_and(|wall| wall.seating.is_seated(13));
    let link = app
        .world_mut()
        .spawn((
            UiNode,
            UiParent(owner),
            ConnectorLinkControl {
                owner,
                index: 13,
                code: "B0".into(),
                seated: initially_seated,
                enabled: true,
            },
            UiLayoutResult {
                window,
                rect: bbui_layout::Rect::new(130.0, 15.0, 78.0, 26.0),
                clip: None,
                z: 2,
                content_size: [78.0, 26.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    app.world_mut()
        .entity_mut(link)
        .insert(bbui_core::UiAccessibleProxy {
            owner,
            enabled: true,
        });
    sync_accessibility(app.world_mut());
    let node = &app.world().get::<AccessibilityNode>(link).unwrap().0;
    assert_eq!(node.role(), Role::Button);
    assert_eq!(
        node.label(),
        Some(if initially_seated {
            "B0 seated"
        } else {
            "B0 severed"
        })
    );
    assert_eq!(
        node.toggled(),
        Some(if initially_seated {
            Toggled::True
        } else {
            Toggled::False
        })
    );
    assert_eq!(node.position_in_set(), Some(14));
    assert_eq!(node.size_of_set(), Some(95));
    for action in [Action::Focus, Action::Click] {
        app.world_mut()
            .write_message(ActionRequest(AccessKitActionRequest {
                action,
                target_tree: TreeId::ROOT,
                target_node: NodeId(link.to_bits()),
                data: None,
            }));
        app.update();
    }
    assert_eq!(app.world().resource::<UiFocus>().focused, Some(owner));
    assert_eq!(
        app.world()
            .get::<EvaConnectors>(owner)
            .map(|wall| wall.focused_index),
        Some(13)
    );
    assert_eq!(
        app.world()
            .get::<EvaConnectors>(owner)
            .map(|wall| wall.seating.is_seated(13)),
        Some(!initially_seated)
    );
    assert_eq!(
        app.world()
            .resource::<bevy::ecs::message::Messages<ConnectorChanged>>()
            .len(),
        1
    );
    if let Some(mut control) = app.world_mut().get_mut::<ConnectorLinkControl>(link) {
        control.seated = !initially_seated;
        control.enabled = false;
    }
    sync_accessibility(app.world_mut());
    let disabled = &app.world().get::<AccessibilityNode>(link).unwrap().0;
    assert_eq!(
        disabled.label(),
        Some(if initially_seated {
            "B0 severed"
        } else {
            "B0 seated"
        })
    );
    assert_eq!(
        disabled.toggled(),
        Some(if initially_seated {
            Toggled::False
        } else {
            Toggled::True
        })
    );
    assert!(disabled.is_disabled());
    app.world_mut()
        .write_message(ActionRequest(AccessKitActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(link.to_bits()),
            data: None,
        }));
    app.update();
    assert_eq!(
        app.world()
            .get::<EvaConnectors>(owner)
            .map(|wall| wall.seating.is_seated(13)),
        Some(!initially_seated)
    );
}

#[test]
fn system_map_node_exposes_status_and_routes_screen_reader_selection() {
    use bbui_eva::EvaTheme;
    use bbui_eva::system_map::{
        EvaSystemMap, MapAlert, MapLayout, MapStatus, SystemMapEvent, SystemMapNodeControl,
        system_map_triad,
    };

    let (topology, state) = system_map_triad(MapAlert::Contact, &[]).unwrap();
    let mut app = App::new();
    bbui_eva::accessibility::register(&mut app);
    app.add_message::<ActionRequest>()
        .add_message::<crate::AccessibleProxyAction>()
        .init_resource::<UiFocus>()
        .init_resource::<WidgetActionQueue>()
        .init_resource::<bbui_eva::connectors::ConnectorProxyActions>()
        .init_resource::<bbui_eva::flow::FlowProxyActions>()
        .init_resource::<bbui_eva::system_map::SystemMapProxyActions>()
        .add_message::<SystemMapEvent>()
        .init_resource::<bbui_widgets::actions::WidgetEventQueue>()
        .add_systems(
            Update,
            (
                route_accessibility_actions,
                bbui_eva::accessibility::process_proxy_actions,
                bbui_eva::system_map::process_system_map_proxy_actions,
                bbui_widgets::actions::apply_widget_actions,
            )
                .chain(),
        );
    let window = app.world_mut().spawn_empty().id();
    let mut map = EvaSystemMap::new(
        EvaTheme::default(),
        topology.clone(),
        MapLayout::Triad,
        false,
    );
    map.state = state;
    let owner = app
        .world_mut()
        .spawn((
            UiNode,
            map,
            UiLayoutResult {
                window,
                rect: bbui_layout::Rect::new(0.0, 0.0, 720.0, 400.0),
                clip: None,
                z: 1,
                content_size: [720.0, 400.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    let child = app
        .world_mut()
        .spawn((
            UiNode,
            UiParent(owner),
            SystemMapNodeControl {
                owner,
                index: 0,
                count: topology.nodes().len(),
                label: "UNIT 01".into(),
                status: MapStatus::Warn,
                selected: false,
                enabled: true,
            },
            UiLayoutResult {
                window,
                rect: bbui_layout::Rect::new(130.0, 15.0, 90.0, 50.0),
                clip: None,
                z: 2,
                content_size: [90.0, 50.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    app.world_mut()
        .entity_mut(child)
        .insert(bbui_core::UiAccessibleProxy {
            owner,
            enabled: true,
        });
    sync_accessibility(app.world_mut());
    let node = &app.world().get::<AccessibilityNode>(child).unwrap().0;
    assert_eq!(node.role(), Role::Button);
    assert_eq!(node.label(), Some("UNIT 01: warning"));
    assert_eq!(node.toggled(), Some(Toggled::False));
    assert_eq!(node.position_in_set(), Some(1));
    assert_eq!(node.size_of_set(), Some(topology.nodes().len()));
    for _ in 0..2 {
        app.world_mut()
            .write_message(ActionRequest(AccessKitActionRequest {
                action: Action::Click,
                target_tree: TreeId::ROOT,
                target_node: NodeId(child.to_bits()),
                data: None,
            }));
        app.update();
    }
    assert!(
        app.world()
            .get::<EvaSystemMap>(owner)
            .unwrap()
            .state
            .selected
            .is_none()
    );
    assert_eq!(
        app.world()
            .resource::<bevy::ecs::message::Messages<SystemMapEvent>>()
            .len(),
        2
    );
    app.world_mut()
        .get_mut::<SystemMapNodeControl>(child)
        .unwrap()
        .enabled = false;
    sync_accessibility(app.world_mut());
    assert!(
        app.world()
            .get::<AccessibilityNode>(child)
            .unwrap()
            .0
            .is_disabled()
    );
    app.world_mut()
        .write_message(ActionRequest(AccessKitActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(child.to_bits()),
            data: None,
        }));
    app.update();
    assert_eq!(
        app.world()
            .get::<EvaSystemMap>(owner)
            .unwrap()
            .state
            .selected,
        None
    );
}

#[test]
fn mounted_system_map_updates_one_accessible_status_without_replacing_nodes() {
    use crate::BbuiPlugin;
    use bbui_eva::EvaTheme;
    use bbui_eva::system_map::{
        EvaSystemMap, MapAlert, MapLayout, MapStatus, SystemMapNodeControl, system_map_triad,
    };
    use bbui_widgets::WidgetTree;
    use bevy::{
        asset::AssetPlugin,
        clipboard::ClipboardPlugin,
        input::InputPlugin,
        prelude::{ImagePlugin, MinimalPlugins, Window},
        window::WindowPlugin,
    };

    let (topology, state) = system_map_triad(MapAlert::Contact, &[]).unwrap();
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(AssetPlugin::default())
        .add_plugins(WindowPlugin {
            primary_window: None,
            ..Default::default()
        })
        .add_plugins((ImagePlugin::default(), InputPlugin, ClipboardPlugin))
        .add_plugins((BbuiPlugin, bbui_eva::EvaPlugin));
    let window = app.world_mut().spawn(Window::default()).id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            bbui_layout::UiLayoutRoot::new(
                window,
                bbui_layout::Rect::new(0.0, 0.0, 720.0, 400.0),
                1.0,
            ),
            bbui_layout::UiLayoutNode::column(0.0),
        ))
        .id();
    let mut map = EvaSystemMap::new(
        EvaTheme::default(),
        topology.clone(),
        MapLayout::Triad,
        false,
    );
    map.state = state;
    let owner = WidgetTree::new(map.view().with_height(bbui_layout::UiLength::Px(400.0)))
        .spawn(app.world_mut(), Some(root))
        .unwrap();
    for _ in 0..3 {
        app.update();
    }
    let child = app
        .world()
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<SystemMapNodeControl>()
                .is_some_and(|node| node.owner == owner && node.index == 0)
                .then_some(entry.id())
        })
        .unwrap();
    let other = app
        .world()
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<SystemMapNodeControl>()
                .is_some_and(|node| node.owner == owner && node.index == 1)
                .then_some(entry.id())
        })
        .unwrap();
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(child)
            .unwrap()
            .0
            .label(),
        Some("THALAMUS: ok")
    );
    assert!(app.world().get::<AccessibilityNode>(other).is_some());
    app.world_mut()
        .get_mut::<EvaSystemMap>(owner)
        .unwrap()
        .state
        .set_status(0, MapStatus::Fail);
    app.update();
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(child)
            .unwrap()
            .0
            .label(),
        Some("THALAMUS: failed")
    );
    assert_eq!(
        app.world()
            .get::<SystemMapNodeControl>(other)
            .unwrap()
            .index,
        1
    );
}

#[test]
fn mounted_logic_flow_cells_route_screen_reader_clicks_without_packet_churn() {
    use crate::BbuiPlugin;
    use bbui_eva::EvaTheme;
    use bbui_eva::flow::{
        EvaLogicFlow, FlowCell, FlowCellControl, FlowEvent, FlowGraph, FlowNode, FlowStack,
    };
    use bbui_widgets::WidgetTree;
    use bevy::{
        asset::AssetPlugin,
        clipboard::ClipboardPlugin,
        input::InputPlugin,
        prelude::{ImagePlugin, MinimalPlugins, Window},
        window::WindowPlugin,
    };
    use std::sync::Arc;

    let graph = Arc::new(
        FlowGraph::new(
            vec![FlowNode::Stack(FlowStack::new(
                "stack",
                "STACK",
                [0.0, 0.0],
                vec![FlowCell::new("a", "ALPHA"), FlowCell::new("b", "BETA")],
            ))],
            vec![],
        )
        .unwrap(),
    );
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(AssetPlugin::default())
        .add_plugins(WindowPlugin {
            primary_window: None,
            ..Default::default()
        })
        .add_plugins((ImagePlugin::default(), InputPlugin, ClipboardPlugin))
        .add_plugins((BbuiPlugin, bbui_eva::EvaPlugin));
    let window = app.world_mut().spawn(Window::default()).id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            bbui_layout::UiLayoutRoot::new(
                window,
                bbui_layout::Rect::new(0.0, 0.0, 720.0, 400.0),
                1.0,
            ),
            bbui_layout::UiLayoutNode::column(0.0),
        ))
        .id();
    let owner = WidgetTree::new(
        EvaLogicFlow::new(EvaTheme::default(), graph)
            .view()
            .with_height(bbui_layout::UiLength::Px(400.0)),
    )
    .spawn(app.world_mut(), Some(root))
    .unwrap();
    for _ in 0..3 {
        app.update();
    }
    let cell = app
        .world()
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<FlowCellControl>()
                .is_some_and(|control| control.owner == owner && control.id == "a")
                .then_some(entry.id())
        })
        .unwrap();
    let semantic = &app.world().get::<AccessibilityNode>(cell).unwrap().0;
    assert_eq!(semantic.role(), Role::Switch);
    assert_eq!(semantic.label(), Some("ALPHA: ok"));
    assert_eq!(semantic.toggled(), Some(Toggled::False));
    assert_eq!(semantic.position_in_set(), Some(1));
    assert_eq!(semantic.size_of_set(), Some(2));
    assert!(app.world().get::<UiLayoutResult>(cell).unwrap().rect.width > 0.0);

    app.world_mut()
        .write_message(ActionRequest(AccessKitActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(cell.to_bits()),
            data: None,
        }));
    app.update();
    assert!(
        app.world()
            .get::<EvaLogicFlow>(owner)
            .unwrap()
            .is_breached("a")
    );
    assert_eq!(app.world().get::<FlowCellControl>(cell).unwrap().id, "a");
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(cell)
            .unwrap()
            .0
            .label(),
        Some("ALPHA: breach")
    );
    assert_eq!(
        app.world()
            .get::<AccessibilityNode>(cell)
            .unwrap()
            .0
            .is_selected(),
        Some(true)
    );
    let messages = app
        .world()
        .resource::<bevy::ecs::message::Messages<FlowEvent>>();
    let mut cursor = messages.get_cursor();
    assert!(cursor.read(messages).any(|event| matches!(event, FlowEvent::Breached { target, id, breached: true } if *target == owner && id == "a")));
    app.world_mut()
        .get_mut::<EvaLogicFlow>(owner)
        .unwrap()
        .pulses
        .insert("packet".into(), 0.4);
    app.update();
    assert_eq!(app.world().get::<FlowCellControl>(cell).unwrap().id, "a");
    app.world_mut()
        .get_mut::<EvaLogicFlow>(owner)
        .unwrap()
        .interactive = false;
    app.update();
    assert!(
        app.world()
            .get::<AccessibilityNode>(cell)
            .unwrap()
            .0
            .is_disabled()
    );
    app.world_mut()
        .write_message(ActionRequest(AccessKitActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(cell.to_bits()),
            data: None,
        }));
    app.update();
    assert!(
        app.world()
            .get::<EvaLogicFlow>(owner)
            .unwrap()
            .is_breached("a")
    );
}

#[test]
pub(super) fn reorderable_panel_exposes_screen_reader_move_actions() {
    let mut app = App::new();
    app.add_message::<ActionRequest>()
        .init_resource::<UiFocus>()
        .init_resource::<WidgetActionQueue>()
        .add_systems(Update, route_accessibility_actions);
    let group = app
        .world_mut()
        .spawn((
            UiNode,
            PanelGroup::with_panels(["one", "two"]).with_reordering("settings"),
        ))
        .id();
    let mut panel = Panel::new("One", true);
    panel.persistence_key = Some("one".into());
    let panel = app.world_mut().spawn((UiNode, panel)).id();
    bbui_core::set_parent(app.world_mut(), panel, group).unwrap();
    sync_accessibility(app.world_mut());
    let node = &app.world().get::<AccessibilityNode>(panel).unwrap().0;
    assert!(node.supports_action(Action::Increment));
    assert!(node.supports_action(Action::Decrement));
    app.world_mut()
        .write_message(ActionRequest(AccessKitActionRequest {
            action: Action::Increment,
            target_tree: TreeId::ROOT,
            target_node: NodeId(panel.to_bits()),
            data: None,
        }));
    app.update();
    assert_eq!(app.world().resource::<WidgetActionQueue>().len(), 1);
}

#[test]
pub(super) fn icon_button_exposes_an_accessible_name_and_disabled_state() {
    let mut world = World::new();
    let mut icon = IconButton::new("plus", "Add object");
    icon.enabled = false;
    let entity = world.spawn((UiNode, icon)).id();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(entity).unwrap().0;
    assert_eq!(node.role(), Role::Button);
    assert_eq!(node.label(), Some("Add object"));
    assert!(node.is_disabled());
    assert!(!node.supports_action(Action::Click));

    world.entity_mut(entity).insert(IconButtonAssetState {
        status: IconButtonAssetStatus::Loading,
    });
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(entity).unwrap().0;
    assert_eq!(node.description(), Some("Icon loading"));

    world.entity_mut(entity).insert(IconButtonAssetState {
        status: IconButtonAssetStatus::Failed("missing.svg".into()),
    });
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(entity).unwrap().0;
    assert_eq!(node.description(), Some("Icon failed to load: missing.svg"));
    assert_eq!(node.live(), Some(Live::Assertive));
}

#[test]
pub(super) fn slider_exposes_bounded_value_and_read_only_state() {
    let mut world = World::new();
    let mut slider = Slider::new(4.0, 0.0, 10.0, 0.5).unwrap().with_unit("dB");
    slider.read_only = true;
    let entity = world.spawn((UiNode, Label::new("Gain"), slider)).id();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(entity).unwrap().0;
    assert_eq!(node.role(), Role::Slider);
    assert_eq!(node.label(), Some("Gain"));
    assert_eq!(node.numeric_value(), Some(4.0));
    assert_eq!(node.value(), Some("4 dB"));
    assert_eq!(node.min_numeric_value(), Some(0.0));
    assert_eq!(node.max_numeric_value(), Some(10.0));
    assert_eq!(node.numeric_value_step(), Some(0.5));
    assert!(node.is_read_only());
    assert!(!node.supports_action(Action::Increment));
    assert!(!node.supports_action(Action::Decrement));
    assert!(!node.supports_action(Action::SetValue));
}

#[test]
fn range_slider_exposes_active_handle_and_clamped_bounds() {
    let mut world = World::new();
    let entity = world
        .spawn((
            UiNode,
            Label::new("Signal band"),
            RangeSlider::new([25.0, 75.0], 0.0, 100.0, 5.0).unwrap(),
        ))
        .id();
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(entity).unwrap().0;
    assert_eq!(node.role(), Role::Slider);
    assert_eq!(node.label(), Some("Signal band lower handle"));
    assert_eq!(node.numeric_value(), Some(25.0));
    assert_eq!(node.max_numeric_value(), Some(75.0));
    assert!(node.supports_action(Action::Increment));
    world.get_mut::<RangeSlider>(entity).unwrap().active_thumb = bbui_widgets::RangeThumb::Upper;
    sync_accessibility(&mut world);
    let node = &world.get::<AccessibilityNode>(entity).unwrap().0;
    assert_eq!(node.label(), Some("Signal band upper handle"));
    assert_eq!(node.numeric_value(), Some(75.0));
    assert_eq!(node.min_numeric_value(), Some(25.0));
}

#[test]
pub(super) fn disabled_and_read_only_controls_do_not_advertise_edit_actions() {
    let mut world = World::new();
    let mut checkbox = Checkbox::new("Locked", false);
    checkbox.read_only = true;
    let checkbox = world.spawn((UiNode, checkbox)).id();
    let mut number = NumericField::float(2.0).unwrap();
    number.enabled = false;
    let number = world.spawn((UiNode, number)).id();
    let mut field = TextField::new("draft");
    field.read_only = true;
    let field = world.spawn((UiNode, field)).id();
    let component_only_read_only = world
        .spawn((UiNode, TextField::new("external"), UiReadOnly))
        .id();
    let mut area = TextArea::new("notes");
    area.field.enabled = false;
    let area = world.spawn((UiNode, area)).id();
    let mut dropdown = Dropdown::new(["One", "Two"], Some(0));
    dropdown.enabled = false;
    let dropdown = world.spawn((UiNode, dropdown)).id();
    let mut radio = RadioGroup::new(["One", "Two"], Some(0));
    radio.enabled = false;
    let radio = world.spawn((UiNode, radio)).id();
    let mut button = Button::new("Run");
    button.enabled = false;
    let button = world.spawn((UiNode, button)).id();
    sync_accessibility(&mut world);

    for (entity, forbidden) in [
        (checkbox, Action::Click),
        (number, Action::SetValue),
        (number, Action::Increment),
        (field, Action::ReplaceSelectedText),
        (component_only_read_only, Action::ReplaceSelectedText),
        (area, Action::ReplaceSelectedText),
        (dropdown, Action::Click),
        (radio, Action::Increment),
        (button, Action::Click),
    ] {
        let node = &world.get::<AccessibilityNode>(entity).unwrap().0;
        assert!(node.is_disabled() || node.is_read_only());
        assert!(
            !node.supports_action(forbidden),
            "{entity:?} advertises {forbidden:?}"
        );
    }
}
