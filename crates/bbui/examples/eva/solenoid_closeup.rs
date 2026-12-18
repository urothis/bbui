//! A horizontal projected tube with a geometric neck and two winding faces.

use bbui::prelude::*;
use bbui_eva::{
    EvaPreset, EvaTheme,
    solenoid::{EvaSolenoidGraph, SolenoidOrientation},
};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 960.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "solenoid-closeup";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

fn graph(kind: ThemeKind) -> EvaSolenoidGraph {
    let mut graph = EvaSolenoidGraph::new(EvaTheme::new(EvaPreset::Original, kind));
    graph.orientation = SolenoidOrientation::Horizontal;
    graph.cycles = 0.30;
    graph.amplitude = 0.47;
    graph.phase_bias = -1.1;
    graph.strands = 96;
    graph.strand_span = std::f32::consts::TAU;
    graph.fold_center = 0.75;
    graph.fold_width = 0.12;
    graph.fold_shift = 0.5;
    graph.fold_scale = 0.5;
    graph.rib_spacing = 2;
    graph.rib_strength = 24.0;
    graph.width = 3.2;
    graph.carrier = false;
    graph.offset = false;
    graph.frame = false;
    graph.markers = true;
    graph.crt_strength = if kind == ThemeKind::Dark { 0.8 } else { 0.35 };
    graph.colors.background = if kind == ThemeKind::Dark {
        Rgba(0.025, 0.018, 0.035, 1.0)
    } else {
        Rgba(0.88, 0.86, 0.89, 1.0)
    };
    graph.colors.front = if kind == ThemeKind::Dark {
        Rgba(1.0, 0.12, 0.23, 1.0)
    } else {
        Rgba(0.69, 0.04, 0.35, 1.0)
    };
    graph.colors.rear = if kind == ThemeKind::Dark {
        Rgba(0.08, 0.57, 1.0, 0.8)
    } else {
        Rgba(0.01, 0.35, 0.69, 0.8)
    };
    graph.colors.accent = if kind == ThemeKind::Dark {
        Rgba(1.0, 0.24, 0.73, 1.0)
    } else {
        Rgba(0.72, 0.10, 0.08, 1.0)
    };
    graph.colors.marker = Rgba(1.0, 0.58, 0.23, 0.8);
    graph.colors.carrier = Rgba(0.7, 0.16, 0.62, 0.5);
    graph.colors.offset = Rgba(0.08, 0.57, 1.0, 0.6);
    graph.accessible_name = "Horizontal solenoid graph".into();
    graph
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let background = if kind == ThemeKind::Dark {
        Rgba(0.02, 0.015, 0.028, 1.0)
    } else {
        Rgba(0.88, 0.86, 0.89, 1.0)
    };
    let root = world
        .spawn((
            UiNode,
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
    if let Err(error) = WidgetTree::new(
        graph(kind)
            .view()
            .with_width(UiLength::Px(WIDTH))
            .with_height(UiLength::Px(HEIGHT)),
    )
    .spawn(world, Some(root))
    {
        eprintln!("eva solenoid closeup setup: {error:?}");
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
                title: "BBUI Eva Solenoid Closeup".into(),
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
        assert!(graph(kind).validate().is_ok());
    }
}
