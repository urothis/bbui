//! Shared material nodes for the interactive editor and its offscreen capture.
use bbui::widgets::{
    ColorRamp, HsvColorEditor, NodeCategory, NodeGraph, NodeGraphTypeRegistry, NodeId, NodeModel,
    NodeSocket, NodeTypeDefinition, SocketEditorDefinition, SocketId, SocketType, WidgetEvent,
    WidgetNode as N, WidgetValue,
};
use bbui_layout::UiLength::{Fill, Px};
use bbui_style::{Rgba, Theme};
use bevy::prelude::{Changed, Query};
use serde_json::{Value, json};

const BASE: &str = "example:base_color";
const RAMP: &str = "example:color_ramp";
const MIX: &str = "example:mix_color";

fn editor(node: &NodeModel) -> HsvColorEditor {
    node.data
        .as_str()
        .and_then(|s| HsvColorEditor::from_json(s).ok())
        .unwrap_or_default()
}
fn gradient(node: &NodeModel) -> ColorRamp {
    node.data
        .as_str()
        .and_then(|s| ColorRamp::from_json(s).ok())
        .unwrap_or_default()
}

pub fn register(registry: &mut NodeGraphTypeRegistry) -> Result<(), String> {
    // These material inputs are unit factors. Keep BBUI's float decoder
    // and expose the bounded range with a slider.
    let float = registry
        .editor(&SocketType::Float)
        .cloned()
        .ok_or("Missing float editor")?;
    registry.register_editor(
        SocketType::Float,
        SocketEditorDefinition::new(
            |s| {
                N::row([
                    N::label(&s.name).with_width(Px(46.)).with_height(Px(21.)),
                    N::slider_range(
                        "",
                        s.value.as_ref().and_then(Value::as_f64).unwrap_or_default(),
                        0.,
                        1.,
                        0.01,
                    )
                    .with_role("filled-slider")
                    .with_height(Px(21.))
                    .with_width(Fill(1.)),
                ])
                .with_gap(4.)
                .with_height(Px(21.))
                .with_width(Fill(1.))
                .with_padding(bbui_layout::UiEdges {
                    right: if s.id == SocketId(1) { 50. } else { 0. },
                    ..Default::default()
                })
            },
            move |world, event| float.read(world, event),
        ),
    );
    registry.register_node(
        NodeTypeDefinition::new(
            BASE,
            1,
            NodeCategory::Texture,
            vec![NodeSocket::output("Color", SocketType::Color).with_id(SocketId(1))],
            |node| {
                let hsv = editor(node);
                N::hsv_color("HSV", hsv.color())
            },
        )
        .with_event_handler(|_, event, _| match event {
            WidgetEvent::HsvColorCommitted { after, .. } => Some(Value::String(after.clone())),
            _ => None,
        }),
    )?;
    registry.register_node(
        NodeTypeDefinition::new(
            RAMP,
            1,
            NodeCategory::Color,
            vec![
                NodeSocket::input("Factor", SocketType::Float)
                    .with_id(SocketId(1))
                    .with_value(json!(0.47)),
                NodeSocket::output("Color", SocketType::Color).with_id(SocketId(2)),
            ],
            |node| N::color_ramp("Stops", gradient(node)),
        )
        .with_event_handler(|_, event, _| match event {
            WidgetEvent::ColorRampCommitted { after, .. } => Some(Value::String(after.clone())),
            _ => None,
        }),
    )?;
    registry.register_node(
        NodeTypeDefinition::new(
            MIX,
            1,
            NodeCategory::Converter,
            vec![
                NodeSocket::input("A", SocketType::Color).with_id(SocketId(1)),
                NodeSocket::input("B", SocketType::Color).with_id(SocketId(2)),
                NodeSocket::input("Factor", SocketType::Float)
                    .with_id(SocketId(3))
                    .with_value(json!(0.68)),
                NodeSocket::output("Color", SocketType::Color).with_id(SocketId(4)),
            ],
            |node| {
                let [r, g, b, a] = node
                    .sockets
                    .iter()
                    .find(|s| s.id == SocketId(4))
                    .and_then(|s| serde_json::from_value::<[f32; 4]>(s.value.clone()?).ok())
                    .unwrap_or([0., 0., 0., 1.]);
                let color = Rgba(r, g, b, a);
                N::column([
                    N::checkbox("Swap inputs", node.data["swap"] == true),
                    N::column([])
                        .with_rect_fill(color, 5.)
                        .with_width(Fill(1.))
                        .with_height(Px(55.)),
                    N::label(format!(
                        "#{:02X}{:02X}{:02X}",
                        (r * 255.).round() as u8,
                        (g * 255.).round() as u8,
                        (b * 255.).round() as u8
                    )),
                ])
                .with_gap(8.)
            },
        )
        .with_event_handler(|_, event, _| match event {
            WidgetEvent::ValueChanged {
                after: WidgetValue::Bool(swap),
                ..
            } => Some(json!({"swap":swap})),
            _ => None,
        }),
    )
}

fn factor(node: &NodeModel, id: u64) -> f32 {
    node.sockets
        .iter()
        .find(|s| s.id == SocketId(id))
        .and_then(|s| s.value.as_ref()?.as_f64())
        .unwrap_or(0.) as f32
}

// Follow links by socket identity so disconnecting or swapping a cable changes the result.
fn output(graph: &NodeGraph, node: &NodeModel) -> Rgba {
    let input = |socket: u64| {
        let link = graph
            .links
            .iter()
            .find(|l| l.to_node == node.id && l.to_socket_id == SocketId(socket))?;
        let source = graph.nodes.iter().find(|s| s.id == link.from_node)?;
        match source.type_id.as_deref()? {
            BASE => Some(editor(source).color()),
            RAMP => Some(gradient(source).sample(factor(source, 1))),
            _ => None,
        }
    };
    let black = Rgba(0., 0., 0., 1.);
    let (mut a, mut b) = (input(1).unwrap_or(black), input(2).unwrap_or(black));
    if node.data["swap"] == true {
        std::mem::swap(&mut a, &mut b);
    }
    a.mix(b, factor(node, 3))
}

pub fn evaluate(mut graphs: Query<&mut NodeGraph, Changed<NodeGraph>>) {
    for mut graph in &mut graphs {
        for i in 0..graph.nodes.len() {
            let node = &graph.nodes[i];
            if node.type_id.as_deref() != Some(MIX) {
                continue;
            }
            let Rgba(r, g, b, a) = output(&graph, node);
            let value = json!([r, g, b, a]);
            if let Some(index) = node.sockets.iter().position(|s| s.id == SocketId(4))
                && node.sockets[index].value.as_ref() != Some(&value)
            {
                graph.nodes[i].sockets[index].value = Some(value);
            }
        }
    }
}

pub fn graph(registry: &NodeGraphTypeRegistry) -> Result<(NodeGraph, NodeId, NodeId), String> {
    let mut graph = NodeGraph::default();
    let hsv = HsvColorEditor::from_rgba(Rgba(0.19, 0.81, 0.73, 1.))?;
    let mut ramp = ColorRamp::default();
    ramp.set_color(1, Rgba(1., 0.54, 0.07, 1.));
    ramp.set_color(2, Rgba(0.34, 0.16, 1., 1.));
    ramp.add_stop(0.47, Rgba(1., 0.13, 0.49, 1.));
    let base = graph.add_defined_node(
        registry,
        BASE,
        "Base Color",
        [462., 38.],
        Value::String(hsv.to_json().map_err(|e| e.to_string())?),
    )?;
    let color = graph.add_defined_node(
        registry,
        RAMP,
        "Color Ramp",
        [462., 343.],
        Value::String(ramp.to_json().map_err(|e| e.to_string())?),
    )?;
    let mix = graph.add_defined_node(
        registry,
        MIX,
        "Mix Color",
        [993., 195.],
        json!({"swap":true}),
    )?;
    for (node, size) in graph
        .nodes
        .iter_mut()
        .zip([[461., 295.], [461., 262.], [226., 250.]])
    {
        node.size = size;
    }
    for (source, port, input) in [(base, 0, 0), (color, 1, 1)] {
        graph
            .create_link_with_registry(registry, source, port, mix, input)
            .map_err(|e| format!("{e:?}"))?;
    }
    Ok((graph, base, mix))
}

pub fn theme(theme: &mut Theme) {
    theme.text = Rgba(0.96, 0.97, 1., 1.);
    theme.text_muted = Rgba(0.73, 0.76, 0.81, 1.);
    theme.surface = Rgba(0.17, 0.18, 0.21, 1.);
    theme.background = Rgba(0.072, 0.078, 0.095, 1.);
    theme.accent = Rgba(0.38, 0.57, 0.94, 1.);
    theme.font_size = 12.;
    let hsv = &mut theme.spacing.hsv;
    hsv.value_label_y = 22.;
    hsv.alpha_label_y = 57.;
    hsv.wheel_center_y = 118.;
    hsv.wheel_outer_radius = 78.;
    hsv.wheel_inner_radius = 62.;
}
