//! Source-shaped Stat Tile and Status Plate variants with host-owned readings.

use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone, EvangelionVisuals,
    display::{StatTileOptions, StatusPlateOptions, stat_tile_with, status_plate_with},
};
use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 820.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-readouts-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn column(name: &str, preset: EvangelionPreset, kind: ThemeKind, frame: usize) -> WidgetNode {
    let theme = EvangelionTheme::new(preset, kind);
    let visuals = EvangelionVisuals::default();
    let phase = frame as f32 / 120.0;
    let ratio = 86.0 + phase * 9.0;
    let phase_tone = if frame < 40 {
        EvangelionTone::Nominal
    } else if frame < 80 {
        EvangelionTone::Caution
    } else {
        EvangelionTone::Danger
    };
    let state = |tone, label: Option<&str>, jp: Option<&str>, live| {
        status_plate_with(
            &theme,
            &StatusPlateOptions {
                tone,
                label: label.map(str::to_owned),
                label_jp: jp.map(str::to_owned),
                live,
                ..Default::default()
            },
            &visuals,
        )
        .with_width(UiLength::Px(180.0))
        .with_height(UiLength::Px(40.0))
    };
    let tile = |options: StatTileOptions| {
        stat_tile_with(&theme, &options, &visuals)
            .with_width(UiLength::Px(370.0))
            .with_height(UiLength::Px(106.0))
    };
    WidgetNode::column([
        WidgetNode::label(name)
            .with_style(text_style(theme.palette.live, 24.0))
            .with_height(UiLength::Px(42.0)),
        WidgetNode::label("STATUS PLATE / SOURCE VARIANTS")
            .with_style(text_style(theme.palette.muted, 11.0))
            .with_height(UiLength::Px(24.0)),
        WidgetNode::row([
            state(EvangelionTone::Neutral, None, None, false),
            state(EvangelionTone::Nominal, None, Some("正常"), false),
        ])
        .with_gap(8.0)
        .with_height(UiLength::Px(44.0)),
        WidgetNode::row([
            state(EvangelionTone::Caution, None, None, false),
            state(EvangelionTone::Danger, None, Some("警報"), false),
        ])
        .with_gap(8.0)
        .with_height(UiLength::Px(44.0)),
        WidgetNode::label("HOST-OWNED STATUS / POLITE ANNOUNCEMENT")
            .with_style(text_style(theme.palette.muted, 11.0))
            .with_height(UiLength::Px(24.0)),
        state(phase_tone, Some("SYNC STATE"), Some("同期"), true)
            .with_key(format!("status:{name}"))
            .with_width(UiLength::Px(370.0)),
        WidgetNode::label("STAT TILE / OPTIONAL FIELDS")
            .with_style(text_style(theme.palette.muted, 11.0))
            .with_height(UiLength::Px(28.0)),
        tile(StatTileOptions {
            label: Some("SYNC RATIO".into()),
            label_jp: Some("同期率".into()),
            value: Some(format!("{ratio:.1}")),
            unit: Some("%".into()),
            caption: Some("MEAN COS Δφ".into()),
            tone: phase_tone,
            ..Default::default()
        })
        .with_key(format!("ratio:{name}")),
        tile(StatTileOptions {
            label: Some("OFFSET".into()),
            value: Some(format!("+{:.1}", phase * 36.0)),
            unit: Some("°".into()),
            caption: Some(String::new()),
            tone: EvangelionTone::Caution,
            ..Default::default()
        })
        .with_key(format!("offset:{name}")),
        stat_tile_with(
            &theme,
            &StatTileOptions {
                label_jp: Some("残時間".into()),
                value: Some("59".into()),
                caption: Some("OPTIONAL GPU GLYPH GRADIENT".into()),
                gradient_cycle_seconds: Some(2.0),
                ..Default::default()
            },
            &EvangelionVisuals {
                gradient: vec![
                    theme.palette.nominal,
                    theme.palette.live,
                    theme.palette.danger,
                    theme.palette.secondary,
                ],
                ..Default::default()
            },
        )
        .with_width(UiLength::Px(370.0))
        .with_height(UiLength::Px(106.0))
        .with_key(format!("optional:{name}")),
    ])
    .with_gap(8.0)
    .with_width(UiLength::Px(390.0))
}

fn gallery(kind: ThemeKind, frame: usize) -> WidgetNode {
    let heading = if kind == ThemeKind::Dark {
        Rgba(0.94, 0.93, 0.86, 1.0)
    } else {
        Rgba(0.12, 0.14, 0.12, 1.0)
    };
    WidgetNode::column([
        WidgetNode::label("EVANGELION  /  SOURCE READOUTS")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(48.0)),
        WidgetNode::label("Optional fields, separate units, and polite status updates")
            .with_style(text_style(heading, 14.0))
            .with_height(UiLength::Px(30.0)),
        WidgetNode::row([
            column("ORIGINAL", EvangelionPreset::Original, kind, frame),
            column("MODERN", EvangelionPreset::Modern, kind, frame),
            column("MONO", EvangelionPreset::Mono, kind, frame),
        ])
        .with_gap(18.0),
    ])
    .with_key("readouts-gallery")
    .with_gap(12.0)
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
        eprintln!("evangelion readouts gallery setup: {error:?}");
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
                title: "BBUI Evangelion Readouts Gallery".into(),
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
#[expect(clippy::expect_used, reason = "fixed gallery snapshots must reconcile")]
fn animate(world: &mut World, frame: usize) {
    let Some(root) = capture::keyed(world, "readouts-gallery") else {
        return;
    };
    WidgetTree::new(gallery(ThemeKind::Dark, frame))
        .reconcile(world, root)
        .expect("reconcile readout snapshot");
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
