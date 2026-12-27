//! Shared host-fed phase and offset history views across three scoped presets.

use std::sync::Arc;

use bbui::prelude::*;
use bbui_eva::{
    EvaPreset, EvaTheme, EvaTone,
    signals::{EvaSyncView, SyncChannel, SyncModel, SyncViewKind},
};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 1360.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "signal-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

#[expect(clippy::expect_used, reason = "fixed gallery snapshots must validate")]
fn snapshot(phase: f32) -> Arc<SyncModel> {
    let channels = (0..6)
        .map(|index| {
            let shift = index as f32 * 0.36;
            let offset = 9.0 + index as f32 * 2.0 + 27.0 * (phase + shift).sin();
            let history = (0..32)
                .map(|sample| {
                    let x = sample as f32 / 31.0 * std::f32::consts::TAU;
                    9.0 + index as f32 * 2.0 + 27.0 * (phase + shift - x * 0.7).sin()
                })
                .collect();
            SyncChannel::new(
                format!("link-{index}"),
                format!("LINK {:02}", index + 1),
                offset,
                history,
                match index % 3 {
                    0 => EvaTone::Live,
                    1 => EvaTone::Nominal,
                    _ => EvaTone::Secondary,
                },
            )
        })
        .collect();
    Arc::new(SyncModel::new(channels, 30.0, 90.0, 1.0, 12.0).expect("valid sync snapshot"))
}

#[expect(
    clippy::expect_used,
    reason = "fixed film reference fixture must validate"
)]
fn diagnostic_snapshot(seconds: f32) -> Arc<SyncModel> {
    let names = ["AMYGDALA", "HIPPOCAMPUS", "PARIETAL", "MOTOR", "SENSORY"];
    let mut channels = names
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let mut channel = SyncChannel::new(
                format!("neural-{index}"),
                name,
                0.0,
                Vec::new(),
                EvaTone::Live,
            );
            channel.frequency_hz = Some([1.0, 0.65, 1.3, 0.35, 0.8][index]);
            channel.amplitude = [0.15, 0.55, 0.24, 0.75, 0.26][index];
            channel.noise_degrees = [5.0, 3.5, 4.0, 0.0, 6.0][index];
            channel
        })
        .collect::<Vec<_>>();
    // The fourth trace is deliberately smooth in the episode frame.
    channels[3].offset_degrees = 18.0;
    let mut model =
        SyncModel::new(channels, 30.0, 90.0, 1.0, 12.0).expect("film reference fixture validates");
    model.scope_time_seconds = f64::from(seconds);
    Arc::new(model)
}

#[expect(clippy::expect_used, reason = "fixed gallery views must validate")]
fn column(name: &str, preset: EvaPreset, kind: ThemeKind) -> WidgetNode {
    let theme = EvaTheme::new(preset, kind);
    let model = snapshot(0.0);
    let phase = EvaSyncView::new(SyncViewKind::PhasePlot, theme.clone(), Arc::clone(&model))
        .expect("valid phase view");
    let strips = EvaSyncView::new(SyncViewKind::OffsetStrips, theme.clone(), model)
        .expect("valid history view");
    WidgetNode::column([
        WidgetNode::label(name.to_uppercase())
            .with_style(text_style(theme.palette.live, 24.0))
            .with_height(UiLength::Px(40.0)),
        WidgetNode::label("SIX LINKS / ONE HOST SNAPSHOT")
            .with_style(text_style(theme.palette.muted, 11.0))
            .with_height(UiLength::Px(24.0)),
        phase
            .view()
            .with_key(format!("phase-{name}"))
            .with_width(UiLength::Px(374.0))
            .with_height(UiLength::Px(250.0)),
        WidgetNode::label("LAST 12 S / CONTROLLED HISTORY")
            .with_style(text_style(theme.palette.muted, 11.0))
            .with_height(UiLength::Px(24.0)),
        strips
            .view()
            .with_key(format!("strips-{name}"))
            .with_width(UiLength::Px(374.0))
            .with_height(UiLength::Px(300.0)),
    ])
    .with_width(UiLength::Px(390.0))
    .with_gap(8.0)
}

#[expect(
    clippy::expect_used,
    reason = "fixed diagnostic model validates in the gallery"
)]
fn install_ui(world: &mut World, window: Entity, kind: ThemeKind) {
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
    let gallery = WidgetNode::column([
        WidgetNode::label("EVA  /  NEURAL DIAGNOSTICS")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(46.0)),
        WidgetNode::label("Episode 13 vertical traces / retained GPU curves / host-owned scan")
            .with_style(text_style(heading, 14.0))
            .with_height(UiLength::Px(30.0)),
        EvaSyncView::new(
            SyncViewKind::Diagnostic,
            EvaTheme::new(EvaPreset::Original, kind),
            diagnostic_snapshot(0.0),
        )
        .expect("fixed diagnostic view validates")
        .view()
        .with_key("diagnostic-original")
        .with_width(UiLength::Px(1214.0))
        .with_height(UiLength::Px(410.0)),
        WidgetNode::row([
            column("original", EvaPreset::Original, kind),
            column("modern", EvaPreset::Modern, kind),
            column("mono", EvaPreset::Mono, kind),
        ])
        .with_gap(18.0)
        .with_height(UiLength::Px(700.0)),
    ])
    .with_gap(12.0);
    if let Err(error) = WidgetTree::new(gallery).spawn(world, Some(root)) {
        eprintln!("eva signal gallery setup: {error:?}");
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
                title: "BBUI Eva Signal Gallery".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins((BbuiPlugin, bbui_eva::EvaPlugin))
        .add_systems(Startup, setup)
        .run();
}

#[cfg(test)]
fn animate(world: &mut World, frame: usize) {
    let model = snapshot(frame as f32 / 120.0 * std::f32::consts::TAU);
    if let Some(entity) = capture::keyed(world, "diagnostic-original")
        && let Some(mut view) = world.get_mut::<EvaSyncView>(entity)
    {
        view.model = diagnostic_snapshot(frame as f32 / 60.0);
    }
    for name in ["original", "modern", "mono"] {
        for key in [format!("phase-{name}"), format!("strips-{name}")] {
            if let Some(entity) = capture::keyed(world, &key)
                && let Some(mut view) = world.get_mut::<EvaSyncView>(entity)
            {
                view.model = Arc::clone(&model);
            }
        }
    }
}

#[cfg(test)]
#[path = "capture.rs"]
mod capture;
