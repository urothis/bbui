use super::*;
use bbui_core::{UiHitBox, UiInputEvent, UiInputQueue, UiNode, UiPointerButton, UiRect};
use bevy::input::{ButtonState, mouse::MouseScrollUnit, touch::TouchPhase};

#[test]
fn scene_input_stays_inside_active_tab() {
    let mut app = App::new();
    app.add_message::<MouseButtonInput>()
        .add_message::<MouseWheel>()
        .init_resource::<UiFocus>()
        .init_resource::<ModalDialogs>()
        .init_resource::<MouseScrollPixelsPerLine>()
        .init_resource::<SceneOrbit>()
        .add_systems(Update, (scene_input, sync_scene_activity).chain());
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let rect = Rect::new(100.0, 100.0, 400.0, 300.0);
    let surface = app
        .world_mut()
        .spawn((
            UiKey(SCENE_KEY.into()),
            UiLayoutResult {
                window,
                rect,
                clip: None,
                z: 0,
                content_size: [rect.width, rect.height],
                dpi_scale: 1.0,
            },
        ))
        .id();
    let camera = app
        .world_mut()
        .spawn((DockedSceneCamera, Camera::default(), Transform::default()))
        .id();
    let workspace = Workspace::new(WorkspaceLayout::new(DockNode::Tabs(TabGroup::new(
        "scene-tabs",
        vec!["scene".into(), "notes".into()],
    ))))
    .unwrap();
    app.insert_resource(workspace);

    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(200.0, 200.0)));
    app.world_mut()
        .resource_mut::<UiFocus>()
        .state_mut(window)
        .hovered = Some(surface);
    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Right,
        state: ButtonState::Pressed,
        window,
    });
    app.update();
    assert_eq!(
        app.world().resource::<SceneOrbit>().drag,
        Some(MouseButton::Right)
    );
    let yaw = app.world().resource::<SceneOrbit>().yaw;
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::ZERO));
    app.update();
    assert_eq!(app.world().resource::<SceneOrbit>().drag, None);
    assert_eq!(app.world().resource::<SceneOrbit>().yaw, yaw);

    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Right,
        state: ButtonState::Released,
        window,
    });
    app.world_mut()
        .resource_mut::<Workspace>()
        .apply(WorkspaceOperation::Select {
            group: "scene-tabs".into(),
            pane: "notes".into(),
        })
        .unwrap();
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(200.0, 200.0)));
    let distance = app.world().resource::<SceneOrbit>().distance;
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y: 1.0,
        window,
        phase: TouchPhase::Moved,
    });
    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Right,
        state: ButtonState::Pressed,
        window,
    });
    app.update();
    assert!(!app.world().get::<Camera>(camera).unwrap().is_active);
    assert_eq!(app.world().resource::<SceneOrbit>().distance, distance);
    assert_eq!(app.world().resource::<SceneOrbit>().drag, None);

    app.world_mut()
        .resource_mut::<Workspace>()
        .apply(WorkspaceOperation::Select {
            group: "scene-tabs".into(),
            pane: "scene".into(),
        })
        .unwrap();
    app.update();
    assert!(app.world().get::<Camera>(camera).unwrap().is_active);
}

#[test]
fn scene_zoom_normalizes_pixel_and_line_scroll() {
    let mut app = App::new();
    app.add_plugins(bbui_core::CorePlugin);
    app.add_message::<MouseButtonInput>()
        .add_message::<MouseWheel>()
        .init_resource::<ModalDialogs>()
        .init_resource::<MouseScrollPixelsPerLine>()
        .init_resource::<SceneOrbit>()
        .add_systems(
            Update,
            scene_input
                .after(UiSystems::Input)
                .before(UiSystems::Widgets),
        );
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let surface = app
        .world_mut()
        .spawn((
            UiNode,
            UiKey(SCENE_KEY.into()),
            UiHitBox {
                window: Some(window),
                rect: UiRect::new(0.0, 0.0, 400.0, 300.0),
                clip: None,
                z_index: 0,
            },
            UiLayoutResult {
                window,
                rect: Rect::new(0.0, 0.0, 400.0, 300.0),
                clip: None,
                z: 0,
                content_size: [400.0, 300.0],
                dpi_scale: 1.0,
            },
        ))
        .id();
    app.world_mut()
        .spawn((DockedSceneCamera, Transform::default()));
    app.insert_resource(
        Workspace::new(WorkspaceLayout::new(DockNode::Tabs(TabGroup::new(
            "scene-tabs",
            vec!["scene".into()],
        ))))
        .unwrap(),
    );
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(200.0, 150.0)));
    app.world_mut()
        .resource_mut::<UiInputQueue>()
        .push(UiInputEvent::PointerMove {
            window,
            position: [200.0, 150.0],
            time_seconds: 0.0,
        });

    let initial_distance = app.world().resource::<SceneOrbit>().distance;
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y: 1.0,
        window,
        phase: TouchPhase::Moved,
    });
    app.update();
    let line_distance = app.world().resource::<SceneOrbit>().distance;
    assert_eq!(
        app.world()
            .resource::<UiFocus>()
            .state(window)
            .unwrap()
            .hovered,
        Some(surface)
    );

    app.world_mut().resource_mut::<SceneOrbit>().distance = initial_distance;
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Pixel,
        x: 0.0,
        y: 100.0,
        window,
        phase: TouchPhase::Moved,
    });
    app.update();
    assert_eq!(app.world().resource::<SceneOrbit>().distance, line_distance);

    app.world_mut()
        .resource_mut::<UiInputQueue>()
        .push(UiInputEvent::PointerButton {
            window,
            button: UiPointerButton::Secondary,
            pressed: true,
            position: [200.0, 150.0],
            time_seconds: 1.0,
        });
    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Right,
        state: ButtonState::Pressed,
        window,
    });
    app.update();
    assert_eq!(
        app.world()
            .resource::<UiFocus>()
            .state(window)
            .unwrap()
            .captured,
        Some(surface)
    );
    assert_eq!(
        app.world().resource::<SceneOrbit>().drag,
        Some(MouseButton::Right)
    );

    app.world_mut()
        .resource_mut::<UiInputQueue>()
        .push(UiInputEvent::PointerButton {
            window,
            button: UiPointerButton::Secondary,
            pressed: false,
            position: [200.0, 150.0],
            time_seconds: 2.0,
        });
    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Right,
        state: ButtonState::Released,
        window,
    });
    app.update();

    let overlay = app
        .world_mut()
        .spawn((
            UiNode,
            UiHitBox {
                window: Some(window),
                rect: UiRect::new(100.0, 100.0, 200.0, 100.0),
                clip: None,
                z_index: 10,
            },
        ))
        .id();
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y: 1.0,
        window,
        phase: TouchPhase::Moved,
    });
    app.update();
    assert_eq!(
        app.world()
            .resource::<UiFocus>()
            .state(window)
            .unwrap()
            .hovered,
        Some(overlay)
    );
    assert_eq!(
        app.world().resource::<SceneOrbit>().distance,
        line_distance,
        "an overlay above the viewport must receive the scroll"
    );
}

#[test]
fn modal_blocks_scene_orbit_and_zoom_even_when_surface_is_hovered() {
    let mut app = App::new();
    app.add_message::<MouseButtonInput>()
        .add_message::<MouseWheel>()
        .init_resource::<UiFocus>()
        .init_resource::<bbui_core::UiDirty>()
        .init_resource::<ModalDialogs>()
        .init_resource::<MouseScrollPixelsPerLine>()
        .init_resource::<SceneOrbit>()
        .add_systems(Update, scene_input);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let rect = Rect::new(0.0, 0.0, 400.0, 300.0);
    let surface = app
        .world_mut()
        .spawn((
            UiKey(SCENE_KEY.into()),
            UiLayoutResult {
                window,
                rect,
                clip: None,
                z: 0,
                content_size: [rect.width, rect.height],
                dpi_scale: 1.0,
            },
        ))
        .id();
    app.world_mut()
        .spawn((DockedSceneCamera, Transform::default()));
    app.insert_resource(
        Workspace::new(WorkspaceLayout::new(DockNode::Tabs(TabGroup::new(
            "scene-tabs",
            vec!["scene".into()],
        ))))
        .unwrap(),
    );
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .set_cursor_position(Some(Vec2::new(200.0, 150.0)));
    app.world_mut()
        .resource_mut::<UiFocus>()
        .state_mut(window)
        .hovered = Some(surface);
    ModalDialog::new(
        "Settings",
        "Scene settings",
        vec![ModalAction::new("done", "Done")],
    )
    .show(app.world_mut(), window)
    .unwrap();
    assert!(app.world().resource::<ModalDialogs>().is_open(window));

    let initial = app.world().resource::<SceneOrbit>().distance;
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y: 1.0,
        window,
        phase: TouchPhase::Moved,
    });
    app.world_mut().write_message(MouseButtonInput {
        button: MouseButton::Right,
        state: ButtonState::Pressed,
        window,
    });
    app.update();
    let orbit = app.world().resource::<SceneOrbit>();
    assert_eq!(orbit.distance, initial);
    assert_eq!(orbit.drag, None);
}
