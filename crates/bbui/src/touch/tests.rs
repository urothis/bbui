use super::*;
use bbui_core::{UiFocusable, UiNode, UiRect};
use std::time::Duration;

fn pane(world: &mut World, w: Entity, content_size: [f32; 2]) -> Entity {
    let rect = UiRect::new(0., 0., 100., 100.);
    world
        .spawn((
            UiNode,
            UiScroll::default(),
            UiHitBox {
                window: Some(w),
                rect,
                clip: None,
                z_index: 0,
            },
            UiLayoutResult {
                window: w,
                rect,
                content_size,
                z: 0,
                clip: None,
                dpi_scale: 1.,
            },
        ))
        .id()
}
#[test]
fn decay_integrates_the_same_distance_at_different_refresh_rates() {
    for hz in [30, 60, 90, 120, 144] {
        let mut v = 1800.;
        let distance: f32 = (0..hz).map(|_| step(&mut v, 1. / hz as f32, 4.2)).sum();
        assert!((distance - 1800. * (1. - (-4.2_f32).exp()) / 4.2).abs() < 0.002);
    }
}
#[test]
fn nested_pan_transfers_only_the_unconsumed_part() {
    let mut world = World::new();
    let w = world.spawn_empty().id();
    let outer = pane(&mut world, w, [300., 500.]);
    let inner = pane(&mut world, w, [100., 150.]);
    bbui_core::set_parent(&mut world, inner, outer).unwrap();
    assert_eq!(scroll_ancestor(&world, inner, Some(0)), Some(outer));
    assert!(pan(&mut world, inner, 1, 84.));
    assert_eq!(world.get::<UiScroll>(inner).unwrap().offset, [0., 50.]);
    assert_eq!(world.get::<UiScroll>(outer).unwrap().offset, [0., 34.]);
    assert!(pan(&mut world, inner, 1, -100.));
    assert!(!pan(&mut world, inner, 1, -1.));
}
fn fixture() -> (App, Entity, Entity) {
    let mut app = App::new();
    app.add_plugins(bbui_core::CorePlugin)
        .init_resource::<Time>()
        .init_resource::<TouchBridgeState>()
        .add_message::<TouchInput>()
        .add_systems(Update, bridge_touch.before(bbui_core::process_ui_input));
    let w = app.world_mut().spawn_empty().id();
    let e = pane(app.world_mut(), w, [900., 1000.]);
    (app, w, e)
}
fn frame(app: &mut App, w: Entity, event: Option<(TouchPhase, f32, f32)>, ms: u64) {
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(Duration::from_millis(ms));
    if let Some((phase, x, y)) = event {
        app.world_mut().write_message(TouchInput {
            phase,
            position: Vec2::new(x, y),
            window: w,
            id: 1,
            force: None,
        });
    }
    app.update();
}
fn offset(app: &App, e: Entity) -> [f32; 2] {
    app.world().get::<UiScroll>(e).unwrap().offset
}
#[test]
fn swipe_locks_axis_coasts_and_stops_on_next_touch() {
    let (mut app, w, e) = fixture();
    frame(&mut app, w, Some((TouchPhase::Started, 90., 70.)), 16);
    frame(&mut app, w, Some((TouchPhase::Moved, 45., 55.)), 30);
    frame(&mut app, w, Some((TouchPhase::Ended, 45., 55.)), 16);
    assert_eq!(offset(&app, e), [45., 0.]);
    frame(&mut app, w, None, 16);
    let coast = offset(&app, e);
    assert!(coast[0] > 45. && coast[1] == 0.);
    frame(&mut app, w, Some((TouchPhase::Started, 10., 80.)), 16);
    frame(&mut app, w, None, 33);
    assert_eq!(offset(&app, e), coast);
    assert_eq!(app.world().resource::<UiScrollMetrics>().frames, 2);
}
#[test]
fn release_guards_do_not_coast() {
    for case in 0..5 {
        let (mut app, w, e) = fixture();
        match case {
            0 => app.insert_resource(bbui_style::UiReducedMotion(true)),
            1 => {
                app.world_mut().entity_mut(e).insert(UiScrollPhysics {
                    momentum: false,
                    ..default()
                });
                &mut app
            }
            _ => &mut app,
        };
        frame(&mut app, w, Some((TouchPhase::Started, 50., 90.)), 16);
        frame(
            &mut app,
            w,
            Some((TouchPhase::Moved, 50., 60.)),
            if case == 4 { 600 } else { 16 },
        );
        frame(
            &mut app,
            w,
            Some((
                if case == 2 {
                    TouchPhase::Canceled
                } else {
                    TouchPhase::Ended
                },
                50.,
                60.,
            )),
            if case == 3 { 170 } else { 16 },
        );
        frame(&mut app, w, None, 32);
        assert_eq!(offset(&app, e), [0., 30.], "case {case}");
    }
}
#[test]
fn finger_padding_respects_clipping_and_vertical_drag_does_not_press_slider() {
    let (mut app, w, e) = fixture();
    let slider = app
        .world_mut()
        .spawn((
            UiNode,
            UiFocusable,
            Slider::new(0., 0., 10., 1.).unwrap(),
            UiHitBox {
                window: Some(w),
                rect: UiRect::new(10., 50., 80., 20.),
                clip: None,
                z_index: 1,
            },
        ))
        .id();
    bbui_core::set_parent(app.world_mut(), slider, e).unwrap();
    assert_eq!(
        target(app.world_mut(), w, Vec2::new(50., 46.), 44.).0,
        Some(slider)
    );
    app.world_mut().get_mut::<UiHitBox>(slider).unwrap().clip =
        Some(UiRect::new(0., 55., 100., 45.));
    assert_eq!(
        target(app.world_mut(), w, Vec2::new(50., 46.), 44.).0,
        Some(e)
    );
    for (phase, y) in [
        (TouchPhase::Started, 62.),
        (TouchPhase::Moved, 24.),
        (TouchPhase::Ended, 24.),
    ] {
        frame(&mut app, w, Some((phase, 50., y)), 20);
        assert!(
            !app.world()
                .resource::<bbui_core::UiRoutedEvents>()
                .events
                .iter()
                .any(|ev| matches!(
                    ev,
                    bbui_core::UiRoutedEvent::Click { .. }
                        | bbui_core::UiRoutedEvent::PointerDown { .. }
                ))
        );
    }
    assert_eq!(offset(&app, e), [0., 38.]);
}

#[test]
fn sustained_fling_translates_settled_layout_and_stops_at_boundary() {
    use bbui_layout::{LayoutPlugin, UiLayoutNode, UiLayoutRoot, UiLength};
    let mut app = App::new();
    app.add_plugins((bbui_core::CorePlugin, LayoutPlugin))
        .init_resource::<Time>()
        .init_resource::<TouchBridgeState>()
        .add_message::<TouchInput>()
        .add_systems(
            Update,
            bridge_touch
                .in_set(bbui_core::UiSystems::Input)
                .before(bbui_core::process_ui_input),
        );
    let w = app.world_mut().spawn_empty().id();
    let pane = app
        .world_mut()
        .spawn((
            UiNode,
            UiScroll::default(),
            UiLayoutNode::column(0.),
            UiLayoutRoot::new(w, UiRect::new(0., 0., 300., 400.), 1.),
        ))
        .id();
    for _ in 0..24 {
        let row = app
            .world_mut()
            .spawn((
                UiNode,
                UiLayoutNode::leaf(UiLength::Px(300.), UiLength::Px(40.)),
            ))
            .id();
        bbui_core::set_parent(app.world_mut(), row, pane).unwrap();
    }
    frame(&mut app, w, None, 16);
    frame(&mut app, w, Some((TouchPhase::Started, 60., 380.)), 16);
    frame(&mut app, w, Some((TouchPhase::Moved, 60., 100.)), 32);
    frame(&mut app, w, Some((TouchPhase::Ended, 60., 100.)), 16);
    for _ in 0..30 {
        frame(&mut app, w, None, 16);
    }
    let stats = app.world().resource::<UiScrollMetrics>();
    eprintln!("24 rows at 16 ms dispatch intervals: {stats:?}");
    assert!(stats.frames >= 4);
    assert_eq!(stats.full_layout_frames, 0);
    assert!(stats.translated_nodes >= 24);
    assert_eq!(offset(&app, pane), [0., 560.]);
    assert!(app.world().resource::<TouchBridgeState>().flings.is_empty());
}
