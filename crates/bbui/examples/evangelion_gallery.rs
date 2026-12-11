//! Scoped Evangelion presets using native BBUI controls and state.
//!
//! Run with `cargo run -p bbui --example evangelion_gallery`.

use bbui::evangelion::{
    self as eva, EvangelionPreset, EvangelionTheme, EvangelionTone, EvangelionVisuals,
    controls::{self, ButtonVariant},
    display::{self, CardVariant},
};
use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 760.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn label_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn theme_column(name: &str, preset: EvangelionPreset, kind: ThemeKind) -> WidgetNode {
    let theme = EvangelionTheme::new(preset, kind);
    let plain = EvangelionVisuals::default();
    let animated = EvangelionVisuals {
        gradient: vec![
            theme.palette.live,
            theme.palette.danger,
            theme.palette.secondary,
            theme.palette.live,
        ],
        glow_strength: Some(if preset == EvangelionPreset::Mono {
            0.0
        } else {
            0.12
        }),
        ..Default::default()
    };
    let card = display::card(
        &theme,
        "SYSTEM STATUS",
        [
            WidgetNode::label("Operational telemetry / host-owned readings")
                .with_style(label_style(theme.palette.muted, 12.0))
                .with_height(UiLength::Px(24.0)),
            eva::status_plate(
                &theme,
                "SYNCHRONIZATION",
                "84.2%",
                EvangelionTone::Live,
                &animated,
            )
            .with_key(format!("status-{name}"))
            .with_height(UiLength::Px(96.0)),
            display::stat_tile(
                &theme,
                "SIGNAL",
                "12.6",
                Some("dB"),
                Some("Within nominal range"),
                EvangelionTone::Nominal,
                &plain,
            )
            .with_height(UiLength::Px(100.0)),
            eva::progress(&theme, 0.68, EvangelionTone::Live, &animated)
                .with_key(format!("progress-{name}"))
                .with_height(UiLength::Px(22.0)),
            WidgetNode::row([
                controls::button(&theme, "INITIATE", ButtonVariant::Primary, &plain)
                    .with_key(format!("button-{name}")),
                eva::switch(&theme, "ARMED", true, &plain).with_key(format!("switch-{name}")),
            ])
            .with_height(UiLength::Px(42.0))
            .with_gap(12.0),
            display::badge(&theme, "● NOMINAL", EvangelionTone::Nominal, &plain)
                .with_height(UiLength::Px(30.0)),
        ],
        CardVariant::Episode,
        &plain,
    )
    .with_height(UiLength::Px(465.0))
    .with_width(UiLength::Px(376.0));
    WidgetNode::column([
        WidgetNode::label(name.to_uppercase())
            .with_style(label_style(theme.palette.live, 24.0))
            .with_height(UiLength::Px(38.0)),
        WidgetNode::label(match preset {
            EvangelionPreset::Original => "Amber / technical halation",
            EvangelionPreset::Modern => "Gold / precision instrumentation",
            EvangelionPreset::Mono => "Monochrome / shape-coded state",
        })
        .with_style(label_style(theme.palette.muted, 12.0))
        .with_height(UiLength::Px(28.0)),
        card,
    ])
    .with_gap(14.0)
    .with_width(UiLength::Px(390.0))
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let background = match kind {
        ThemeKind::Dark => Rgba(0.035, 0.04, 0.04, 1.0),
        ThemeKind::Light => Rgba(0.88, 0.88, 0.85, 1.0),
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
    let heading_color = if kind == ThemeKind::Dark {
        Rgba(0.94, 0.93, 0.86, 1.0)
    } else {
        Rgba(0.12, 0.14, 0.12, 1.0)
    };
    let tree = WidgetTree::new(
        WidgetNode::column([
            WidgetNode::label("EVANGELION  /  BBUI VISUAL SYSTEMS")
                .with_style(label_style(heading_color, 28.0))
                .with_height(UiLength::Px(45.0)),
            WidgetNode::label(
                "Three scoped presets. One set of native controls and host-owned state.",
            )
            .with_style(label_style(heading_color, 14.0))
            .with_height(UiLength::Px(34.0)),
            WidgetNode::row([
                theme_column("original", EvangelionPreset::Original, kind),
                theme_column("modern", EvangelionPreset::Modern, kind),
                theme_column("mono", EvangelionPreset::Mono, kind),
            ])
            .with_gap(18.0)
            .with_height(UiLength::Px(570.0)),
        ])
        .with_gap(14.0),
    );
    if let Err(error) = tree.spawn(world, Some(root)) {
        eprintln!("evangelion gallery setup: {error:?}");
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
                title: "BBUI Evangelion Gallery".into(),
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
    let phase = frame as f32 / 120.0;
    if let Some(status) = capture::keyed(world, "status-original")
        && let Some(mut effects) = world.get_mut::<UiVisualEffects>(status)
        && let Some(border) = effects.border.as_mut()
    {
        border.phase = phase;
    }
    if let Some(progress) = capture::keyed(world, "progress-original")
        && let Some(mut value) = world.get_mut::<Progress>(progress)
    {
        value.palette_phase = phase;
    }
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
