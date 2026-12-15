//! Front/rear projected solenoid graph compared directly with the supplied screen references.

use bbui::prelude::*;
use bbui_eva::{
    EvaPreset, EvaTheme,
    solenoid::{EvaSolenoidGraph, SolenoidCallout, SolenoidOrientation},
};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 900.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "solenoid-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn graph(kind: ThemeKind, green: bool) -> EvaSolenoidGraph {
    let mut graph = EvaSolenoidGraph::new(EvaTheme::new(EvaPreset::Original, kind));
    graph.orientation = SolenoidOrientation::Vertical;
    graph.mirrored = green;
    graph.cycles = if green { 0.6 } else { 0.47 };
    graph.amplitude = 0.47;
    graph.phase_bias = if green { -2.17 } else { -1.7 };
    graph.strand_span = std::f32::consts::TAU;
    graph.fold_center = if green { 0.52 } else { 0.53 };
    graph.fold_width = if green { 0.18 } else { 0.14 };
    graph.fold_shift = if green { 0.31 } else { 0.39 };
    graph.fold_scale = if green { 0.31 } else { 0.39 };
    graph.rib_spacing = 3;
    graph.rib_strength = 20.0;
    graph.width = 2.7;
    graph.frame = false;
    graph.strands = if green { 88 } else { 68 };
    graph.carrier = false;
    graph.offset = false;
    graph.crt_strength = if kind == ThemeKind::Dark { 1.0 } else { 0.4 };
    if green {
        graph.colors.rear.3 = 0.78;
        graph.colors.carrier.3 = 0.45;
    }
    graph.accessible_name = if green {
        "Pilot solenoid graph".into()
    } else {
        "Entry plug solenoid graph".into()
    };
    if !green {
        if kind == ThemeKind::Dark {
            graph.colors.front = Rgba(1.0, 0.24, 0.13, 1.0);
            graph.colors.rear = Rgba(0.55, 0.07, 0.06, 0.35);
            graph.colors.accent = Rgba(1.0, 0.43, 0.21, 1.0);
            graph.colors.carrier = Rgba(0.80, 0.10, 0.07, 0.45);
            graph.colors.offset = Rgba(1.0, 0.35, 0.16, 0.70);
        } else {
            graph.colors.front = Rgba(0.68, 0.12, 0.07, 1.0);
            graph.colors.rear = Rgba(0.42, 0.05, 0.05, 0.35);
            graph.colors.accent = Rgba(0.77, 0.28, 0.14, 1.0);
            graph.colors.carrier = Rgba(0.50, 0.08, 0.05, 0.45);
            graph.colors.offset = Rgba(0.70, 0.20, 0.10, 0.70);
        }
    }
    graph.colors.marker = if kind == ThemeKind::Dark {
        Rgba(1.0, 0.53, 0.18, 1.0)
    } else {
        Rgba(0.58, 0.25, 0.04, 1.0)
    };
    graph.colors.frame = graph.colors.marker;
    let labels: &[([f32; 2], &str)] = if green {
        &[
            ([0.07, 0.06], "SOLENOID 01 / PHASE +"),
            ([0.56, 0.68], "SOLENOID 02 / PHASE −"),
            ([0.56, 0.81], "SOLENOID 03 / PHASE +"),
        ]
    } else {
        &[
            ([0.06, 0.48], "SOLENOID 01 / PHASE −"),
            ([0.06, 0.64], "SOLENOID 02 / PHASE +"),
        ]
    };
    graph.callouts = labels
        .iter()
        .map(|(position, label)| SolenoidCallout {
            position: *position,
            width: 180.0,
            label: (*label).into(),
        })
        .collect();
    graph
}

fn source_panel(kind: ThemeKind, green: bool, amber: Rgba) -> WidgetNode {
    let name = if green { "PILOT" } else { "ENTRY PLUG" };
    WidgetNode::column([
        WidgetNode::label("SOLENOID GRAPH PATTERN A+")
            .with_style(text_style(amber, 20.0))
            .with_height(UiLength::Px(34.0)),
        WidgetNode::label(format!("OBJECT: EVA-M {name}"))
            .with_style(text_style(amber, 14.0))
            .with_height(UiLength::Px(27.0)),
        graph(kind, green)
            .view()
            .with_key(if green {
                "solenoid-pilot"
            } else {
                "solenoid-entry"
            })
            .with_width(UiLength::Px(470.0))
            .with_height(UiLength::Px(790.0)),
    ])
    .with_width(UiLength::Px(470.0))
    .with_gap(3.0)
}

fn field_scale(amber: Rgba) -> WidgetNode {
    let labels = WidgetNode::column(
        [
            ("−100   ┼   +100", 16.0, 75.0),
            ("FIELD", 17.0, 30.0),
            ("NEGATIVE", 17.0, 205.0),
            ("±0   ┼   ±0", 16.0, 160.0),
            ("FIELD", 17.0, 30.0),
            ("POSITIVE", 17.0, 205.0),
            ("+100   ┼   −100", 16.0, 75.0),
        ]
        .map(|(label, size, height)| {
            WidgetNode::label(label)
                .with_style(text_style(amber, size))
                .with_height(UiLength::Px(height))
        }),
    )
    .with_width(UiLength::Px(175.0));
    WidgetNode::row([
        WidgetNode::boxed([])
            .with_width(UiLength::Px(2.0))
            .with_height(UiLength::Px(790.0))
            .with_paint(Primitive::RoundedRect {
                rect: ClipRect {
                    x: 0.0,
                    y: 0.0,
                    width: 1.0,
                    height: 1.0,
                },
                radius: 0.0,
                color: amber,
            }),
        labels,
    ])
    .with_width(UiLength::Px(200.0))
    .with_gap(12.0)
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let background = if kind == ThemeKind::Dark {
        Rgba(0.022, 0.018, 0.018, 1.0)
    } else {
        Rgba(0.88, 0.88, 0.85, 1.0)
    };
    let amber = if kind == ThemeKind::Dark {
        Rgba(1.0, 0.53, 0.18, 1.0)
    } else {
        Rgba(0.58, 0.25, 0.04, 1.0)
    };
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges {
                    left: 70.0,
                    right: 40.0,
                    top: 10.0,
                    bottom: 10.0,
                },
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
    let view = WidgetNode::row([
        source_panel(kind, true, amber),
        field_scale(amber),
        source_panel(kind, false, amber),
    ])
    .with_gap(15.0)
    .with_height(UiLength::Px(855.0));
    if let Err(error) = WidgetTree::new(view).spawn(world, Some(root)) {
        eprintln!("eva solenoid gallery setup: {error:?}");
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

fn animate_graphs(world: &mut World, elapsed_seconds: f32) {
    let mut graphs = world.query::<&mut EvaSolenoidGraph>();
    for mut graph in graphs.iter_mut(world) {
        if !graph.paused {
            graph.phase = (elapsed_seconds * graph.speed).rem_euclid(1.0);
        }
    }
}

fn tick(world: &mut World) {
    let elapsed_seconds = world.resource::<Time>().elapsed_secs();
    animate_graphs(world, elapsed_seconds);
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Eva Solenoid Graph".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_plugins(bbui_eva::EvaPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, tick)
        .run();
}

#[cfg(test)]
fn animate(world: &mut World, frame: usize) {
    animate_graphs(world, frame as f32 / 60.0);
}

#[cfg(test)]
#[path = "capture.rs"]
mod capture;

#[cfg(test)]
#[test]
fn source_graph_configs_valid() {
    for kind in [ThemeKind::Dark, ThemeKind::Light] {
        assert!(graph(kind, true).validate().is_ok());
        assert!(graph(kind, false).validate().is_ok());
    }
}
