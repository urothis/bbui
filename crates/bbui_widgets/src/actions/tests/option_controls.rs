use super::*;

#[test]
pub(super) fn eva_toggle_group_keyboard_activation_keeps_selection_host_owned() {
    use crate::eva::{EvaTheme, EvaVisuals, controls};

    let mut world = World::new();
    world.init_resource::<Theme>();
    let theme = EvaTheme::default();
    let options = || {
        [
            ("01".into(), "AMYGDALA".into(), true),
            ("02".into(), "HIPPOCAMPUS".into(), false),
        ]
    };
    let root = WidgetTree::new(controls::toggle_group(
        &theme,
        options(),
        &EvaVisuals::default(),
    ))
    .spawn(&mut world, None)
    .unwrap();
    let children = world.get::<UiChildren>(root).unwrap().0.clone();
    let second = children[1];
    let mut events = Vec::new();
    handle_key(
        &mut world,
        second,
        UiKeyCode::Space,
        UiModifiers::default(),
        &mut events,
    );
    assert!(
        events.iter().any(|event| {
            matches!(event, WidgetEvent::Activated { target } if *target == second)
        })
    );
    assert_eq!(
        world.get::<crate::ToggleButtonPressed>(second),
        Some(&crate::ToggleButtonPressed(false)),
        "BBUI must wait for the host's next selection snapshot",
    );
    WidgetTree::new(controls::toggle_group(
        &theme,
        [
            ("01".into(), "AMYGDALA".into(), false),
            ("02".into(), "HIPPOCAMPUS".into(), true),
        ],
        &EvaVisuals::default(),
    ))
    .reconcile(&mut world, root)
    .unwrap();
    assert_eq!(world.get::<UiChildren>(root).unwrap().0, children);
    assert_eq!(
        world.get::<crate::ToggleButtonPressed>(second),
        Some(&crate::ToggleButtonPressed(true)),
    );
}

#[test]
pub(super) fn eva_countdown_console_controls_emit_keyed_host_requests() {
    use crate::eva::{
        EvaTheme, EvaVisuals,
        telemetry::{
            self, CountdownConsoleOptions, CountdownPower, CountdownReading, CountdownTempo,
        },
    };

    let mut world = World::new();
    world.init_resource::<Theme>();
    let theme = EvaTheme::default();
    let reading = CountdownReading {
        remaining_centiseconds: 9_500,
        power: CountdownPower::Internal,
    };
    let options = CountdownConsoleOptions::new(reading, CountdownTempo::Normal);
    let root = WidgetTree::new(telemetry::countdown_console(
        &theme,
        &options,
        &EvaVisuals::default(),
    ))
    .spawn(&mut world, None)
    .unwrap();
    let keyed = |world: &World, key: &str| {
        world
            .iter_entities()
            .find_map(|entity| {
                entity
                    .get::<UiKey>()
                    .is_some_and(|value| value.0 == key)
                    .then_some(entity.id())
            })
            .unwrap()
    };
    let tempo = keyed(&world, "countdown-tempo");
    let external = keyed(&world, "countdown-power-external");
    assert_eq!(world.get::<ChoiceTabs>(tempo).unwrap().selected, 2);
    let mut events = Vec::new();
    handle_key(
        &mut world,
        tempo,
        UiKeyCode::ArrowLeft,
        UiModifiers::default(),
        &mut events,
    );
    handle_key(
        &mut world,
        external,
        UiKeyCode::Enter,
        UiModifiers::default(),
        &mut events,
    );
    assert!(events.iter().any(|event| matches!(event, WidgetEvent::ValueChanged { target, after: WidgetValue::Option(Some(1)), .. } if *target == tempo)));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, WidgetEvent::Activated { target } if *target == external))
    );
    assert_eq!(world.get::<ChoiceTabs>(tempo).unwrap().selected, 1);

    let changed = CountdownConsoleOptions::new(
        CountdownReading {
            power: CountdownPower::External,
            ..reading
        },
        CountdownTempo::Slow,
    );
    WidgetTree::new(telemetry::countdown_console(
        &theme,
        &changed,
        &EvaVisuals::default(),
    ))
    .reconcile(&mut world, root)
    .unwrap();
    assert_eq!(keyed(&world, "countdown-tempo"), tempo);
    assert_eq!(keyed(&world, "countdown-power-external"), external);
    assert_eq!(world.get::<ChoiceTabs>(tempo).unwrap().selected, 1);
    assert!(!world.get::<ChoiceTabs>(tempo).unwrap().animate_selection);
    assert_eq!(
        world.get::<crate::ToggleButtonPressed>(external),
        Some(&crate::ToggleButtonPressed(true))
    );
}

#[test]
pub(super) fn eva_tabs_reuse_choice_navigation_with_tab_semantics() {
    let mut world = World::new();
    world.init_resource::<Theme>();
    let window = world.spawn_empty().id();
    let theme = crate::eva::EvaTheme::default();
    let owner = WidgetTree::new(crate::eva::controls::tabs(
        &theme,
        ["SYSTEM", "MISSION", "LOG"],
        0,
        &crate::eva::EvaVisuals::default(),
    ))
    .spawn(&mut world, None)
    .unwrap();
    let rect = Rect::new(0.0, 0.0, 300.0, 32.0);
    world.entity_mut(owner).insert(UiLayoutResult {
        window,
        rect,
        clip: None,
        z: 1,
        content_size: [rect.width, rect.height],
        dpi_scale: 1.0,
    });
    assert!(world.get::<bbui_core::UiTabList>(owner).is_some());
    world.entity_mut(owner).remove::<UiRole>();
    sync_control_option_views(&mut world);
    let options = world.resource::<WidgetControlOptionItems>().choice_tabs[&owner].clone();
    assert_eq!(options.len(), 3);
    assert!(world.get::<UiTab>(options[0]).unwrap().selected);
    assert!(!world.get::<UiTab>(options[1]).unwrap().selected);
    let mut events = Vec::new();
    handle_key(
        &mut world,
        owner,
        UiKeyCode::ArrowRight,
        UiModifiers::default(),
        &mut events,
    );
    assert_eq!(world.get::<ChoiceTabs>(owner).unwrap().selected, 1);
    assert!(events.iter().any(|event| matches!(
        event,
        WidgetEvent::ValueChanged { target, .. } if *target == owner
    )));
    sync_control_option_views(&mut world);
    assert!(!world.get::<UiTab>(options[0]).unwrap().selected);
    assert!(world.get::<UiTab>(options[1]).unwrap().selected);
    assert_eq!(
        world.get::<RadioOptionControl>(options[1]).unwrap().label,
        "MISSION"
    );
}

#[test]
pub(super) fn dropdown_popup_clamps_to_viewport_keeps_trigger_hitbox_and_routes_options() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let viewport = Rect::new(0.0, 0.0, 320.0, 220.0);
    app.world_mut()
        .spawn(UiLayoutRoot::new(window, viewport, 1.0));
    let options: Vec<_> = (0..12).map(|index| format!("Option {index}")).collect();
    let owner = WidgetTree::new(WidgetNode::dropdown("Quality", options, Some(0)))
        .spawn(app.world_mut(), None)
        .unwrap();
    let trigger = Rect::new(42.0, 155.0, 132.0, 24.0);
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect: trigger,
        clip: None,
        z: 7,
        content_size: [trigger.width, trigger.height],
        dpi_scale: 1.0,
    });
    app.world_mut().get_mut::<Dropdown>(owner).unwrap().open();
    app.update();

    let popup_state = *app.world().get::<DropdownPopupState>(owner).unwrap();
    assert!(popup_state.popup.open);
    assert_eq!(popup_state.popup.side, PopupSide::Above);
    assert!(popup_state.popup.bounds.x >= viewport.x);
    assert!(popup_state.popup.bounds.y >= viewport.y);
    assert!(
        popup_state.popup.bounds.x + popup_state.popup.bounds.width <= viewport.x + viewport.width
    );
    assert!(
        popup_state.popup.bounds.y + popup_state.popup.bounds.height
            <= viewport.y + viewport.height
    );
    assert!(popup_state.popup.bounds.y + popup_state.popup.bounds.height <= trigger.y);

    let owner_hit = app.world().get::<UiHitBox>(owner).unwrap();
    assert_eq!(
        owner_hit.rect, trigger,
        "open popup must not steal trigger hitbox"
    );
    let mut option_query = app.world_mut().query::<(Entity, &DropdownOptionControl)>();
    let options: Vec<_> = option_query
        .iter(app.world())
        .filter(|(_, option)| option.owner == owner)
        .map(|(entity, option)| (entity, option.clone()))
        .collect();
    assert_eq!(options.len(), 12);
    for (entity, option) in &options {
        let expected_visible = option.index >= popup_state.first_visible
            && option.index
                < popup_state
                    .first_visible
                    .saturating_add(popup_state.visible_count);
        assert_eq!(
            app.world()
                .get::<UiVisible>(*entity)
                .is_some_and(|visible| visible.0),
            expected_visible,
            "option row visibility follows the popup's virtual range"
        );
        if expected_visible {
            assert!(app.world().get::<UiHitBox>(*entity).is_some());
        }
    }
    assert!(app
            .world()
            .resource::<DisplayList>()
            .widget_items()
            .iter()
            .any(|item| matches!(&item.primitive, Primitive::TextWrapped { text, .. } if text == "Option 0")));

    let click = |target| UiRoutedEvent::Click {
        window,
        target,
        button: UiPointerButton::Primary,
        click_count: 1,
        position: [trigger.x + 4.0, trigger.y + 4.0],
    };
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![click(owner)];
    app.update();
    assert!(!app.world().get::<Dropdown>(owner).unwrap().open);
    assert_eq!(app.world().get::<UiHitBox>(owner).unwrap().rect, trigger);

    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![click(owner)];
    app.update();
    assert!(app.world().get::<Dropdown>(owner).unwrap().open);
    let option_entity = options
        .iter()
        .find_map(|(entity, option)| (option.index == 2).then_some(*entity))
        .unwrap();
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Click {
        window,
        target: option_entity,
        button: UiPointerButton::Primary,
        click_count: 1,
        position: [trigger.x + 4.0, trigger.y + 4.0],
    }];
    app.update();
    let dropdown = app.world().get::<Dropdown>(owner).unwrap();
    assert_eq!(dropdown.selected, Some(2));
    assert!(!dropdown.open);
    assert!(app
            .world_mut()
            .resource_mut::<WidgetEventQueue>()
            .take()
            .iter()
            .any(|event| matches!(event, WidgetEvent::ValueChanged { target, before: WidgetValue::Option(Some(0)), after: WidgetValue::Option(Some(2)) } if *target == owner)));

    let key = |key| UiRoutedEvent::Key {
        window,
        target: owner,
        key,
        pressed: true,
        repeat: false,
        modifiers: UiModifiers::default(),
    };
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![key(UiKeyCode::Enter)];
    app.update();
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![key(UiKeyCode::PageDown)];
    app.update();
    assert_eq!(
        app.world().get::<Dropdown>(owner).unwrap().highlighted,
        Some(8)
    );
    assert_eq!(
        app.world()
            .get::<DropdownPopupState>(owner)
            .unwrap()
            .first_visible,
        3
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Wheel {
        window,
        target: owner,
        position: [trigger.x + 8.0, trigger.y + 8.0],
        delta: [0.0, -1.0],
        unit: bbui_core::UiWheelUnit::Lines,
        modifiers: UiModifiers::default(),
    }];
    app.update();
    assert_eq!(
        app.world()
            .get::<DropdownPopupState>(owner)
            .unwrap()
            .first_visible,
        6,
        "wheel scrolling advances the virtual option viewport"
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![key(UiKeyCode::End)];
    app.update();
    assert_eq!(
        app.world().get::<Dropdown>(owner).unwrap().highlighted,
        Some(11)
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![key(UiKeyCode::Enter)];
    app.update();
    assert_eq!(
        app.world().get::<Dropdown>(owner).unwrap().selected,
        Some(11)
    );
    assert!(!app.world().get::<Dropdown>(owner).unwrap().open);
    assert!(app
            .world_mut()
            .resource_mut::<WidgetEventQueue>()
            .take()
            .iter()
            .any(|event| matches!(event, WidgetEvent::ValueChanged { target, before: WidgetValue::Option(Some(2)), after: WidgetValue::Option(Some(11)) } if *target == owner)));
}

#[test]
pub(super) fn eva_select_keeps_native_popup_with_source_trigger_text() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
    let window = app.world_mut().spawn_empty().id();
    app.world_mut().spawn(UiLayoutRoot::new(
        window,
        Rect::new(0.0, 0.0, 500.0, 320.0),
        1.0,
    ));
    let owner = WidgetTree::new(crate::eva::controls::select(
        &crate::eva::EvaTheme::default(),
        "UNIT",
        ["KESTREL-04", "KESTREL-05"],
        Some(0),
        &crate::eva::EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), None)
    .unwrap();
    app.world_mut().entity_mut(owner).remove::<UiRole>();
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect: Rect::new(20.0, 30.0, 220.0, 36.0),
        clip: None,
        z: 2,
        content_size: [220.0, 36.0],
        dpi_scale: 1.0,
    });
    app.world_mut().get_mut::<Dropdown>(owner).unwrap().open();
    app.update();
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&owner].items;
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::TextWrapped { text, .. } if text == "KESTREL-04"
    )));
    assert!(!items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::TextWrapped { text, .. } if text.contains("UNIT:")
    )));
    assert!(
        items
            .iter()
            .any(|item| matches!(&item.primitive, Primitive::RoundedBorder { width: 1.5, .. }))
    );
    assert!(
        app.world()
            .get::<DropdownPopupState>(owner)
            .unwrap()
            .popup
            .open
    );
    let options = app
        .world()
        .iter_entities()
        .filter(|entry| {
            entry
                .get::<DropdownOptionControl>()
                .is_some_and(|option| option.owner == owner)
        })
        .count();
    assert_eq!(options, 2);
}

#[test]
pub(super) fn eva_fui_select_uses_underlined_trigger_and_scoped_popup() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
    let window = app.world_mut().spawn_empty().id();
    app.world_mut().spawn(UiLayoutRoot::new(
        window,
        Rect::new(0.0, 0.0, 500.0, 320.0),
        1.0,
    ));
    let theme =
        crate::eva::EvaTheme::new(crate::eva::EvaPreset::Modern, bbui_style::ThemeKind::Dark);
    let owner = WidgetTree::new(crate::eva::controls::select(
        &theme,
        "UNIT",
        ["KESTREL-04", "KESTREL-05"],
        Some(0),
        &crate::eva::EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), None)
    .unwrap();
    app.world_mut().entity_mut(owner).remove::<UiRole>();
    let rect = Rect::new(20.0, 30.0, 220.0, 36.0);
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect,
        clip: None,
        z: 2,
        content_size: [rect.width, rect.height],
        dpi_scale: 1.0,
    });
    app.world_mut().get_mut::<Dropdown>(owner).unwrap().open();
    app.update();
    let items = &app.world().resource::<DisplayList>().widget_fragments()[&owner].items;
    assert!(items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::RoundedRect { rect: line, radius: 0.0, .. }
            if line.y > rect.y + 30.0 && line.height <= 2.0
    )));
    assert!(!items.iter().any(|item| matches!(
        &item.primitive,
        Primitive::RoundedBorder { rect: border, .. }
            if border.y == rect.y && border.height == rect.height
    )));
    let popup = app.world().get::<DropdownPopupState>(owner).unwrap().popup;
    assert!(popup.open);
    assert!(popup.bounds.width >= 230.0);
    let first = app
        .world()
        .iter_entities()
        .find(|entry| {
            entry
                .get::<DropdownOptionControl>()
                .is_some_and(|option| option.owner == owner && option.index == 0)
        })
        .unwrap();
    let first_rect = first.get::<UiLayoutResult>().unwrap().rect;
    assert_eq!(first_rect.x, popup.bounds.x + 4.0);
    assert_eq!(first_rect.y, popup.bounds.y + 4.0);
    assert_eq!(first_rect.height, 30.0);
}

#[test]
pub(super) fn radio_group_materializes_stable_option_controls_for_pointer_and_accessibility() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let owner = WidgetTree::new(WidgetNode::radio_group(
        "Mode",
        RadioGroup::new(["Object", "Edit", "Sculpt"], Some(0)),
    ))
    .spawn(app.world_mut(), None)
    .unwrap();
    let rect = Rect::new(12.0, 18.0, 180.0, 96.0);
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect,
        clip: None,
        z: 2,
        content_size: [rect.width, rect.height],
        dpi_scale: 1.0,
    });
    app.update();
    let mut query = app.world_mut().query::<(Entity, &RadioOptionControl)>();
    let before: Vec<_> = query
        .iter(app.world())
        .filter(|(_, option)| option.owner == owner)
        .map(|(entity, option)| (entity, option.clone()))
        .collect();
    assert_eq!(before.len(), 3);
    assert_eq!(before[0].1.label, "Object");
    assert!(before[0].1.selected);
    assert_eq!(before[1].1.label, "Edit");
    assert!(!before[1].1.selected);
    assert!(before.iter().all(|(entity, _)| {
        app.world().get::<UiHitBox>(*entity).is_some()
            && app
                .world()
                .get::<UiLayoutResult>(*entity)
                .is_some_and(|layout| layout.window == window)
    }));

    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Click {
        window,
        target: before[1].0,
        button: UiPointerButton::Primary,
        click_count: 1,
        position: [24.0, 55.0],
    }];
    app.update();
    assert_eq!(
        app.world().get::<RadioGroup>(owner).unwrap().selected,
        Some(1)
    );
    let mut query = app.world_mut().query::<(Entity, &RadioOptionControl)>();
    let after: Vec<_> = query
        .iter(app.world())
        .filter(|(_, option)| option.owner == owner)
        .map(|(entity, option)| (entity, option.clone()))
        .collect();
    assert_eq!(
        after.iter().map(|(entity, _)| *entity).collect::<Vec<_>>(),
        before.iter().map(|(entity, _)| *entity).collect::<Vec<_>>()
    );
    assert!(after[1].1.selected);
    assert!(app
            .world_mut()
            .resource_mut::<WidgetEventQueue>()
            .take()
            .iter()
            .any(|event| matches!(event, WidgetEvent::ValueChanged { target, before: WidgetValue::Option(Some(0)), after: WidgetValue::Option(Some(1)) } if *target == owner)));
}

#[test]
pub(super) fn eva_radio_options_hit_the_painted_source_rows() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let mut group = RadioGroup::new(["INTERNAL", "EXTERNAL"], Some(0));
    group.options[1].trailing_label = Some("外部".into());
    group.row_metrics = Some(crate::RadioRowMetrics::new(20, 41, 8));
    let owner = WidgetTree::new(WidgetNode::radio_group("POWER", group))
        .spawn(app.world_mut(), None)
        .unwrap();
    let rect = Rect::new(10.0, 20.0, 240.0, 110.0);
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect,
        clip: None,
        z: 2,
        content_size: [rect.width, rect.height],
        dpi_scale: 1.0,
    });
    app.update();
    let mut query = app.world_mut().query::<(Entity, &RadioOptionControl)>();
    let rows: Vec<_> = query
        .iter(app.world())
        .filter(|(_, option)| option.owner == owner)
        .map(|(entity, option)| (entity, option.clone()))
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].1.label, "EXTERNAL 外部");
    for (index, (entity, _)) in rows.iter().enumerate() {
        let hit = app.world().get::<UiHitBox>(*entity).unwrap();
        let expected = crate::RadioRowMetrics::new(20, 41, 8).rect(rect, index, 2);
        assert_eq!(
            hit.rect,
            UiRect::new(expected.x, expected.y, expected.width, expected.height)
        );
    }
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Click {
        window,
        target: rows[1].0,
        button: UiPointerButton::Primary,
        click_count: 1,
        position: [24.0, 100.0],
    }];
    app.update();
    assert_eq!(
        app.world().get::<RadioGroup>(owner).unwrap().selected,
        Some(1)
    );
}

#[test]
pub(super) fn option_views_skip_idle_rows_and_track_direct_model_writes() {
    let mut world = World::new();
    world.init_resource::<Theme>();
    world.init_resource::<WidgetControlOptionItems>();
    let window = world.spawn_empty().id();
    let viewport = Rect::new(0.0, 0.0, 500.0, 320.0);
    let root = world.spawn(UiLayoutRoot::new(window, viewport, 1.0)).id();
    let dropdown_rect = Rect::new(20.0, 20.0, 180.0, 24.0);
    let mut dropdown = Dropdown::new(["First", "Second", "Third"], Some(0));
    dropdown.open();
    let dropdown_owner = world
        .spawn((
            UiNode,
            dropdown,
            UiLayoutResult {
                window,
                rect: dropdown_rect,
                clip: None,
                z: 1,
                content_size: [dropdown_rect.width, dropdown_rect.height],
                dpi_scale: 1.0,
            },
        ))
        .id();
    let radio_rect = Rect::new(20.0, 140.0, 180.0, 100.0);
    let radio_owner = world
        .spawn((
            UiNode,
            RadioGroup::new(["A", "B", "C"], Some(0)),
            UiLayoutResult {
                window,
                rect: radio_rect,
                clip: None,
                z: 1,
                content_size: [radio_rect.width, radio_rect.height],
                dpi_scale: 1.0,
            },
        ))
        .id();

    sync_control_option_views(&mut world);
    let dropdown_rows =
        world.resource::<WidgetControlOptionItems>().dropdowns[&dropdown_owner].clone();
    let radio_rows = world.resource::<WidgetControlOptionItems>().radios[&radio_owner].clone();
    let dropdown_ticks = dropdown_rows
        .iter()
        .map(|entity| {
            (
                entity_component_changed_tick::<DropdownOptionControl>(&world, *entity),
                entity_component_changed_tick::<UiVisible>(&world, *entity),
                entity_component_changed_tick::<UiEnabled>(&world, *entity),
                entity_component_changed_tick::<UiLayoutResult>(&world, *entity),
                entity_component_changed_tick::<UiHitBox>(&world, *entity),
            )
        })
        .collect::<Vec<_>>();
    let radio_ticks = radio_rows
        .iter()
        .map(|entity| {
            (
                entity_component_changed_tick::<RadioOptionControl>(&world, *entity),
                entity_component_changed_tick::<UiVisible>(&world, *entity),
                entity_component_changed_tick::<UiEnabled>(&world, *entity),
                entity_component_changed_tick::<UiLayoutResult>(&world, *entity),
                entity_component_changed_tick::<UiHitBox>(&world, *entity),
            )
        })
        .collect::<Vec<_>>();
    world.increment_change_tick();
    sync_control_option_views(&mut world);
    assert_eq!(
        dropdown_rows
            .iter()
            .map(|entity| (
                entity_component_changed_tick::<DropdownOptionControl>(&world, *entity),
                entity_component_changed_tick::<UiVisible>(&world, *entity),
                entity_component_changed_tick::<UiEnabled>(&world, *entity),
                entity_component_changed_tick::<UiLayoutResult>(&world, *entity),
                entity_component_changed_tick::<UiHitBox>(&world, *entity),
            ))
            .collect::<Vec<_>>(),
        dropdown_ticks,
        "idle dropdown sync must not rewrite option components"
    );
    assert_eq!(
        radio_rows
            .iter()
            .map(|entity| (
                entity_component_changed_tick::<RadioOptionControl>(&world, *entity),
                entity_component_changed_tick::<UiVisible>(&world, *entity),
                entity_component_changed_tick::<UiEnabled>(&world, *entity),
                entity_component_changed_tick::<UiLayoutResult>(&world, *entity),
                entity_component_changed_tick::<UiHitBox>(&world, *entity),
            ))
            .collect::<Vec<_>>(),
        radio_ticks,
        "idle radio sync must not rewrite option components"
    );
    let scans = world.resource::<OptionSyncGate>().scans;
    sync_control_option_views(&mut world);
    assert_eq!(world.resource::<OptionSyncGate>().scans, scans);
    let unrelated_layout = *world.get::<UiLayoutResult>(dropdown_owner).unwrap();
    let unrelated = world.spawn(unrelated_layout).id();
    world.increment_change_tick();
    world.get_mut::<UiLayoutResult>(unrelated).unwrap().rect.x += 1.0;
    sync_control_option_views(&mut world);
    assert_eq!(world.resource::<OptionSyncGate>().scans, scans);

    world.get_mut::<Dropdown>(dropdown_owner).unwrap().selected = Some(1);
    world.get_mut::<RadioGroup>(radio_owner).unwrap().selected = Some(1);
    sync_control_option_views(&mut world);
    assert!(
        world
            .get::<DropdownOptionControl>(dropdown_rows[1])
            .unwrap()
            .selected
    );
    assert!(
        world
            .get::<RadioOptionControl>(radio_rows[1])
            .unwrap()
            .selected
    );
    let scans = world.resource::<OptionSyncGate>().scans;
    world.add_observer(mark_widget_view_input_removed::<UiLayoutRoot>);
    world.despawn(root);
    world.clear_trackers();
    sync_control_option_views(&mut world);
    assert!(world.resource::<OptionSyncGate>().scans > scans);
}

#[test]
pub(super) fn choice_tab_motion_does_not_rebuild_accessible_options() {
    let mut app = App::new();
    app.init_resource::<Theme>()
        .init_resource::<UiDirty>()
        .insert_resource(bbui_style::UiReducedMotion(true))
        .add_systems(Update, crate::choice_tabs::advance_choice_tabs);
    let window = app.world_mut().spawn_empty().id();
    let rect = Rect::new(0.0, 0.0, 180.0, 32.0);
    let owner = app
        .world_mut()
        .spawn((
            UiNode,
            ChoiceTabs::new(["Grid", "List"], 0),
            UiLayoutResult {
                window,
                rect,
                clip: None,
                z: 1,
                content_size: [rect.width, rect.height],
                dpi_scale: 1.0,
            },
        ))
        .id();
    sync_control_option_views(app.world_mut());
    app.world_mut()
        .get_mut::<ChoiceTabs>(owner)
        .unwrap()
        .select(1);
    sync_control_option_views(app.world_mut());
    let option = app
        .world()
        .resource::<WidgetControlOptionItems>()
        .choice_tabs[&owner][1];
    let option_tick = entity_component_changed_tick::<RadioOptionControl>(app.world(), option);
    let model_tick = entity_component_changed_tick::<ChoiceTabs>(app.world(), owner);
    app.update();
    assert_eq!(
        app.world().get::<ChoiceTabs>(owner).unwrap().visual_index,
        1.0
    );
    assert_eq!(
        entity_component_changed_tick::<ChoiceTabs>(app.world(), owner),
        model_tick
    );
    sync_control_option_views(app.world_mut());
    assert_eq!(
        entity_component_changed_tick::<RadioOptionControl>(app.world(), option),
        option_tick
    );

    app.world_mut()
        .resource_mut::<bbui_style::UiReducedMotion>()
        .0 = false;
    app.world_mut()
        .insert_resource(bevy_time::Time::<()>::default());
    app.world_mut()
        .get_mut::<ChoiceTabs>(owner)
        .unwrap()
        .select(0);
    sync_control_option_views(app.world_mut());
    let model_tick = entity_component_changed_tick::<ChoiceTabs>(app.world(), owner);
    let option_tick = entity_component_changed_tick::<RadioOptionControl>(app.world(), option);
    for _ in 0..2 {
        app.world_mut()
            .resource_mut::<bevy_time::Time>()
            .advance_by(std::time::Duration::from_millis(16));
        app.update();
        assert!(
            app.world()
                .get::<crate::choice_tabs::ChoiceTabAnimating>(owner)
                .is_some()
        );
        assert_eq!(
            entity_component_changed_tick::<ChoiceTabs>(app.world(), owner),
            model_tick
        );
        sync_control_option_views(app.world_mut());
        assert_eq!(
            entity_component_changed_tick::<RadioOptionControl>(app.world(), option),
            option_tick
        );
    }
    app.world_mut()
        .resource_mut::<bbui_style::UiReducedMotion>()
        .0 = true;
    app.update();
    assert!(
        app.world()
            .get::<crate::choice_tabs::ChoiceTabAnimating>(owner)
            .is_none()
    );
}

#[test]
fn dropdown_popup_metrics_control_bounds_without_a_theme_role() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
    let window = app.world_mut().spawn_empty().id();
    app.world_mut().spawn(UiLayoutRoot::new(
        window,
        Rect::new(0.0, 0.0, 500.0, 320.0),
        1.0,
    ));
    let owner = WidgetTree::new(
        WidgetNode::dropdown("UNIT", ["A", "B"], Some(0))
            .with_component(crate::DropdownPopupMetrics::new(30.0, 2.0, 4.0, 230.0)),
    )
    .spawn(app.world_mut(), None)
    .unwrap();
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect: Rect::new(20.0, 30.0, 220.0, 36.0),
        clip: None,
        z: 2,
        content_size: [220.0, 36.0],
        dpi_scale: 1.0,
    });
    app.world_mut().get_mut::<Dropdown>(owner).unwrap().open();
    app.update();
    let bounds = app
        .world()
        .get::<DropdownPopupState>(owner)
        .unwrap()
        .popup
        .bounds;
    assert_eq!(bounds.width, 230.0);
    assert_eq!(bounds.height, 70.0);
    let rows: Vec<_> = app
        .world()
        .iter_entities()
        .filter_map(|entry| {
            entry
                .get::<DropdownOptionControl>()
                .filter(|option| option.owner == owner)
                .map(|option| (option.index, entry.get::<UiHitBox>().unwrap().rect))
        })
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1].1.height, 30.0);
}
