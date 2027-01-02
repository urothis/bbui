use super::*;

#[test]
fn source_slider_inline_track_uses_the_same_bounds_for_paint_and_drag() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let rect = UiRect::new(20.0, 30.0, 350.0, 36.0);
    let target = app
        .world_mut()
        .spawn((
            UiNode,
            UiVisible(true),
            UiEnabled(true),
            ControlFrameTreatment::Framed,
            Slider::new(25.0, 0.0, 100.0, 1.0).unwrap(),
            UiHitBox {
                window: Some(window),
                rect,
                clip: None,
                z_index: 1,
            },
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
    app.update();
    let theme = app.world().resource::<Theme>();
    let (left, right) = slider_track_x(rect, theme, SliderTrackLayout::SourceScalar);
    assert_eq!((left, right), (104.0, 318.0));
    assert_eq!(
        slider_track_x(
            UiRect::new(20.0, 30.0, 180.0, 36.0),
            theme,
            SliderTrackLayout::SourceScalar,
        ),
        (30.0, 190.0)
    );
    let narrow = UiRect::new(20.0, 30.0, 255.0, 36.0);
    assert_eq!(
        slider_track_x(narrow, theme, SliderTrackLayout::SourceScalar),
        (30.0, 265.0)
    );
    assert_eq!(
        slider_track_x(narrow, theme, SliderTrackLayout::SourceRange),
        (30.0, 265.0)
    );
    assert_eq!(
        slider_track_x(
            UiRect::new(20.0, 30.0, 292.0, 36.0),
            theme,
            SliderTrackLayout::SourceRange
        ),
        (104.0, 224.0)
    );
    let compact_rect = UiRect::new(20.0, 80.0, 180.0, 36.0);
    let compact = app
        .world_mut()
        .spawn((
            UiNode,
            UiVisible(true),
            UiEnabled(true),
            ControlFrameTreatment::Framed,
            Slider::new(25.0, 0.0, 100.0, 1.0).unwrap(),
            UiLayoutResult {
                window,
                rect: compact_rect,
                clip: None,
                z: 1,
                content_size: [compact_rect.width, compact_rect.height],
                dpi_scale: 1.0,
            },
        ))
        .id();
    app.update();
    assert!(
        app.world().resource::<DisplayList>().widget_fragments()[&compact]
            .items
            .iter()
            .any(
                |item| matches!(item.primitive, Primitive::RoundedRect { rect, .. }
            if rect.x == 30.0 && rect.width == 160.0 && rect.y == 103.5)
            )
    );
    let midpoint = (left + right) * 0.5;
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![
        UiRoutedEvent::PointerDown {
            window,
            target,
            button: UiPointerButton::Primary,
            position: [midpoint, 48.0],
        },
        UiRoutedEvent::PointerUp {
            window,
            target,
            button: UiPointerButton::Primary,
            position: [midpoint, 48.0],
            cancelled: false,
        },
    ];
    app.update();
    assert_eq!(
        app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection(),
        50.0
    );
}

#[test]
fn range_slider_drag_streams_changes_commits_once_and_undoes() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let rect = UiRect::new(0.0, 0.0, 260.0, 48.0);
    let target = app
        .world_mut()
        .spawn((
            UiNode,
            UiVisible(true),
            UiEnabled(true),
            UiFocusable,
            UiKey("range-test".into()),
            RangeSlider::new([20.0, 80.0], 0.0, 100.0, 5.0)
                .unwrap()
                .with_label("RANGE"),
            UiHitBox {
                window: Some(window),
                rect,
                clip: None,
                z_index: 1,
            },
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
    app.update();
    let painted = app.world().resource::<DisplayList>().widget_items();
    assert!(
        painted
            .iter()
            .filter(|item| matches!(item.primitive, Primitive::RoundedRect { .. }))
            .count()
            >= 5
    );
    let base_theme = app.world().resource::<Theme>().clone();
    let (left, right) = slider_track_x(rect, &base_theme, SliderTrackLayout::Native);
    let x = |position: f32| left + (right - left) * position;
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![
        UiRoutedEvent::PointerDown {
            window,
            target,
            button: UiPointerButton::Primary,
            position: [x(0.2), 30.0],
        },
        UiRoutedEvent::PointerMoved {
            window,
            target,
            position: [x(0.65), 30.0],
            delta: [x(0.65) - x(0.2), 0.0],
            dragging: true,
        },
        UiRoutedEvent::PointerUp {
            window,
            target,
            button: UiPointerButton::Primary,
            position: [x(0.65), 30.0],
            cancelled: false,
        },
    ];
    app.update();
    assert_eq!(
        app.world().get::<RangeSlider>(target).unwrap().values(),
        [65.0, 80.0]
    );
    let events = &app.world().resource::<WidgetEventQueue>().0;
    assert!(events.iter().any(|event| matches!(event, WidgetEvent::RangeChanged { target: entity, after: [65.0, 80.0], .. } if *entity == target)));
    assert_eq!(events.iter().filter(|event| matches!(event, WidgetEvent::RangeCommitted { target: entity, .. } if *entity == target)).count(), 1);
    assert_eq!(app.world().resource::<bbui_core::UiHistory>().undo_len(), 1);
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Key {
        window,
        target,
        key: UiKeyCode::Z,
        pressed: true,
        repeat: false,
        modifiers: UiModifiers {
            control: true,
            ..UiModifiers::default()
        },
    }];
    app.update();
    assert_eq!(
        app.world().get::<RangeSlider>(target).unwrap().values(),
        [20.0, 80.0]
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![
        UiRoutedEvent::PointerDown {
            window,
            target,
            button: UiPointerButton::Primary,
            position: [x(0.8), 30.0],
        },
        UiRoutedEvent::PointerMoved {
            window,
            target,
            position: [x(0.95), 30.0],
            delta: [x(0.95) - x(0.8), 0.0],
            dragging: true,
        },
        UiRoutedEvent::PointerCancel { window, target },
    ];
    app.update();
    assert_eq!(
        app.world().get::<RangeSlider>(target).unwrap().values(),
        [20.0, 80.0]
    );
    assert!(app.world().resource::<WidgetEventQueue>().0.iter().any(|event| matches!(event, WidgetEvent::RangeCancelled { target: entity, restored: [20.0, 80.0] } if *entity == target)));
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Key {
        window,
        target,
        key: UiKeyCode::End,
        pressed: true,
        repeat: false,
        modifiers: UiModifiers::default(),
    }];
    app.update();
    assert_eq!(
        app.world().get::<RangeSlider>(target).unwrap().values(),
        [20.0, 100.0]
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![
        UiRoutedEvent::Key {
            window,
            target,
            key: UiKeyCode::Space,
            pressed: true,
            repeat: false,
            modifiers: UiModifiers::default(),
        },
        UiRoutedEvent::Key {
            window,
            target,
            key: UiKeyCode::ArrowRight,
            pressed: true,
            repeat: false,
            modifiers: UiModifiers::default(),
        },
    ];
    app.update();
    assert_eq!(
        app.world().get::<RangeSlider>(target).unwrap().values(),
        [25.0, 100.0]
    );
}

#[test]
pub(super) fn exact_scrub_uses_bui_integer_snap_without_losing_wide_values() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let target = app.world_mut().spawn(NumericField::integer(23)).id();
    begin_numeric_scrub(app.world_mut(), window, target, [0.0, 0.0]);
    update_numeric_scrub(
        app.world_mut(),
        window,
        [5.0, 0.0],
        5.0,
        UiModifiers::default(),
    );
    assert_eq!(
        app.world()
            .get::<NumericField>(target)
            .unwrap()
            .typed_value(),
        NumericValue::Integer(28)
    );
    update_numeric_scrub(
        app.world_mut(),
        window,
        [5.0, 0.0],
        0.0,
        UiModifiers {
            control: true,
            ..UiModifiers::default()
        },
    );
    assert_eq!(
        app.world()
            .get::<NumericField>(target)
            .unwrap()
            .typed_value(),
        NumericValue::Integer(20)
    );
    update_numeric_scrub(
        app.world_mut(),
        window,
        [5.0, 0.0],
        0.0,
        UiModifiers {
            control: true,
            shift: true,
            ..UiModifiers::default()
        },
    );
    assert_eq!(
        app.world()
            .get::<NumericField>(target)
            .unwrap()
            .typed_value(),
        NumericValue::Integer(0)
    );

    let snap = NumericModifiers {
        precision: false,
        snap: true,
    };
    assert_eq!(
        exact_scrub_value(NumericValue::Integer(-17), 1, 0.0, snap, (None, None)),
        NumericValue::Integer(-10)
    );
    assert_eq!(
        exact_scrub_value(
            NumericValue::Unsigned(u64::MAX - 15),
            1,
            0.0,
            snap,
            (None, None)
        ),
        NumericValue::Unsigned((u64::MAX - 15) / 10 * 10)
    );
    assert_eq!(
        exact_scrub_value(
            NumericValue::Integer(97),
            1,
            0.0,
            snap,
            (None, Some(NumericValue::Integer(97)))
        ),
        NumericValue::Integer(97)
    );
}

#[test]
pub(super) fn exact_group_scrub_keeps_typed_values_without_a_float_gesture() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let spawn_field = |world: &mut World, y: f32, value: u64| {
        world
            .spawn((
                UiNode,
                UiHitBox {
                    window: Some(window),
                    rect: UiRect::new(0.0, y, 100.0, 18.0),
                    clip: None,
                    z_index: 0,
                },
                NumericField::unsigned(value),
            ))
            .id()
    };
    let first = spawn_field(app.world_mut(), 0.0, u64::MAX - 30);
    let second = spawn_field(app.world_mut(), 20.0, u64::MAX - 40);
    begin_numeric_scrub(app.world_mut(), window, first, [5.0, 9.0]);
    update_numeric_scrub(
        app.world_mut(),
        window,
        [5.0, 29.0],
        0.0,
        UiModifiers::default(),
    );
    let scrub = app
        .world()
        .resource::<WidgetInteractionState>()
        .numeric_scrubs
        .get(&window)
        .unwrap();
    assert_eq!(scrub.targets, [first, second]);
    assert!(matches!(&scrub.engine, NumericScrubEngine::Exact { .. }));
    update_numeric_scrub(
        app.world_mut(),
        window,
        [9.0, 29.0],
        4.0,
        UiModifiers::default(),
    );
    assert_eq!(
        app.world()
            .get::<NumericField>(first)
            .unwrap()
            .typed_value(),
        NumericValue::Unsigned(u64::MAX - 26)
    );
    assert_eq!(
        app.world()
            .get::<NumericField>(second)
            .unwrap()
            .typed_value(),
        NumericValue::Unsigned(u64::MAX - 36)
    );
}

#[test]
pub(super) fn numeric_scrub_commits_and_requests_cursor_capture_once() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let target = app
        .world_mut()
        .spawn((
            UiNode,
            NumericField::new(1.0, None, None, 0.1, NumericFieldKind::Float).unwrap(),
        ))
        .id();
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![
        UiRoutedEvent::PointerDown {
            window,
            target,
            button: UiPointerButton::Primary,
            position: [5.0, 5.0],
        },
        UiRoutedEvent::PointerMoved {
            window,
            target,
            position: [10.0, 5.0],
            delta: [5.0, 0.0],
            dragging: true,
        },
        UiRoutedEvent::PointerUp {
            window,
            target,
            button: UiPointerButton::Primary,
            position: [10.0, 5.0],
            cancelled: false,
        },
    ];
    app.update();
    assert_eq!(
        app.world()
            .get::<NumericField>(target)
            .unwrap()
            .value_projection(),
        1.5
    );
    let requests: Vec<_> = app
        .world_mut()
        .resource_mut::<CursorCaptureRequestQueue>()
        .drain()
        .collect();
    assert_eq!(
        requests,
        [
            CursorCaptureRequest::Begin {
                window,
                target,
                hide_cursor: true,
                continuous: true
            },
            CursorCaptureRequest::End {
                window,
                target,
                restore_position: true
            },
        ]
    );
}

#[test]
pub(super) fn slider_routes_drag_keyboard_wheel_cancellation_and_numeric_actions() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let rect = UiRect::new(0.0, 0.0, 260.0, 32.0);
    let target = app
        .world_mut()
        .spawn((
            UiNode,
            UiVisible(true),
            UiEnabled(true),
            UiFocusable,
            Label::new("Opacity"),
            Slider::new(0.2, 0.0, 1.0, 0.1).unwrap(),
            UiHitBox {
                window: Some(window),
                rect,
                clip: None,
                z_index: 1,
            },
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
    app.update();
    let initial_paint = app.world().resource::<DisplayList>().widget_items();
    assert!(
        initial_paint
            .iter()
            .any(|item| matches!(item.primitive, Primitive::Ellipse { .. }))
    );
    assert!(
        initial_paint
            .iter()
            .any(|item| matches!(item.primitive, Primitive::RoundedRect { .. }))
    );

    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![
        UiRoutedEvent::PointerDown {
            window,
            target,
            button: UiPointerButton::Primary,
            position: [130.0, 24.0],
        },
        UiRoutedEvent::PointerMoved {
            window,
            target,
            position: [220.0, 24.0],
            delta: [90.0, 0.0],
            dragging: true,
        },
        UiRoutedEvent::PointerUp {
            window,
            target,
            button: UiPointerButton::Primary,
            position: [220.0, 24.0],
            cancelled: false,
        },
    ];
    app.update();
    app.world_mut().resource_mut::<UiRoutedEvents>().clear();
    let dragged_value = app
        .world()
        .get::<Slider>(target)
        .unwrap()
        .value_projection();
    assert!(dragged_value > 0.8 && dragged_value <= 1.0);
    assert!(
        app.world()
            .resource::<WidgetEventQueue>()
            .0
            .iter()
            .filter(|event| matches!(event,
        WidgetEvent::NumericChanging { target: event_target, .. } if *event_target == target))
            .count()
            >= 2
    );
    assert!(app.world().resource::<WidgetEventQueue>().0.iter().any(
            |event| matches!(event, WidgetEvent::NumericCommitted { target: event_target, before, after }
                if *event_target == target && *before == bbui_core::NumericValue::Float(0.2) && *after == bbui_core::NumericValue::Float(dragged_value))
        ));
    assert_eq!(app.world().resource::<bbui_core::UiHistory>().undo_len(), 1);
    app.world_mut().resource_mut::<WidgetEventQueue>().take();

    let key = |key, modifiers| UiRoutedEvent::Key {
        window,
        target,
        key,
        pressed: true,
        repeat: false,
        modifiers,
    };
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![key(
        UiKeyCode::Z,
        UiModifiers {
            control: true,
            ..UiModifiers::default()
        },
    )];
    app.update();
    assert_eq!(
        app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection(),
        0.2
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![key(
        UiKeyCode::Z,
        UiModifiers {
            control: true,
            shift: true,
            ..UiModifiers::default()
        },
    )];
    app.update();
    assert_eq!(
        app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection(),
        dragged_value
    );

    app.world_mut().resource_mut::<UiRoutedEvents>().events =
        vec![key(UiKeyCode::Home, UiModifiers::default())];
    app.update();
    assert_eq!(
        app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection(),
        0.0
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().events =
        vec![key(UiKeyCode::ArrowRight, UiModifiers::default())];
    app.update();
    assert_eq!(
        app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection(),
        0.1
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().events =
        vec![key(UiKeyCode::End, UiModifiers::default())];
    app.update();
    assert_eq!(
        app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection(),
        1.0
    );

    app.world_mut().resource_mut::<UiRoutedEvents>().clear();
    app.world_mut()
        .resource_mut::<WidgetActionQueue>()
        .push(WidgetAction::new(target, WidgetActionKind::SetNumber(0.5)));
    app.update();
    assert_eq!(
        app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection(),
        0.5
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().clear();
    app.world_mut()
        .resource_mut::<WidgetActionQueue>()
        .push(WidgetAction::new(target, WidgetActionKind::StepNumber(2)));
    app.update();
    assert!(
        (app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection()
            - 0.7)
            .abs()
            < 1e-9
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().clear();
    app.world_mut()
        .resource_mut::<WidgetActionQueue>()
        .push(WidgetAction::new(target, WidgetActionKind::ResetNumber));
    app.update();
    assert_eq!(
        app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection(),
        0.2
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().clear();
    app.world_mut()
        .resource_mut::<WidgetActionQueue>()
        .push(WidgetAction::new(target, WidgetActionKind::SetNumber(0.5)));
    app.update();
    app.world_mut().resource_mut::<UiRoutedEvents>().clear();
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Wheel {
        window,
        target,
        position: [130.0, 24.0],
        delta: [0.0, 1.0],
        unit: bbui_core::UiWheelUnit::Lines,
        modifiers: UiModifiers {
            control: true,
            ..UiModifiers::default()
        },
    }];
    app.update();
    assert!(
        (app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection()
            - 0.6)
            .abs()
            < 1e-9
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().clear();

    let before_cancel = app
        .world()
        .get::<Slider>(target)
        .unwrap()
        .value_projection();
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![
        UiRoutedEvent::PointerDown {
            window,
            target,
            button: UiPointerButton::Primary,
            position: [60.0, 24.0],
        },
        UiRoutedEvent::PointerMoved {
            window,
            target,
            position: [210.0, 24.0],
            delta: [150.0, 0.0],
            dragging: true,
        },
        key(UiKeyCode::Escape, UiModifiers::default()),
    ];
    app.update();
    assert_eq!(
        app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection(),
        before_cancel
    );
    assert!(app.world().resource::<WidgetEventQueue>().0.iter().any(
        |event| matches!(event, WidgetEvent::NumericCancelled { target: event_target, restored }
                if *event_target == target && restored == &[bbui_core::NumericValue::Float(before_cancel)])
    ));

    app.world_mut().get_mut::<Slider>(target).unwrap().enabled = false;
    app.world_mut().resource_mut::<UiRoutedEvents>().events =
        vec![key(UiKeyCode::End, UiModifiers::default())];
    app.update();
    assert_eq!(
        app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection(),
        before_cancel
    );
    app.world_mut()
        .resource_mut::<WidgetActionQueue>()
        .push(WidgetAction::new(target, WidgetActionKind::SetNumber(0.1)));
    app.update();
    assert_eq!(
        app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection(),
        before_cancel
    );

    app.world_mut().get_mut::<Slider>(target).unwrap().enabled = true;
    app.world_mut().get_mut::<Slider>(target).unwrap().read_only = true;
    app.world_mut()
        .resource_mut::<WidgetActionQueue>()
        .push(WidgetAction::new(target, WidgetActionKind::StepNumber(1)));
    app.update();
    assert_eq!(
        app.world()
            .get::<Slider>(target)
            .unwrap()
            .value_projection(),
        before_cancel
    );
}

#[test]
pub(super) fn slider_paint_uses_runtime_theme_and_disabled_semantic_tokens() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let rect = UiRect::new(0.0, 0.0, 260.0, 32.0);
    let target = app
        .world_mut()
        .spawn((
            UiNode,
            UiVisible(true),
            UiEnabled(true),
            UiFocusable,
            Label::new("Opacity"),
            Slider::new(0.4, 0.0, 1.0, 0.1).unwrap(),
            UiHitBox {
                window: Some(window),
                rect,
                clip: None,
                z_index: 1,
            },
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
    app.update();
    let handle_color = |world: &World| {
        world
            .resource::<DisplayList>()
            .widget_items()
            .iter()
            .find_map(|item| match item.primitive {
                Primitive::Ellipse { color, .. } => Some(color),
                _ => None,
            })
            .expect("slider paint includes a GPU ellipse handle")
    };
    let dark = handle_color(app.world());
    app.world_mut()
        .resource_mut::<Theme>()
        .switch(bbui_style::ThemeKind::Light);
    app.update();
    let light = handle_color(app.world());
    assert_ne!(dark, light, "theme switch invalidates slider handle paint");

    app.world_mut().get_mut::<Slider>(target).unwrap().enabled = false;
    app.update();
    let expected = app
        .world()
        .resource::<Theme>()
        .color(ThemeColorToken::ControlDisabledMark);
    assert_eq!(handle_color(app.world()), expected);
}

#[test]
pub(super) fn numeric_group_scrub_selects_compatible_rows_and_undoes_as_one_transaction() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let spawn_field = |world: &mut World, y: f32, field: NumericField| {
        world
            .spawn((
                UiNode,
                UiHitBox {
                    window: Some(window),
                    rect: UiRect::new(0.0, y, 100.0, 18.0),
                    clip: None,
                    z_index: 0,
                },
                UiLayoutResult {
                    window,
                    rect: UiRect::new(0.0, y, 100.0, 18.0),
                    clip: None,
                    z: 0,
                    content_size: [100.0, 18.0],
                    dpi_scale: 1.0,
                },
                field,
            ))
            .id()
    };
    let first = spawn_field(
        app.world_mut(),
        0.0,
        NumericField::new(0.3, Some(0.0), Some(1.0), 0.2, NumericFieldKind::Float).unwrap(),
    );
    let second = spawn_field(
        app.world_mut(),
        20.0,
        NumericField::new(10.2, Some(10.0), Some(10.6), 0.5, NumericFieldKind::Float).unwrap(),
    );
    let integer = spawn_field(app.world_mut(), 40.0, NumericField::integer(4));
    let mut other_unit = NumericField::float(2.0).unwrap();
    other_unit.unit = Some("m".into());
    let unit_field = spawn_field(app.world_mut(), 60.0, other_unit);
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![
        UiRoutedEvent::PointerDown {
            window,
            target: first,
            button: UiPointerButton::Primary,
            position: [8.0, 9.0],
        },
        UiRoutedEvent::PointerMoved {
            window,
            target: first,
            position: [8.0, 69.0],
            delta: [0.0, 60.0],
            dragging: true,
        },
    ];
    app.update();
    let scrub = app
        .world()
        .resource::<WidgetInteractionState>()
        .numeric_scrubs
        .get(&window)
        .expect("the vertical drag keeps a group selection active");
    assert_eq!(scrub.targets, [first, second]);
    let selected_surface = app
        .world()
        .resource::<Theme>()
        .color(ThemeColorToken::EditorActiveFieldSurface);
    assert!(
        app.world()
            .resource::<DisplayList>()
            .widget_items()
            .iter()
            .any(|item| matches!(item.primitive,
                Primitive::RoundedRect { rect, color, .. }
                    if rect.x == 0.0 && rect.y == 20.0 && color == selected_surface))
    );

    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![
        UiRoutedEvent::Key {
            window,
            target: first,
            key: UiKeyCode::Other(0),
            pressed: false,
            repeat: false,
            modifiers: UiModifiers {
                shift: true,
                ..UiModifiers::default()
            },
        },
        UiRoutedEvent::PointerMoved {
            window,
            target: first,
            position: [10.0, 69.0],
            delta: [2.0, 0.0],
            dragging: true,
        },
        UiRoutedEvent::Key {
            window,
            target: first,
            key: UiKeyCode::Other(0),
            pressed: false,
            repeat: false,
            modifiers: UiModifiers::default(),
        },
        UiRoutedEvent::PointerMoved {
            window,
            target: first,
            position: [12.0, 69.0],
            delta: [2.0, 0.0],
            dragging: true,
        },
        UiRoutedEvent::Key {
            window,
            target: first,
            key: UiKeyCode::Other(0),
            pressed: false,
            repeat: false,
            modifiers: UiModifiers {
                control: true,
                ..UiModifiers::default()
            },
        },
        UiRoutedEvent::PointerMoved {
            window,
            target: first,
            position: [12.0, 69.0],
            delta: [0.0, 0.0],
            dragging: true,
        },
        UiRoutedEvent::PointerUp {
            window,
            target: first,
            button: UiPointerButton::Primary,
            position: [12.0, 69.0],
            cancelled: false,
        },
    ];
    app.update();

    assert_eq!(
        app.world()
            .get::<NumericField>(first)
            .unwrap()
            .value_projection(),
        0.8
    );
    assert_eq!(
        app.world()
            .get::<NumericField>(second)
            .unwrap()
            .value_projection(),
        10.6
    );
    assert_eq!(
        app.world()
            .get::<NumericField>(integer)
            .unwrap()
            .value_projection(),
        4.0
    );
    assert_eq!(
        app.world()
            .get::<NumericField>(unit_field)
            .unwrap()
            .value_projection(),
        2.0
    );
    let changes = app
        .world()
        .resource::<WidgetEventQueue>()
        .0
        .iter()
        .find_map(|event| match event {
            WidgetEvent::NumericGroupCommitted { changes } => Some(changes),
            _ => None,
        })
        .expect("one group commit is emitted for the whole drag");
    assert_eq!(changes.len(), 2);
    assert!(changes.iter().any(|(entity, before, after)| {
        *entity == first
            && *before == bbui_core::NumericValue::Float(0.3)
            && *after == bbui_core::NumericValue::Float(0.8)
    }));
    assert!(changes.iter().any(|(entity, before, after)| {
        *entity == second
            && *before == bbui_core::NumericValue::Float(10.2)
            && *after == bbui_core::NumericValue::Float(10.6)
    }));
    assert_eq!(app.world().resource::<bbui_core::UiHistory>().undo_len(), 1);

    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Key {
        window,
        target: first,
        key: UiKeyCode::Z,
        pressed: true,
        repeat: false,
        modifiers: UiModifiers {
            control: true,
            ..UiModifiers::default()
        },
    }];
    app.update();
    assert_eq!(
        app.world()
            .get::<NumericField>(first)
            .unwrap()
            .value_projection(),
        0.3
    );
    assert_eq!(
        app.world()
            .get::<NumericField>(second)
            .unwrap()
            .value_projection(),
        10.2
    );
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Key {
        window,
        target: first,
        key: UiKeyCode::Y,
        pressed: true,
        repeat: false,
        modifiers: UiModifiers {
            control: true,
            ..UiModifiers::default()
        },
    }];
    app.update();
    assert_eq!(
        app.world()
            .get::<NumericField>(first)
            .unwrap()
            .value_projection(),
        0.8
    );
    assert_eq!(
        app.world()
            .get::<NumericField>(second)
            .unwrap()
            .value_projection(),
        10.6
    );
}

#[test]
pub(super) fn numeric_group_escape_restores_every_selected_value_and_ends_capture() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let window = app.world_mut().spawn_empty().id();
    let spawn_field = |world: &mut World, y: f32, value: f64| {
        world
            .spawn((
                UiNode,
                UiHitBox {
                    window: Some(window),
                    rect: UiRect::new(0.0, y, 100.0, 18.0),
                    clip: None,
                    z_index: 0,
                },
                NumericField::new(value, None, None, 1.0, NumericFieldKind::Float).unwrap(),
            ))
            .id()
    };
    let first = spawn_field(app.world_mut(), 0.0, 2.0);
    let second = spawn_field(app.world_mut(), 20.0, 8.0);
    app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![
        UiRoutedEvent::PointerDown {
            window,
            target: first,
            button: UiPointerButton::Primary,
            position: [8.0, 9.0],
        },
        UiRoutedEvent::PointerMoved {
            window,
            target: first,
            position: [8.0, 29.0],
            delta: [0.0, 20.0],
            dragging: true,
        },
        UiRoutedEvent::PointerMoved {
            window,
            target: first,
            position: [13.0, 29.0],
            delta: [5.0, 0.0],
            dragging: true,
        },
        UiRoutedEvent::Key {
            window,
            target: first,
            key: UiKeyCode::Escape,
            pressed: true,
            repeat: false,
            modifiers: UiModifiers::default(),
        },
        UiRoutedEvent::PointerUp {
            window,
            target: first,
            button: UiPointerButton::Primary,
            position: [13.0, 29.0],
            cancelled: false,
        },
    ];
    app.update();
    assert_eq!(
        app.world()
            .get::<NumericField>(first)
            .unwrap()
            .value_projection(),
        2.0
    );
    assert_eq!(
        app.world()
            .get::<NumericField>(second)
            .unwrap()
            .value_projection(),
        8.0
    );
    assert!(app.world().resource::<WidgetEventQueue>().0.iter().any(
        |event| matches!(event, WidgetEvent::NumericCancelled { target, restored }
                if *target == first && restored == &[bbui_core::NumericValue::Float(2.0), bbui_core::NumericValue::Float(8.0)])
    ));
    assert!(
        !app.world()
            .resource::<WidgetEventQueue>()
            .0
            .iter()
            .any(|event| matches!(event, WidgetEvent::NumericGroupCommitted { .. }))
    );
    let requests: Vec<_> = app
        .world_mut()
        .resource_mut::<CursorCaptureRequestQueue>()
        .drain()
        .collect();
    assert_eq!(requests.len(), 2);
    assert!(matches!(requests[0], CursorCaptureRequest::Begin { target, .. } if target == first));
    assert!(matches!(requests[1], CursorCaptureRequest::End { target, .. } if target == first));
    assert_eq!(app.world().resource::<bbui_core::UiHistory>().undo_len(), 0);
}

#[test]
fn filled_slider_centers_value_at_compact_and_tall_heights() {
    for (height, font_size) in [(20., 12.), (32., 16.), (46., 22.)] {
        let mut app = App::new();
        app.add_plugins(WidgetPlugin);
        app.world_mut().resource_mut::<Theme>().font_size = font_size;
        let window = app.world_mut().spawn_empty().id();
        let rect = UiRect::new(20., 30., 344., height);
        let entity = app
            .world_mut()
            .spawn((
                UiNode,
                UiVisible(true),
                UiEnabled(true),
                UiRole("filled-slider".into()),
                Slider::new(0.82, 0., 1., 0.01).unwrap(),
                UiLayoutResult {
                    window,
                    rect,
                    clip: None,
                    z: 1,
                    content_size: [rect.width, rect.height],
                    dpi_scale: 1.,
                },
            ))
            .id();
        app.update();
        let theme = app.world().resource::<Theme>().clone();
        let width = measured_text_width(app.world_mut(), entity, "0.820", &theme);
        let origin = app
            .world()
            .resource::<DisplayList>()
            .widget_items()
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::TextWrapped { text, origin, .. } if text == "0.820" => Some(*origin),
                _ => None,
            })
            .expect("filled slider value");
        assert_eq!(origin[0] + width * 0.5, rect.x + rect.width * 0.5);
        let center = origin[1] + font_size * theme.line_height * 0.5;
        assert!(
            (center - (rect.y + height * 0.5)).abs() < 1.,
            "{height}: {origin:?}"
        );
    }
}

#[test]
fn track_only_slider_has_a_centered_thumb_and_no_caption() {
    let mut app = App::new();
    app.add_plugins(WidgetPlugin);
    let world = app.world_mut();
    let window = world.spawn_empty().id();
    let rect = UiRect::new(20., 30., 180., 32.);
    let slider = crate::WidgetTree::new(
        crate::WidgetNode::slider_range("Gain", 50., 0., 100., 1.).track_only(),
    )
    .spawn(world, None)
    .unwrap();
    world.entity_mut(slider).insert(UiLayoutResult {
        window,
        rect,
        clip: None,
        z: 1,
        content_size: [rect.width, rect.height],
        dpi_scale: 1.,
    });
    app.update();
    let items = app.world().resource::<DisplayList>().widget_items();
    assert!(
        !items
            .iter()
            .any(|i| matches!(i.primitive, Primitive::TextWrapped { .. }))
    );
    assert!(
        items
            .iter()
            .any(|i| matches!(i.primitive,Primitive::Ellipse{rect:r,..}
        if (r.y+r.height*0.5-46.).abs()<0.01 && (r.x+r.width*0.5-110.).abs()<0.01))
    );
}
