//! Run with `cargo run -p bbui --example node_graph`.
//! Drag node headers to move nodes; drag output sockets to inputs to connect.
//! Drag an existing socket to reconnect it, Alt-drag across links to cut them,
//! and use middle-drag/wheel to pan and zoom. Ctrl+A, arrows, C, N, Delete,
//! Ctrl+Z, and Ctrl+Y edit the graph.

//! Pass `-- --colors` to open just the live material from the social preview.
#[path = "node_graph/material.rs"]
mod material;
use bbui::prelude::*;
use bbui::widgets::{
    NodeCategory, NodeGraphTypeRegistry, NodeSocket, NodeTypeDefinition, SocketId, SocketType,
    SocketTypeDefinition, WidgetEvent, WidgetEventQueue, WidgetNode, WidgetValue,
};
use bbui_layout::{Rect, UiEdges};
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::Rgba;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

fn sample_graph(registry: &NodeGraphTypeRegistry) -> Result<NodeGraph, String> {
    let (mut graph, base_color, mix) = material::graph(registry)?;
    let compact = std::env::args().any(|arg| arg == "--colors");
    // The preview uses the free space on the left for its wordmark.
    graph.pan = [if compact { -225. } else { -430. }, -18.];
    if compact {
        return Ok(graph);
    }
    let output = graph.add_node_with_category(
        "Material Output",
        [1350.0, 215.0],
        vec![NodeSocket::input("Surface", SocketType::Color)],
        NodeCategory::Output,
    );
    let bottom_ports = graph.add_defined_node(
        registry,
        "example:bottom_mix",
        "Bottom Mix",
        [993.0, 454.0],
        serde_json::json!({"clamp": true}),
    )?;
    if let Some(node) = graph.nodes.iter_mut().find(|node| node.id == bottom_ports) {
        node.size = [226.0, 154.0];
    }
    let preview = graph.add_node_with_category(
        "Preview",
        [1350.0, 466.0],
        vec![NodeSocket::input("Color", SocketType::Color)],
        NodeCategory::Output,
    );
    for (from, from_socket, to, to_socket) in [
        (mix, 3, output, 0),
        (base_color, 0, bottom_ports, 0),
        (bottom_ports, 1, preview, 0),
    ] {
        graph
            .create_link_with_registry(registry, from, from_socket, to, to_socket)
            .map_err(|error| format!("sample graph link: {error:?}"))?;
    }
    Ok(graph)
}

fn setup(world: &mut World) {
    material::theme(&mut world.resource_mut());
    {
        let mut registry = world.resource_mut::<NodeGraphTypeRegistry>();
        if let Err(error) = material::register(&mut registry) {
            eprintln!("material node types: {error}");
            return;
        }
        let tint = SocketType::custom("example:tint");
        if let Err(error) = registry.register(SocketTypeDefinition::new(
            "example:tint",
            Rgba::new(0.48, 0.72, 1.0, 1.0),
        )) {
            eprintln!("sample socket type: {error}");
            return;
        }
        registry.allow_conversion(SocketType::Color, tint.clone());
        registry.allow_conversion(tint.clone(), SocketType::Color);
        if let Err(error) = registry.register_node(
            NodeTypeDefinition::new(
                "example:bottom_mix",
                1,
                NodeCategory::Converter,
                vec![
                    NodeSocket::input("Color in", tint.clone())
                        .with_id(SocketId(1))
                        .bottom_left(),
                    NodeSocket::output("Color out", tint)
                        .with_id(SocketId(2))
                        .bottom_right(),
                    NodeSocket::input("Factor", SocketType::Float)
                        .with_id(SocketId(3))
                        .with_value(serde_json::json!(0.5)),
                ],
                |node| {
                    WidgetNode::column([
                        WidgetNode::label("Custom node body"),
                        WidgetNode::checkbox(
                            "Clamp",
                            node.data
                                .get("clamp")
                                .and_then(serde_json::Value::as_bool)
                                .unwrap_or(false),
                        ),
                    ])
                },
            )
            .with_event_handler(|_, event, node| {
                let WidgetEvent::ValueChanged {
                    after: WidgetValue::Bool(clamp),
                    ..
                } = event
                else {
                    return None;
                };
                let mut data = node.data.clone();
                data["clamp"] = (*clamp).into();
                Some(data)
            }),
        ) {
            eprintln!("sample node type: {error}");
            return;
        }
    }
    world.spawn(Camera2d);
    let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    else {
        eprintln!("NodeGraph example requires a primary window");
        return;
    };
    let background = world.resource::<Theme>().background;
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(24.0),
                gap: 8.0,
                ..default()
            },
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, 1280.0, 820.0), 1.0),
            UiPaint(Primitive::RoundedRect {
                rect: ClipRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                },
                radius: 0.0,
                color: background,
            }),
        ))
        .id();

    let Ok(sample_graph) = sample_graph(world.resource::<NodeGraphTypeRegistry>()) else {
        eprintln!("failed to build the sample node graph");
        return;
    };
    let tree = WidgetTree::new(WidgetNode::column([
        WidgetNode::label("NodeGraph · typed sockets · stable links"),
        WidgetNode::node_graph("Material graph", sample_graph).with_key("material-graph"),
        WidgetNode::label(
            "Drag headers to move · drag sockets to connect or reconnect · Alt-drag cuts links",
        ),
        WidgetNode::label(
            "Middle-drag pans · Ctrl-wheel zooms · Ctrl+A selects nodes · C collapses",
        ),
        WidgetNode::label(
            "N adds a node · arrows move selection · Delete removes · Ctrl+Z/Y undo/redo",
        ),
    ]));
    if let Err(error) = tree.spawn(world, Some(root)) {
        eprintln!("widget tree setup: {error:?}");
        return;
    }
    let Some(graph) = world
        .iter_entities()
        .find(|entity| {
            entity
                .get::<UiKey>()
                .is_some_and(|key| key.0 == "material-graph")
        })
        .map(|entity| entity.id())
    else {
        eprintln!("sample node graph control is missing");
        return;
    };
    let Some(mut layout) = world.get_mut::<UiLayoutNode>(graph) else {
        eprintln!("sample node graph layout is missing");
        return;
    };
    layout.size.width = UiLength::Px(1232.0);
    layout.size.height = UiLength::Px(660.0);
    layout.clip_contents = true;
}

fn log_widget_events(mut events: ResMut<WidgetEventQueue>) {
    for event in events.take() {
        info!("NodeGraph: {event:?}");
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI NodeGraph Editor".into(),
                resolution: WindowResolution::new(1280, 820),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            material::evaluate.after(bbui_core::UiSystems::Widgets),
        )
        .add_systems(
            Update,
            log_widget_events.after(bbui_core::UiSystems::Widgets),
        )
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui::widgets::{
        Checkbox, ColorRamp, HsvColorEditor, Slider, WidgetAction, WidgetActionKind as Action,
        WidgetActionQueue,
    };
    use bbui_layout::UiLayoutResult;
    use bevy::{asset::AssetPlugin, clipboard::ClipboardPlugin, input::InputPlugin};

    fn click(app: &mut App, window: Entity, entity: Entity, offset: f32, time: f64) {
        let rect = app.world().get::<UiLayoutResult>(entity).unwrap().rect;
        for pressed in [true, false] {
            app.world_mut()
                .resource_mut::<bbui_core::UiInputQueue>()
                .push(bbui_core::UiInputEvent::PointerButton {
                    window,
                    button: bbui_core::UiPointerButton::Primary,
                    pressed,
                    position: [rect.x + offset, rect.y + rect.height * 0.5],
                    time_seconds: time + if pressed { 0. } else { 0.1 },
                });
            app.update();
            tick(app);
        }
    }

    fn tick(app: &mut App) {
        for _ in 0..4 {
            app.update();
        }
    }
    fn control<T: Component>(world: &mut World) -> Entity {
        world
            .query_filtered::<Entity, With<T>>()
            .single(world)
            .unwrap()
    }
    fn edit(app: &mut App, target: Entity, action: Action) {
        app.world_mut()
            .resource_mut::<WidgetActionQueue>()
            .push(WidgetAction::new(target, action));
        tick(app);
    }
    fn result(app: &App, owner: Entity) -> serde_json::Value {
        app.world().get::<NodeGraph>(owner).unwrap().nodes[2].sockets[3]
            .value
            .clone()
            .unwrap()
    }
    #[test]
    fn material_edits_follow_mounted_controls_and_connections() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(AssetPlugin::default())
            .add_plugins(WindowPlugin {
                primary_window: None,
                ..default()
            })
            .add_plugins((ImagePlugin::default(), InputPlugin, ClipboardPlugin))
            .add_plugins(BbuiPlugin)
            .add_systems(
                Update,
                material::evaluate.after(bbui_core::UiSystems::Widgets),
            );
        let world = app.world_mut();
        material::theme(&mut world.resource_mut());
        material::register(&mut world.resource_mut()).unwrap();
        let (graph, base, _) = material::graph(world.resource()).unwrap();
        let window = world.spawn(Window::default()).id();
        let owner = WidgetTree::new(
            WidgetNode::node_graph("", graph)
                .with_width(UiLength::Px(1280.))
                .with_height(UiLength::Px(680.)),
        )
        .spawn(world, None)
        .unwrap();
        world.entity_mut(owner).insert(UiLayoutRoot::new(
            window,
            Rect::new(0., 0., 1280., 680.),
            1.,
        ));
        tick(&mut app);
        let hsv = control::<HsvColorEditor>(app.world_mut());
        let start = app.world().get::<UiLayoutResult>(hsv).unwrap().rect;
        let old = result(&app, owner);
        edit(&mut app, hsv, Action::HsvColorSetHex("#FF0000FF".into()));
        let red = result(&app, owner);
        assert_ne!(old, red);
        let ramp = control::<ColorRamp>(app.world_mut());
        edit(
            &mut app,
            ramp,
            Action::ColorRampSetChannel {
                channel: bbui::widgets::ColorChannel::Green,
                value: 0.9,
            },
        );
        let green = result(&app, owner);
        assert_ne!(red, green);
        let swap = control::<Checkbox>(app.world_mut());
        click(&mut app, window, swap, 9., 1.);
        assert_ne!(green, result(&app, owner));
        let factor = app
            .world_mut()
            .query::<(Entity, &Slider, &UiLayoutResult)>()
            .iter(app.world())
            .max_by_key(|(_, _, l)| l.rect.x as i32)
            .unwrap()
            .0;
        click(&mut app, window, factor, 1., 2.);
        assert_eq!(result(&app, owner), serde_json::json!([1., 0., 0., 1.]));
        app.world_mut()
            .get_mut::<NodeGraph>(owner)
            .unwrap()
            .pan_by([25., 10.]);
        tick(&mut app);
        assert_eq!(
            app.world().get::<UiLayoutResult>(hsv).unwrap().rect.x,
            start.x + 25.
        );
        {
            let mut graph = app.world_mut().get_mut::<NodeGraph>(owner).unwrap();
            graph.select(base, false);
            graph.toggle_selected_collapsed();
        }
        tick(&mut app);
        assert!(app.world().get::<HsvColorEditor>(hsv).is_none());
        app.world_mut()
            .get_mut::<NodeGraph>(owner)
            .unwrap()
            .toggle_selected_collapsed();
        tick(&mut app);
        let restored = control::<HsvColorEditor>(app.world_mut());
        assert_eq!(
            app.world().get::<HsvColorEditor>(restored).unwrap().hex(),
            "#FF0000FF"
        );
        let mut graph = app.world_mut().get_mut::<NodeGraph>(owner).unwrap();
        let link = graph.links[0].id;
        graph.remove_link(link);
        tick(&mut app);
        assert_eq!(result(&app, owner), serde_json::json!([0., 0., 0., 1.]));
    }
}
