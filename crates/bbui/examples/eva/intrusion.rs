//! Film-guided partition intrusion screen with host-owned breach progress.

use bbui::prelude::*;
use bbui_eva::{EvaPreset, EvaTheme, intrusion::EvaPartitionDisplay};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 760.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "intrusion-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let background = if kind == ThemeKind::Dark {
        Rgba(0.025, 0.02, 0.025, 1.0)
    } else {
        Rgba(0.94, 0.93, 0.89, 1.0)
    };
    let heading = if kind == ThemeKind::Dark {
        Rgba(0.95, 0.91, 0.85, 1.0)
    } else {
        Rgba(0.14, 0.12, 0.10, 1.0)
    };
    let root = world
        .spawn((
            UiNode,
            UiLayoutNode {
                padding: UiEdges::all(22.0),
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
    let mut display = EvaPartitionDisplay::new(EvaTheme::new(EvaPreset::Original, kind));
    display.breach_progress = 0.34;
    let gallery = WidgetNode::column([
        WidgetNode::label("EVA  /  SUBCOMPUTER INTRUSION")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(44.0)),
        WidgetNode::label("Episode 13 partitions / stepped breach / host-owned state")
            .with_style(text_style(heading, 14.0))
            .with_height(UiLength::Px(28.0)),
        display
            .view()
            .with_key("intrusion-display")
            .with_width(UiLength::Px(1234.0))
            .with_height(UiLength::Px(620.0)),
    ])
    .with_gap(10.0);
    if let Err(error) = WidgetTree::new(gallery).spawn(world, Some(root)) {
        eprintln!("eva intrusion setup: {error:?}");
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
                title: "BBUI Eva Intrusion Gallery".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_plugins(bbui_eva::EvaPlugin)
        .add_systems(Startup, setup)
        .run();
}

#[cfg(test)]
fn animate(world: &mut World, frame: usize) {
    if let Some(entity) = capture::keyed(world, "intrusion-display")
        && let Some(mut display) = world.get_mut::<EvaPartitionDisplay>(entity)
    {
        display.breach_progress = (frame as f32 / 119.0).clamp(0.0, 1.0);
    }
}

#[cfg(test)]
#[path = "capture.rs"]
mod capture;
