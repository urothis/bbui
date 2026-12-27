use bbui_core::{CorePlugin, UiKey, UiNode};
use bbui_eva::{
    EvaPreset, EvaTheme,
    flow::{
        EvaLogicFlow, FlowCell, FlowCellAccessibility, FlowCellControl, FlowEndpoint, FlowGraph,
        FlowIntrusion, FlowIntrusionOptions, FlowLink, FlowListing, FlowNode, FlowPort, FlowStack,
    },
};
use bbui_layout::{LayoutPlugin, Rect, UiLayoutNode, UiLayoutRoot};
use bbui_style::{StylePlugin, ThemeKind};
use bbui_text::TextPlugin;
use bbui_widgets::{WidgetNode, WidgetPlugin, WidgetTree};
use bevy::{
    a11y::AccessibilityNode,
    app::App,
    asset::AssetPlugin,
    clipboard::ClipboardPlugin,
    ecs::entity::Entity,
    input::InputPlugin,
    prelude::{ImagePlugin, MinimalPlugins, Window},
    time::Time,
    window::WindowPlugin,
};
use criterion::Criterion;
use std::{hint::black_box, sync::Arc};

fn build_graph(node_count: usize) -> Option<Arc<FlowGraph>> {
    let nodes = (0..node_count)
        .map(|n| {
            FlowNode::Stack(FlowStack::new(
                format!("n{n}"),
                format!("SYS-{n}"),
                [n as f32 * 200.0 - 400.0, n as f32 * 10.0],
                (0..8)
                    .map(|r| FlowCell::new(format!("c{n}-{r}"), format!("op-{r}")))
                    .collect(),
            ))
        })
        .collect();
    let links = (0..node_count.saturating_sub(1))
        .map(|n| {
            FlowLink::new(
                format!("l{n}"),
                FlowEndpoint::new(format!("n{n}"), format!("c{n}-7")),
                FlowEndpoint::new(format!("n{}", n + 1), format!("c{}-0", n + 1)),
            )
        })
        .collect();
    FlowGraph::new(nodes, links).ok().map(Arc::new)
}
fn build_mixed_graph() -> Option<Arc<FlowGraph>> {
    let base = build_graph(5)?;
    let mut nodes = base.nodes().to_vec();
    let mut listing = FlowListing::generated("n4", "CODE", [400.0, 40.0], 42, 64);
    listing.ports = vec![FlowPort {
        id: "c4-0".into(),
        at: 0,
    }];
    nodes[4] = FlowNode::Listing(listing);
    FlowGraph::new(nodes, base.links().to_vec())
        .ok()
        .map(Arc::new)
}
fn flow(graph: Arc<FlowGraph>) -> EvaLogicFlow {
    EvaLogicFlow::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark), graph)
}
fn scene(count: usize, graph: Arc<FlowGraph>) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        CorePlugin,
        StylePlugin,
        LayoutPlugin,
        TextPlugin,
        WidgetPlugin,
    ));
    app.add_plugins(bbui_eva::EvaPlugin);
    app.world_mut().remove_resource::<FlowCellAccessibility>();
    app.insert_resource(Time::<()>::default());
    let window = app.world_mut().spawn_empty().id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, 1000.0, count as f32 * 570.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let nodes = (0..count).map(|index| {
        flow(graph.clone())
            .view()
            .with_key(format!("flow:{index}"))
            .with_height(bbui_layout::UiLength::Px(560.0))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    app.update();
    let key = format!("flow:{}", count / 2);
    let changed = app.world().iter_entities().find_map(|entry| {
        entry
            .get::<UiKey>()
            .is_some_and(|candidate| candidate.0 == key)
            .then_some(entry.id())
    });
    assert!(
        changed.is_some(),
        "bench scene must include the target flow"
    );
    (app, changed.unwrap_or(root))
}

fn full_plugin_scene(count: usize, graph: Arc<FlowGraph>, accessible: bool) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(AssetPlugin::default())
        .add_plugins(WindowPlugin {
            primary_window: None,
            ..Default::default()
        })
        .add_plugins((ImagePlugin::default(), InputPlugin, ClipboardPlugin))
        .add_plugins(bbui::BbuiPlugin)
        .add_plugins(bbui_eva::EvaPlugin);
    if !accessible {
        app.world_mut().remove_resource::<FlowCellAccessibility>();
    }
    let window = app.world_mut().spawn(Window::default()).id();
    let root = app
        .world_mut()
        .spawn((
            UiNode,
            UiLayoutRoot::new(
                window,
                Rect::new(0.0, 0.0, 1000.0, count as f32 * 570.0),
                1.0,
            ),
            UiLayoutNode::column(4.0),
        ))
        .id();
    let nodes = (0..count).map(|index| {
        flow(graph.clone())
            .view()
            .with_key(format!("flow:{index}"))
            .with_height(bbui_layout::UiLength::Px(560.0))
    });
    assert!(
        WidgetTree::new(WidgetNode::column(nodes))
            .spawn(app.world_mut(), Some(root))
            .is_ok()
    );
    for _ in 0..3 {
        app.update();
    }
    if accessible {
        let count_found = app
            .world()
            .iter_entities()
            .filter(|entry| {
                entry.get::<FlowCellControl>().is_some()
                    && entry.get::<AccessibilityNode>().is_some()
            })
            .count();
        let cells_per_graph = graph
            .nodes()
            .iter()
            .map(|node| {
                (0..node.len())
                    .filter(|&row| node.element_id(row).is_some())
                    .count()
            })
            .sum::<usize>();
        assert_eq!(count_found, count * cells_per_graph);
    }
    let key = format!("flow:{}", count / 2);
    let target = app
        .world()
        .iter_entities()
        .find_map(|entry| {
            entry
                .get::<UiKey>()
                .is_some_and(|candidate| candidate.0 == key)
                .then_some(entry.id())
        })
        .unwrap_or(root);
    (app, target)
}
pub fn bench(c: &mut Criterion) {
    c.bench_function("eva/logic_flow_graph_build", |b| {
        b.iter(|| black_box(build_graph(5)))
    });
    c.bench_function("eva/logic_flow_generated_listing_64", |b| {
        b.iter(|| black_box(FlowListing::generated("code", "CODE", [0.0, 0.0], 42, 64)))
    });
    let Some(graph) = build_graph(5) else {
        return;
    };
    c.bench_function("eva/logic_flow_graph_build_256_cells", |b| {
        b.iter(|| black_box(build_graph(32)))
    });
    let Some(large) = build_graph(32) else {
        return;
    };
    let options = FlowIntrusionOptions::new("n0", 4);
    c.bench_function("eva/logic_flow_intrusion_build_256_cells", |b| {
        b.iter(|| black_box(FlowIntrusion::new(&large, &options)))
    });
    if let Ok(timeline) = FlowIntrusion::new(&large, &options) {
        let elapsed = timeline.total_ms() / 2;
        c.bench_function("eva/logic_flow_breached_snapshot_256_cells", |b| {
            b.iter(|| black_box(timeline.breached_at(elapsed)))
        });
    }
    c.bench_function("eva/logic_flow_intrusion_build", |b| {
        b.iter(|| black_box(FlowIntrusion::new(&graph, &options)))
    });
    let (mut idle_app, _) = scene(12, graph.clone());
    c.bench_function("eva/logic_flow_idle_12", |b| b.iter(|| idle_app.update()));
    if let Some(mixed) = build_mixed_graph() {
        let (mut mixed_app, mixed_entity) = scene(12, mixed);
        c.bench_function("eva/logic_flow_mixed_listing_idle_12", |b| {
            b.iter(|| mixed_app.update())
        });
        let mut step = 0.0_f32;
        c.bench_function("eva/logic_flow_mixed_listing_change_one_of_12", |b| {
            b.iter(|| {
                step = (step + 0.013).rem_euclid(1.0);
                if let Some(mut flow) = mixed_app.world_mut().get_mut::<EvaLogicFlow>(mixed_entity)
                {
                    flow.pulses.insert("l3".into(), step);
                }
                mixed_app.update();
            })
        });
        c.bench_function("eva/logic_flow_mixed_listing_scan_one_of_12", |b| {
            let mut elapsed = 0_u32;
            b.iter(|| {
                elapsed = (elapsed + 10) % 640;
                if let Some(mut flow) = mixed_app.world_mut().get_mut::<EvaLogicFlow>(mixed_entity)
                {
                    flow.breached.insert("c4-0".into());
                    flow.listing_motion_ms.insert("n4".into(), elapsed);
                }
                mixed_app.update();
            })
        });
    }
    let (mut app, entity) = scene(12, graph.clone());
    if let Some(mut flow) = app.world_mut().get_mut::<EvaLogicFlow>(entity) {
        flow.pulses.insert("l0".into(), 0.0);
    }
    app.update();
    let mut progress = 0.0_f32;
    c.bench_function("eva/logic_flow_change_one_of_12", |b| {
        b.iter(|| {
            progress = (progress + 0.013).rem_euclid(1.0);
            if let Some(mut flow) = app.world_mut().get_mut::<EvaLogicFlow>(entity) {
                if let Some(pulse) = flow.pulses.get_mut("l0") {
                    *pulse = progress;
                }
                if progress < 0.5 {
                    flow.breached.insert("c0-0".into());
                } else {
                    flow.breached.remove("c0-0");
                }
            }
            app.update();
        })
    });
    let (mut strike_app, strike_entity) = scene(12, large.clone());
    if let Some(mut flow) = strike_app
        .world_mut()
        .get_mut::<EvaLogicFlow>(strike_entity)
    {
        flow.breached.insert("c0-0".into());
    }
    strike_app.update();
    c.bench_function("eva/logic_flow_strike_baseline_12_256_cells", |b| {
        b.iter(|| strike_app.update())
    });
    let mut strike_elapsed = 0_u32;
    c.bench_function("eva/logic_flow_strike_one_of_12_256_cells", |b| {
        b.iter(|| {
            strike_elapsed = (strike_elapsed + 10) % 100;
            if let Some(mut flow) = strike_app
                .world_mut()
                .get_mut::<EvaLogicFlow>(strike_entity)
            {
                flow.strike_motion_ms.insert("c0-0".into(), strike_elapsed);
            }
            strike_app.update();
        })
    });
    let (mut gradient_app, gradient_entity) = scene(12, graph);
    if let Some(mut flow) = gradient_app
        .world_mut()
        .get_mut::<EvaLogicFlow>(gradient_entity)
    {
        flow.colors.cell_gradient = Some([flow.theme().palette.live, flow.theme().palette.caution]);
        flow.colors.breached_gradient =
            Some([flow.theme().palette.danger, flow.theme().palette.caution]);
        flow.pulses.insert("l0".into(), 0.0);
    }
    gradient_app.update();
    let mut phase = 0.0_f32;
    c.bench_function("eva/logic_flow_gradient_change_one_of_12", |b| {
        b.iter(|| {
            phase = (phase + 0.013).rem_euclid(1.0);
            if let Some(mut flow) = gradient_app
                .world_mut()
                .get_mut::<EvaLogicFlow>(gradient_entity)
                && let Some(pulse) = flow.pulses.get_mut("l0")
            {
                *pulse = phase;
            }
            gradient_app.update();
        })
    });
    if let Some(mut flow) = gradient_app
        .world_mut()
        .get_mut::<EvaLogicFlow>(gradient_entity)
    {
        flow.colors.link_gradient = Some([flow.theme().palette.live, flow.theme().palette.caution]);
        flow.colors.breached_link_gradient =
            Some([flow.theme().palette.danger, flow.theme().palette.caution]);
        flow.style.link_glow = 0.5;
        flow.style.frame_width = 1.2;
    }
    gradient_app.update();
    c.bench_function("eva/logic_flow_styled_gradient_packet_one_of_12", |b| {
        b.iter(|| {
            phase = (phase + 0.013).rem_euclid(1.0);
            if let Some(mut flow) = gradient_app
                .world_mut()
                .get_mut::<EvaLogicFlow>(gradient_entity)
                && let Some(pulse) = flow.pulses.get_mut("l0")
            {
                *pulse = phase;
            }
            gradient_app.update();
        })
    });

    for accessible in [false, true] {
        let (mut app, target) = full_plugin_scene(4, large.clone(), accessible);
        let suffix = if accessible { "accessible" } else { "no_cells" };
        c.bench_function(
            &format!("eva/logic_flow_full_plugin_{suffix}_idle_4x256"),
            |b| b.iter(|| app.update()),
        );
        let mut phase = 0.0_f32;
        c.bench_function(
            &format!("eva/logic_flow_full_plugin_{suffix}_packet_4x256"),
            |b| {
                b.iter(|| {
                    phase = (phase + 0.013).rem_euclid(1.0);
                    if let Some(mut flow) = app.world_mut().get_mut::<EvaLogicFlow>(target) {
                        flow.pulses.insert("l0".into(), phase);
                    }
                    app.update();
                })
            },
        );
        c.bench_function(
            &format!("eva/logic_flow_full_plugin_{suffix}_breach_4x256"),
            |b| {
                b.iter(|| {
                    if let Some(mut flow) = app.world_mut().get_mut::<EvaLogicFlow>(target)
                        && !flow.breached.insert("c0-0".into())
                    {
                        flow.breached.remove("c0-0");
                    }
                    app.update();
                })
            },
        );
    }
}
