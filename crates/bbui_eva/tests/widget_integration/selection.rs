use super::*;

#[test]
fn eva_toggle_group_keyboard_activation_keeps_selection_host_owned() {
    use bbui_eva::{EvaTheme, EvaVisuals, controls};

    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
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
    .spawn(app.world_mut(), None)
    .unwrap();
    let children = app.world().get::<UiChildren>(root).unwrap().0.clone();
    let second = children[1];
    let mut events = Vec::new();
    send(
        &mut app,
        UiRoutedEvent::Key {
            window,
            target: second,
            key: UiKeyCode::Space,
            pressed: true,
            repeat: false,
            modifiers: UiModifiers::default(),
        },
        &mut events,
    );
    assert!(
        events.iter().any(|event| {
            matches!(event, WidgetEvent::Activated { target } if *target == second)
        })
    );
    assert_eq!(
        app.world().get::<bbui_widgets::ToggleButtonPressed>(second),
        Some(&bbui_widgets::ToggleButtonPressed(false)),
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
    .reconcile(app.world_mut(), root)
    .unwrap();
    assert_eq!(app.world().get::<UiChildren>(root).unwrap().0, children);
    assert_eq!(
        app.world().get::<bbui_widgets::ToggleButtonPressed>(second),
        Some(&bbui_widgets::ToggleButtonPressed(true)),
    );
}

#[test]
fn eva_countdown_console_controls_emit_keyed_host_requests() {
    use bbui_eva::{
        EvaTheme, EvaVisuals,
        telemetry::{
            self, CountdownConsoleOptions, CountdownPower, CountdownReading, CountdownTempo,
        },
    };

    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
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
    .spawn(app.world_mut(), None)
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
    let tempo = keyed(app.world(), "countdown-tempo");
    let external = keyed(app.world(), "countdown-power-external");
    assert_eq!(app.world().get::<ChoiceTabs>(tempo).unwrap().selected, 2);
    let mut events = Vec::new();
    send(
        &mut app,
        UiRoutedEvent::Key {
            window,
            target: tempo,
            key: UiKeyCode::ArrowLeft,
            pressed: true,
            repeat: false,
            modifiers: UiModifiers::default(),
        },
        &mut events,
    );
    send(
        &mut app,
        UiRoutedEvent::Key {
            window,
            target: external,
            key: UiKeyCode::Enter,
            pressed: true,
            repeat: false,
            modifiers: UiModifiers::default(),
        },
        &mut events,
    );
    assert!(events.iter().any(|event| matches!(event, WidgetEvent::ValueChanged { target, after: WidgetValue::Option(Some(1)), .. } if *target == tempo)));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, WidgetEvent::Activated { target } if *target == external))
    );
    assert_eq!(app.world().get::<ChoiceTabs>(tempo).unwrap().selected, 1);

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
    .reconcile(app.world_mut(), root)
    .unwrap();
    assert_eq!(keyed(app.world(), "countdown-tempo"), tempo);
    assert_eq!(keyed(app.world(), "countdown-power-external"), external);
    assert_eq!(app.world().get::<ChoiceTabs>(tempo).unwrap().selected, 1);
    assert!(
        !app.world()
            .get::<ChoiceTabs>(tempo)
            .unwrap()
            .animate_selection
    );
    assert_eq!(
        app.world()
            .get::<bbui_widgets::ToggleButtonPressed>(external),
        Some(&bbui_widgets::ToggleButtonPressed(true))
    );
}

#[test]
fn eva_tabs_reuse_choice_navigation_with_tab_semantics() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();

    let theme = bbui_eva::EvaTheme::default();
    let owner = WidgetTree::new(bbui_eva::controls::tabs(
        &theme,
        ["SYSTEM", "MISSION", "LOG"],
        0,
        &bbui_eva::EvaVisuals::default(),
    ))
    .spawn(app.world_mut(), None)
    .unwrap();
    let rect = Rect::new(0.0, 0.0, 300.0, 32.0);
    app.world_mut().entity_mut(owner).insert(UiLayoutResult {
        window,
        rect,
        clip: None,
        z: 1,
        content_size: [rect.width, rect.height],
        dpi_scale: 1.0,
    });
    assert!(app.world().get::<bbui_core::UiTabList>(owner).is_some());
    app.world_mut().entity_mut(owner).remove::<UiRole>();
    app.update();
    let options = option_entities(app.world(), owner);
    assert_eq!(options.len(), 3);
    assert!(app.world().get::<UiTab>(options[0]).unwrap().selected);
    assert!(!app.world().get::<UiTab>(options[1]).unwrap().selected);
    let mut events = Vec::new();
    send(
        &mut app,
        UiRoutedEvent::Key {
            window,
            target: owner,
            key: UiKeyCode::ArrowRight,
            pressed: true,
            repeat: false,
            modifiers: UiModifiers::default(),
        },
        &mut events,
    );
    assert_eq!(app.world().get::<ChoiceTabs>(owner).unwrap().selected, 1);
    assert!(events.iter().any(|event| matches!(
        event,
        WidgetEvent::ValueChanged { target, .. } if *target == owner
    )));
    app.update();
    assert!(!app.world().get::<UiTab>(options[0]).unwrap().selected);
    assert!(app.world().get::<UiTab>(options[1]).unwrap().selected);
    assert_eq!(
        app.world()
            .get::<RadioOptionControl>(options[1])
            .unwrap()
            .label,
        "MISSION"
    );
}

#[test]
fn eva_select_keeps_native_popup_with_source_trigger_text() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
    let window = app.world_mut().spawn_empty().id();
    app.world_mut().spawn(UiLayoutRoot::new(
        window,
        Rect::new(0.0, 0.0, 500.0, 320.0),
        1.0,
    ));
    let owner = WidgetTree::new(bbui_eva::controls::select(
        &bbui_eva::EvaTheme::default(),
        "UNIT",
        ["KESTREL-04", "KESTREL-05"],
        Some(0),
        &bbui_eva::EvaVisuals::default(),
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
fn eva_fui_select_uses_underlined_trigger_and_scoped_popup() {
    let mut app = App::new();
    app.add_plugins((bbui_style::StylePlugin, WidgetPlugin));
    let window = app.world_mut().spawn_empty().id();
    app.world_mut().spawn(UiLayoutRoot::new(
        window,
        Rect::new(0.0, 0.0, 500.0, 320.0),
        1.0,
    ));
    let theme = bbui_eva::EvaTheme::new(bbui_eva::EvaPreset::Modern, bbui_style::ThemeKind::Dark);
    let owner = WidgetTree::new(bbui_eva::controls::select(
        &theme,
        "UNIT",
        ["KESTREL-04", "KESTREL-05"],
        Some(0),
        &bbui_eva::EvaVisuals::default(),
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
