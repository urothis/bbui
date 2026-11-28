use super::*;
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
    app.world_mut().spawn((
        UiKey(SCENE_KEY.into()),
        UiLayoutResult {
            window,
            rect,
            clip: None,
            z: 0,
            content_size: [rect.width, rect.height],
            dpi_scale: 1.0,
        },
    ));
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
    app.add_message::<MouseButtonInput>()
        .add_message::<MouseWheel>()
        .init_resource::<UiFocus>()
        .init_resource::<ModalDialogs>()
        .init_resource::<MouseScrollPixelsPerLine>()
        .init_resource::<SceneOrbit>()
        .add_systems(Update, scene_input);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    app.world_mut().spawn((
        UiKey(SCENE_KEY.into()),
        UiLayoutResult {
            window,
            rect: Rect::new(0.0, 0.0, 400.0, 300.0),
            clip: None,
            z: 0,
            content_size: [400.0, 300.0],
            dpi_scale: 1.0,
        },
    ));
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
}
