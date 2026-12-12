//! Source variants of Evangelion Progress and Meter in all three presets.

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone, EvangelionVisuals,
    telemetry::{self, GaugeSize, MeterGaugeOptions, ProgressGaugeOptions},
};
use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 980.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-gauges-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn label_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn variant(caption: &str, node: WidgetNode, theme: &EvangelionTheme, height: f32) -> WidgetNode {
    WidgetNode::column([
        WidgetNode::label(caption)
            .with_style(label_style(theme.palette.muted, 10.0))
            .with_height(UiLength::Px(18.0)),
        node.with_width(UiLength::Px(355.0)),
    ])
    .with_gap(4.0)
    .with_height(UiLength::Px(height))
}

fn column(name: &str, preset: EvangelionPreset, kind: ThemeKind, frame: usize) -> WidgetNode {
    let theme = EvangelionTheme::new(preset, kind);
    let visuals = EvangelionVisuals::default();
    let phase = frame as f32 / 120.0;
    let wave = (phase * std::f32::consts::TAU).sin();
    let mut gradient = visuals.clone();
    gradient.gradient = vec![
        theme.palette.nominal,
        theme.palette.caution,
        theme.palette.danger,
        theme.palette.nominal,
    ];
    let progress = |options: ProgressGaugeOptions, visuals: &EvangelionVisuals| {
        telemetry::progress_with(&theme, &options, visuals)
            .unwrap_or_else(|_| WidgetNode::label("INVALID PROGRESS"))
    };
    let meter = |options: MeterGaugeOptions, visuals: &EvangelionVisuals| {
        telemetry::meter_with(&theme, &options, visuals)
            .unwrap_or_else(|_| WidgetNode::label("INVALID METER"))
    };
    WidgetNode::column([
        WidgetNode::label(name.to_uppercase())
            .with_style(label_style(theme.palette.live, 24.0))
            .with_height(UiLength::Px(38.0)),
        WidgetNode::label("PROGRESS / SOURCE VARIANTS")
            .with_style(label_style(theme.palette.text, 12.0))
            .with_height(UiLength::Px(24.0)),
        variant(
            "BARE / ACCESSIBLE",
            progress(
                ProgressGaugeOptions {
                    value: Some(40.0 + wave * 18.0),
                    accessible_name: Some("Upload".into()),
                    ..Default::default()
                },
                &visuals,
            ),
            &theme,
            51.0,
        ),
        variant(
            "INDETERMINATE / SMALL",
            progress(
                ProgressGaugeOptions {
                    value: None,
                    label: Some("SYNCING".into()),
                    size: GaugeSize::Small,
                    indeterminate_phase: Some((frame as f32 / 60.0 / 1.4).fract()),
                    ..Default::default()
                },
                &visuals,
            ),
            &theme,
            61.0,
        ),
        variant(
            "CUSTOM READOUT / AMBER",
            progress(
                ProgressGaugeOptions {
                    value: Some(3.0 + ((wave + 1.0) * 2.0).round()),
                    min: 0.0,
                    max: 12.0,
                    label: Some("FILES".into()),
                    show_value: true,
                    value_text: Some(format!("{} OF 12", 3 + ((wave + 1.0) * 2.0).round() as u32)),
                    tone: EvangelionTone::Caution,
                    ..Default::default()
                },
                &visuals,
            ),
            &theme,
            64.0,
        ),
        variant(
            "FRAMED / LARGE / GRADIENT CYCLE",
            progress(
                ProgressGaugeOptions {
                    value: Some(78.0 + wave * 13.0),
                    label: Some("KESTREL-04 // UPLOAD".into()),
                    show_value: true,
                    size: GaugeSize::Large,
                    box_frame: true,
                    palette_phase: phase,
                    ..Default::default()
                },
                &gradient,
            ),
            &theme,
            103.0,
        ),
        WidgetNode::label("METER / SOURCE VARIANTS")
            .with_style(label_style(theme.palette.text, 12.0))
            .with_height(UiLength::Px(27.0)),
        variant(
            "BARE / ACCESSIBLE",
            meter(
                MeterGaugeOptions {
                    value: 62.0 + wave * 18.0,
                    accessible_name: Some("Signal strength".into()),
                    ..Default::default()
                },
                &visuals,
            ),
            &theme,
            51.0,
        ),
        variant(
            "SEGMENTED / HIGH IS GOOD",
            meter(
                MeterGaugeOptions {
                    value: 28.0 + wave * 17.0,
                    low: Some(20.0),
                    high: Some(80.0),
                    optimum: Some(90.0),
                    label: Some("BATTERY".into()),
                    show_value: true,
                    segments: Some(16),
                    ..Default::default()
                },
                &visuals,
            ),
            &theme,
            65.0,
        ),
        variant(
            "UNITS / TICKS / FIXED TONE",
            meter(
                MeterGaugeOptions {
                    value: 412.0 + wave * 35.0,
                    max: 512.0,
                    label: Some("DISK".into()),
                    show_value: true,
                    value_text: Some(format!("{:.0} / 512 GB", 412.0 + wave * 35.0)),
                    ticks: Some(10),
                    tone: Some(EvangelionTone::Secondary),
                    ..Default::default()
                },
                &visuals,
            ),
            &theme,
            74.0,
        ),
        variant(
            "FRAMED / THRESHOLDS / MARKS",
            meter(
                MeterGaugeOptions {
                    value: 91.0 + wave * 8.0,
                    low: Some(40.0),
                    high: Some(80.0),
                    optimum: Some(20.0),
                    label: Some("KESTREL-04 // CPU LOAD".into()),
                    show_value: true,
                    ticks: Some(10),
                    marks: Some(true),
                    size: GaugeSize::Large,
                    box_frame: true,
                    ..Default::default()
                },
                &visuals,
            ),
            &theme,
            108.0,
        ),
        WidgetNode::label(
            "Host updates values; sweep uses a 1.4s curve and gradient cycles in 2s.",
        )
        .with_style(label_style(theme.palette.muted, 10.0))
        .with_height(UiLength::Px(28.0)),
    ])
    .with_key(name)
    .with_width(UiLength::Px(390.0))
    .with_gap(10.0)
}

fn gallery(kind: ThemeKind, frame: usize) -> WidgetNode {
    let heading = if kind == ThemeKind::Dark {
        Rgba(0.94, 0.93, 0.86, 1.0)
    } else {
        Rgba(0.12, 0.14, 0.12, 1.0)
    };
    WidgetNode::column([
        WidgetNode::label("EVANGELION  /  PROGRESS + METER")
            .with_style(label_style(heading, 28.0))
            .with_height(UiLength::Px(45.0)),
        WidgetNode::label("Original, Modern, and Mono / native geometry and semantics")
            .with_style(label_style(heading, 13.0))
            .with_height(UiLength::Px(32.0)),
        WidgetNode::row([
            column("original", EvangelionPreset::Original, kind, frame),
            column("modern", EvangelionPreset::Modern, kind, frame),
            column("mono", EvangelionPreset::Mono, kind, frame),
        ])
        .with_gap(18.0)
        .with_height(UiLength::Px(830.0)),
    ])
    .with_key("gauges-gallery")
    .with_gap(14.0)
}

fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
    let background = if kind == ThemeKind::Dark {
        Rgba(0.035, 0.04, 0.04, 1.0)
    } else {
        Rgba(0.88, 0.88, 0.85, 1.0)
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
    if let Err(error) = WidgetTree::new(gallery(kind, 42)).spawn(world, Some(root)) {
        eprintln!("evangelion gauges gallery setup: {error:?}");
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
                title: "BBUI Evangelion Gauges Gallery".into(),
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
    let Some(root) = capture::keyed(world, "gauges-gallery") else {
        return;
    };
    WidgetTree::new(gallery(ThemeKind::Dark, frame))
        .reconcile(world, root)
        .expect("reconcile gauges snapshot");
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
