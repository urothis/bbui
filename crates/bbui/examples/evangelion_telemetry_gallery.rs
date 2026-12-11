//! Host-fed Evangelion countdown, meter, and level-bar gallery.

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone, EvangelionVisuals,
    telemetry::{
        self, CountdownPower, CountdownReading, LevelBarColumn, LevelBarsOptions, LevelChannel,
        MeterReading,
    },
};
use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 1000.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-telemetry-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn label_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn level_variant(theme: &EvangelionTheme, preset: EvangelionPreset, frame: usize) -> WidgetNode {
    let phase = frame as f32 / 120.0 * std::f32::consts::TAU;
    let (caption, values, options) = match preset {
        EvangelionPreset::Original => (
            "BARE / VALUES ONLY",
            [72.0, 42.0, 90.0, 60.0, 0.0],
            LevelBarsOptions {
                accessible_name: Some("Bare channel levels".into()),
                ..Default::default()
            },
        ),
        EvangelionPreset::Modern => (
            "THRESHOLD / NO LINE / CUSTOM TONE",
            [86.0, 34.0, 68.0, 49.0, 0.0],
            LevelBarsOptions {
                threshold: Some(55.0),
                threshold_line: false,
                accessible_name: Some("Threshold channel levels".into()),
                ..Default::default()
            },
        ),
        EvangelionPreset::Mono => (
            "FRAMED / LABELS / MAX OVERRIDE",
            [82.0, 61.0, 33.0, 94.0, 72.0],
            LevelBarsOptions {
                threshold: Some(55.0),
                threshold_label: Some("MIN 55%".into()),
                label: Some("KESTREL-04 // FREE SPACE".into()),
                box_frame: true,
                ..Default::default()
            },
        ),
    };
    let count = if preset == EvangelionPreset::Mono {
        5
    } else {
        4
    };
    let columns = (0..count)
        .map(|index| LevelBarColumn {
            id: format!("disk-{index}"),
            label: (preset != EvangelionPreset::Original).then(|| format!("D{}", index + 1)),
            value: (values[index] + phase.sin() * 5.0).clamp(0.0, 100.0),
            max: (preset == EvangelionPreset::Mono && index == 2).then_some(80.0),
            tone: (preset == EvangelionPreset::Modern && index == 0)
                .then_some(EvangelionTone::Secondary),
            color: None,
        })
        .collect::<Vec<_>>();
    let bars = match telemetry::level_bars_with(
        theme,
        &columns,
        &options,
        &EvangelionVisuals::default(),
    ) {
        Ok(bars) => bars,
        Err(_) => WidgetNode::label("INVALID LEVEL BARS"),
    };
    WidgetNode::column([
        WidgetNode::label(caption)
            .with_style(label_style(theme.palette.muted, 11.0))
            .with_height(UiLength::Px(20.0)),
        bars.with_key("source-level-variant"),
    ])
    .with_gap(6.0)
    .with_height(UiLength::Px(205.0))
}

fn column(name: &str, preset: EvangelionPreset, kind: ThemeKind, frame: usize) -> WidgetNode {
    let theme = EvangelionTheme::new(preset, kind);
    let visuals = EvangelionVisuals::default();
    let phase = frame as f32 / 120.0;
    let reading = MeterReading {
        value: 72.0 + (phase * std::f32::consts::TAU).sin() * 18.0,
        min: 0.0,
        max: 100.0,
        low: 20.0,
        high: 90.0,
        optimum_low: 40.0,
        optimum_high: 80.0,
    };
    let channels = (0..6)
        .map(|index| LevelChannel {
            id: format!("ch-{index}"),
            label: format!("C{:02}", index + 1),
            level: (0.48 + 0.36 * (phase * std::f32::consts::TAU + index as f32 * 0.85).sin())
                .clamp(0.0, 1.0),
        })
        .collect::<Vec<_>>();
    let mono_off = preset == EvangelionPreset::Mono && (60..84).contains(&frame);
    let elapsed_frames = if preset == EvangelionPreset::Mono && frame >= 60 {
        frame.min(60) + frame.saturating_sub(84)
    } else {
        frame
    };
    let mut countdown = CountdownReading {
        remaining_centiseconds: match preset {
            EvangelionPreset::Original => 9_500,
            EvangelionPreset::Modern => 23_500,
            EvangelionPreset::Mono => 900,
        },
        power: if preset == EvangelionPreset::Modern {
            CountdownPower::External
        } else {
            CountdownPower::Internal
        },
    }
    .advanced(elapsed_frames as u64 * 1_000 / 60, 1.0);
    if mono_off {
        countdown.power = CountdownPower::Off;
    }
    WidgetNode::column([
        WidgetNode::label(name.to_uppercase())
            .with_style(label_style(theme.palette.live, 26.0))
            .with_height(UiLength::Px(42.0)),
        WidgetNode::label("HOST TELEMETRY / 120 SAMPLES")
            .with_style(label_style(theme.palette.muted, 12.0))
            .with_height(UiLength::Px(28.0)),
        telemetry::countdown_reading(&theme, "ACTIVE TIME REMAINING", countdown, &visuals)
            .with_key(format!("countdown-{name}"))
            .with_height(UiLength::Px(112.0)),
        telemetry::meter(&theme, "SIGNAL INTEGRITY", reading, "%", &visuals)
            .with_key(format!("meter-{name}"))
            .with_height(UiLength::Px(105.0)),
        telemetry::level_bars(&theme, &channels, 0.75, &visuals)
            .with_key(format!("levels-{name}"))
            .with_height(UiLength::Px(215.0)),
        level_variant(&theme, preset, frame).with_key(format!("variant-{name}")),
        WidgetNode::label("Snapshot updates only; idle view stays retained")
            .with_style(label_style(theme.palette.muted, 11.0))
            .with_height(UiLength::Px(26.0)),
    ])
    .with_key(name)
    .with_width(UiLength::Px(390.0))
    .with_gap(15.0)
}

fn gallery(kind: ThemeKind, frame: usize) -> WidgetNode {
    let heading = if kind == ThemeKind::Dark {
        Rgba(0.94, 0.93, 0.86, 1.0)
    } else {
        Rgba(0.12, 0.14, 0.12, 1.0)
    };
    WidgetNode::column([
        WidgetNode::label("EVANGELION  /  TELEMETRY READOUTS")
            .with_style(label_style(heading, 28.0))
            .with_height(UiLength::Px(48.0)),
        WidgetNode::label("Original, Modern, and Mono / semantic status / bounded channel data")
            .with_style(label_style(heading, 14.0))
            .with_height(UiLength::Px(34.0)),
        WidgetNode::row([
            column("original", EvangelionPreset::Original, kind, frame),
            column("modern", EvangelionPreset::Modern, kind, frame),
            column("mono", EvangelionPreset::Mono, kind, frame),
        ])
        .with_gap(18.0)
        .with_height(UiLength::Px(835.0)),
    ])
    .with_key("telemetry-gallery")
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
    if let Err(error) = WidgetTree::new(gallery(kind, 0)).spawn(world, Some(root)) {
        eprintln!("evangelion telemetry gallery setup: {error:?}");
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
                title: "BBUI Evangelion Telemetry Gallery".into(),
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
    let Some(root) = capture::keyed(world, "telemetry-gallery") else {
        return;
    };
    WidgetTree::new(gallery(ThemeKind::Dark, frame))
        .reconcile(world, root)
        .expect("reconcile telemetry snapshot");
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
