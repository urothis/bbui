//! Host-owned Logic Flow with stack and listing nodes, breach rules, and packet motion.
#[cfg(test)]
use bbui::evangelion::flow::{FlowIntrusion, FlowIntrusionOptions};
use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme,
    flow::{
        EvangelionLogicFlow, FlowBanner, FlowCell, FlowEndpoint, FlowGraph, FlowLink, FlowListing,
        FlowListingSection, FlowNode, FlowPort, FlowStack, FlowTag,
    },
};
use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};
use std::sync::Arc;
#[cfg(test)]
use std::sync::OnceLock;

const WIDTH: f32 = 1320.0;
const HEIGHT: f32 = 1100.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-logic-flow-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}
fn cells(prefix: &str, labels: &[&str]) -> Vec<FlowCell> {
    labels
        .iter()
        .enumerate()
        .map(|(row, label)| FlowCell::new(format!("{prefix}{row}"), *label))
        .collect()
}
fn graph() -> Option<Arc<FlowGraph>> {
    let mut a = FlowStack::new(
        "a",
        "IOQsys",
        [-550.0, 72.0],
        cells(
            "a",
            &[
                "ldwrd",
                "read",
                "xchg word",
                "dmapr",
                "flags",
                "wrt-xchg",
                "close",
            ],
        ),
    );
    a.tags = vec![
        FlowTag {
            at: 0,
            label: "A-1".into(),
        },
        FlowTag {
            at: 4,
            label: "B-1".into(),
        },
    ];
    let mut b = FlowStack::new(
        "b",
        "RXsys",
        [-340.0, 20.0],
        cells(
            "b",
            &[
                "popq",
                "popl",
                "popdq",
                "wzblk",
                "flags",
                "ofs write",
                "wrtfil",
                "rts",
            ],
        ),
    );
    b.banner = Some(FlowBanner {
        text: "MAIN".into(),
        sub: vec![
            "kmain".into(),
            "rv 4".into(),
            "op 1.3".into(),
            "k4 sys".into(),
        ],
    });
    let mut listing = FlowListing::generated("c", "ASSEMBLY / 03", [-90.0, 34.0], 42, 12);
    listing.ports = vec![
        FlowPort {
            id: "c0".into(),
            at: 1,
        },
        FlowPort {
            id: "c1".into(),
            at: 6,
        },
        FlowPort {
            id: "c2".into(),
            at: 10,
        },
    ];
    listing.sections = vec![
        FlowListingSection {
            rows: vec!["load".into(), "sync".into()],
            ..FlowListingSection::new(0, "INIT")
        },
        FlowListingSection::new(5, "READ"),
        FlowListingSection::new(9, "END"),
    ];
    let mut d = FlowStack::new(
        "d",
        "S2sys",
        [275.0, 10.0],
        cells(
            "d",
            &["load", "store", "flag", "alloc", "write", "pushq", "commit"],
        ),
    );
    d.large = true;
    d.tags = vec![
        FlowTag {
            at: 1,
            label: "C-1".into(),
        },
        FlowTag {
            at: 5,
            label: "D-1".into(),
        },
    ];
    let e = FlowStack::new(
        "e",
        "COREsys",
        [525.0, 80.0],
        cells("e", &["admit", "lock", "phase", "morph", "sync", "halt"]),
    );
    let mut links = vec![
        FlowLink::new(
            "a-b",
            FlowEndpoint::new("a", "a3"),
            FlowEndpoint::new("b", "b1"),
        ),
        FlowLink::new(
            "b-c",
            FlowEndpoint::new("b", "b5"),
            FlowEndpoint::new("c", "c0"),
        ),
        FlowLink::new(
            "c-d",
            FlowEndpoint::new("c", "c1"),
            FlowEndpoint::new("d", "d3"),
        ),
        FlowLink::new(
            "d-e",
            FlowEndpoint::new("d", "d5"),
            FlowEndpoint::new("e", "e2"),
        ),
        FlowLink::new(
            "a-c",
            FlowEndpoint::new("a", "a5"),
            FlowEndpoint::new("c", "c2"),
        ),
        FlowLink::new(
            "b-d",
            FlowEndpoint::new("b", "b7"),
            FlowEndpoint::new("d", "d1"),
        ),
    ];
    links[1].weight = 2;
    links[2].double = true;
    links[3].weight = 3;
    FlowGraph::new(
        vec![
            FlowNode::Stack(a),
            FlowNode::Stack(b),
            FlowNode::Listing(listing),
            FlowNode::Stack(d),
            FlowNode::Stack(e),
        ],
        links,
    )
    .ok()
    .map(Arc::new)
}
fn view(preset: EvangelionPreset, kind: ThemeKind, graph: Arc<FlowGraph>) -> EvangelionLogicFlow {
    let graph = if preset == EvangelionPreset::Original {
        graph
    } else {
        let mut nodes = graph.nodes().to_vec();
        for node in &mut nodes {
            if let FlowNode::Stack(stack) = node {
                stack.banner = None;
            }
        }
        FlowGraph::new(nodes, graph.links().to_vec())
            .map(Arc::new)
            .unwrap_or(graph)
    };
    let mut flow = EvangelionLogicFlow::new(EvangelionTheme::new(preset, kind), graph);
    flow.breached = [
        "a0", "a1", "a2", "a3", "a4", "b0", "b1", "b2", "b3", "c0", "d0",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    if preset == EvangelionPreset::Modern {
        flow.colors.cell_gradient = Some([flow.theme.palette.live, flow.theme.palette.caution]);
        flow.colors.breached_gradient =
            Some([flow.theme.palette.danger, flow.theme.palette.caution]);
    }
    if preset == EvangelionPreset::Original {
        flow.pan = [-42.0, 0.0];
    } else {
        flow.zoom = 0.46;
        flow.pan = [-15.0, 2.0];
        flow.controls = false;
    }
    flow
}
fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let Some(graph) = graph() else {
        eprintln!("logic flow gallery graph is invalid");
        return;
    };
    let background = if kind == ThemeKind::Dark {
        Rgba(0.035, 0.04, 0.04, 1.0)
    } else {
        Rgba(0.88, 0.88, 0.85, 1.0)
    };
    let heading = if kind == ThemeKind::Dark {
        Rgba(0.94, 0.93, 0.86, 1.0)
    } else {
        Rgba(0.12, 0.14, 0.12, 1.0)
    };
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(28.0),
                ..default()
            },
            UiLayoutRoot::new(window, Rect::new(0.0, 0.0, WIDTH, HEIGHT), 1.0),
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
    let original = view(EvangelionPreset::Original, kind, graph.clone());
    let modern = view(EvangelionPreset::Modern, kind, graph.clone());
    let mono = view(EvangelionPreset::Mono, kind, graph);
    let gallery = WidgetNode::column([
        WidgetNode::label("EVANGELION  /  LOGIC FLOW")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(42.0)),
        WidgetNode::label(
            "Host-owned graph  /  stepped intrusion  /  pan + zoom + drag  /  GPU links",
        )
        .with_style(text_style(heading, 14.0))
        .with_height(UiLength::Px(28.0)),
        WidgetNode::label("ORIGINAL   /   REGISTER STACKS + LISTING")
            .with_style(text_style(original.theme.palette.live, 16.0))
            .with_height(UiLength::Px(26.0)),
        original
            .view()
            .with_key("flow-original")
            .with_width(UiLength::Px(1264.0))
            .with_height(UiLength::Px(650.0)),
        WidgetNode::row([
            WidgetNode::column([
                WidgetNode::label("MODERN   /   PACKET TRAILS")
                    .with_style(text_style(modern.theme.palette.live, 16.0))
                    .with_height(UiLength::Px(28.0)),
                modern
                    .view()
                    .with_key("flow-modern")
                    .with_width(UiLength::Px(610.0))
                    .with_height(UiLength::Px(220.0)),
            ])
            .with_width(UiLength::Px(610.0))
            .with_gap(4.0),
            WidgetNode::column([
                WidgetNode::label("MONO   /   BREACH CASCADE")
                    .with_style(text_style(mono.theme.palette.live, 16.0))
                    .with_height(UiLength::Px(28.0)),
                mono.view()
                    .with_key("flow-mono")
                    .with_width(UiLength::Px(610.0))
                    .with_height(UiLength::Px(220.0)),
            ])
            .with_width(UiLength::Px(610.0))
            .with_gap(4.0),
        ])
        .with_gap(20.0)
        .with_height(UiLength::Px(260.0)),
    ])
    .with_gap(12.0);
    if let Err(error) = WidgetTree::new(gallery).spawn(world, Some(root)) {
        eprintln!("logic flow gallery setup: {error:?}");
    }
}
fn setup(world: &mut World) {
    world.spawn(Camera2d);
    if let Ok(window) = world
        .query_filtered::<Entity, With<PrimaryWindow>>()
        .single(world)
    {
        install_ui(world, window, ThemeKind::Dark);
    }
}
fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Evangelion Logic Flow Gallery".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .run();
}

#[cfg(test)]
fn animate(world: &mut World, frame: usize) {
    static INTRUSION: OnceLock<Option<(FlowIntrusion, Option<u32>, u32)>> = OnceLock::new();
    let intrusion = INTRUSION.get_or_init(|| {
        graph().and_then(|graph| {
            let scan_ms = match graph.node("c") {
                Some(FlowNode::Listing(listing)) => listing.scan_duration_ms(),
                _ => return None,
            };
            FlowIntrusion::new(&graph, &FlowIntrusionOptions::new("a", 4))
                .ok()
                .map(|intrusion| {
                    let first_listing_hit = ["c0", "c1", "c2"]
                        .into_iter()
                        .filter_map(|id| intrusion.first_hit_ms(id))
                        .min();
                    (intrusion, first_listing_hit, scan_ms)
                })
        })
    });
    let progress = frame as f32 / 119.0;
    for key in ["flow-original", "flow-modern", "flow-mono"] {
        if let Some(entity) = capture::keyed(world, key)
            && let Some(mut flow) = world.get_mut::<EvangelionLogicFlow>(entity)
        {
            if let Some((intrusion, first_listing_hit, scan_ms)) = intrusion {
                let elapsed = (intrusion.total_ms() as f32 * progress) as u32;
                if flow.breached.len() != intrusion.step(elapsed) {
                    flow.breached = intrusion.breached_at(elapsed);
                }
                let recent = intrusion.recent_hits(elapsed, 100);
                if !recent.is_empty() || !flow.strike_motion_ms.is_empty() {
                    flow.strike_motion_ms
                        .retain(|id, _| recent.iter().any(|(_, hit)| hit == id));
                    for (at, id) in recent {
                        let next = elapsed - at;
                        if flow.strike_motion_ms.get(id) != Some(&next) {
                            flow.strike_motion_ms.insert(id.clone(), next);
                        }
                    }
                }
                if let Some(first) = first_listing_hit.filter(|first| elapsed >= *first) {
                    let next = (elapsed - first).min(*scan_ms);
                    if flow.listing_motion_ms.get("c") != Some(&next) {
                        flow.listing_motion_ms.insert("c".into(), next);
                    }
                } else {
                    flow.listing_motion_ms.remove("c");
                }
            }
            for (index, id) in ["a-b", "b-c", "c-d", "d-e", "a-c", "b-d"]
                .into_iter()
                .enumerate()
            {
                let position = (progress * 2.0 + index as f32 * 0.18).fract();
                if let Some(current) = flow.pulses.get_mut(id) {
                    *current = position;
                } else {
                    flow.pulses.insert(id.to_owned(), position);
                }
            }
        }
    }
}
#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
