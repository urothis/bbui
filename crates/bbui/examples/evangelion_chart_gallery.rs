//! Retained Evangelion line, bar, and area charts across three scoped presets.

#[cfg(test)]
use bbui::evangelion::charts::{BarSpike, BarSpikePhase};
use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme, EvangelionTone,
    charts::{
        ChartCurve, ChartKind, ChartRangeOption, ChartSeries, ChartStatusLine, ChartValueFormatter,
        EvangelionChart,
    },
};
use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};
use std::sync::LazyLock;

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 1170.0;
static VOLTAGE_Y: LazyLock<ChartValueFormatter> =
    LazyLock::new(|| ChartValueFormatter::new(|value| format!("{value:.0}V")));
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-chart-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn line_values(phase: f32) -> Vec<f32> {
    (0..24)
        .map(|index| {
            let x = index as f32 / 23.0 * std::f32::consts::TAU;
            49.0 + 24.0 * (x * 1.5 + phase).sin() + 9.0 * (x * 3.0 - phase).sin()
        })
        .collect()
}

fn bar_values(phase: f32) -> Vec<f32> {
    (0..12)
        .map(|index| {
            let x = index as f32 / 12.0 * std::f32::consts::TAU;
            45.0 + 20.0 * (x + phase).sin() + if index == 8 { 24.0 } else { 0.0 }
        })
        .collect()
}

fn area_values(phase: f32) -> Vec<f32> {
    (0..24)
        .map(|index| {
            let x = index as f32 / 23.0 * std::f32::consts::TAU;
            36.0 + 13.0 * (x + phase).sin() + 5.0 * (x * 2.0 - phase).sin()
        })
        .collect()
}

#[expect(
    clippy::expect_used,
    reason = "fixed gallery data must validate before display"
)]
fn charts(preset: EvangelionPreset, kind: ThemeKind, name: &str) -> [WidgetNode; 3] {
    let theme = EvangelionTheme::new(preset, kind);
    let line_labels = (0..24).map(|index| format!("{index:02}")).collect();
    let mut line = EvangelionChart::new(
        ChartKind::Line,
        theme.clone(),
        line_labels,
        vec![
            ChartSeries::new("LINK A", line_values(0.0), EvangelionTone::Live),
            ChartSeries::new(
                "REFERENCE",
                (0..24)
                    .map(|index| 54.0 + 11.0 * (index as f32 * 0.3).sin())
                    .collect(),
                EvangelionTone::Nominal,
            ),
        ],
    )
    .expect("valid line chart");
    line.curve = ChartCurve::Natural;
    line.legend = true;
    line.max = Some(100.0);
    line.limit = Some(if preset == EvangelionPreset::Original {
        75.0
    } else {
        80.0
    });
    line.dots = preset == EvangelionPreset::Modern;
    if preset == EvangelionPreset::Original {
        line.y_formatter = Some((*VOLTAGE_Y).clone());
    }
    line.annotations.title = Some("LINK MONITOR".into());
    line.annotations.title_jp = Some("回線監視".into());
    line.annotations.description = Some("CHANNEL TRACE / THRESHOLD".into());
    line.annotations.footer = Some("SIGNAL INTEGRITY STABLE".into());
    line.annotations.footer_note = Some("REF 1.0 Hz".into());
    if preset == EvangelionPreset::Mono {
        line.status = vec![ChartStatusLine::new(
            "UNIT",
            "KESTREL-04",
            EvangelionTone::Neutral,
        )];
    }
    if preset != EvangelionPreset::Original {
        line.alarm_labels.clear();
    }
    let bar_labels = (0..12).map(|index| format!("{index:02}")).collect();
    let mut bar = EvangelionChart::new(
        ChartKind::Bar,
        theme.clone(),
        bar_labels,
        vec![
            ChartSeries::new("CORE", bar_values(0.0), EvangelionTone::Nominal),
            ChartSeries::new("AUX", vec![13.0; 12], EvangelionTone::Secondary),
        ],
    )
    .expect("valid bar chart");
    bar.max = Some(110.0);
    bar.axes = true;
    bar.legend = true;
    bar.stacked = true;
    bar.warn = Some(76.0);
    bar.alert = Some(96.0);
    bar.highlight = vec![3, 8];
    bar.annotations.title = Some("ENERGY OUTPUT".into());
    bar.annotations.title_jp = Some("出力".into());
    bar.annotations.tags = vec!["CORE".into(), "AUX".into()];
    bar.status = vec![ChartStatusLine::new(
        "POWER",
        "NOMINAL",
        EvangelionTone::Nominal,
    )];
    let mut area = EvangelionChart::new(
        ChartKind::Area,
        theme,
        (0..24).map(|index| format!("D-{index:02}")).collect(),
        vec![
            ChartSeries::new("EXTERNAL", area_values(0.0), EvangelionTone::Secondary),
            ChartSeries::new(
                "INTERNAL",
                (0..24)
                    .map(|index| 24.0 + 9.0 * (index as f32 * 0.38).sin())
                    .collect(),
                EvangelionTone::Live,
            ),
        ],
    )
    .expect("valid area chart");
    area.stacked = preset != EvangelionPreset::Mono;
    area.axes = true;
    area.legend = true;
    area.expanded = preset == EvangelionPreset::Modern;
    area.curve = if preset == EvangelionPreset::Mono {
        ChartCurve::Step
    } else {
        ChartCurve::Natural
    };
    area.max = Some(if area.expanded {
        100.0
    } else if area.stacked {
        90.0
    } else {
        65.0
    });
    area.annotations.title = Some("POWER DRAW".into());
    area.annotations.title_jp = Some("電力".into());
    area.annotations.description = Some("SYSTEM UTILIZATION".into());
    area.annotations.footer = Some("TREND / STEADY".into());
    area.range_options = vec![
        ChartRangeOption::new("24", 24),
        ChartRangeOption::new("12", 12),
        ChartRangeOption::new("6", 6),
    ];
    if preset == EvangelionPreset::Original {
        area.set_hovered_sample(Some(8)).expect("valid sample");
    }
    [
        line.view()
            .with_key(format!("line-{name}"))
            .with_width(UiLength::Px(374.0))
            .with_height(UiLength::Px(265.0))
            .with_accessible_name(format!("{name} link monitor")),
        bar.view()
            .with_key(format!("bar-{name}"))
            .with_width(UiLength::Px(374.0))
            .with_height(UiLength::Px(265.0))
            .with_accessible_name(format!("{name} energy output")),
        area.view()
            .with_key(format!("area-{name}"))
            .with_width(UiLength::Px(374.0))
            .with_height(UiLength::Px(265.0))
            .with_accessible_name(format!("{name} power draw")),
    ]
}

fn column(name: &str, preset: EvangelionPreset, kind: ThemeKind) -> WidgetNode {
    let theme = EvangelionTheme::new(preset, kind);
    let [line, bar, area] = charts(preset, kind, name);
    WidgetNode::column([
        WidgetNode::label(name.to_uppercase())
            .with_style(style(theme.palette.live, 24.0))
            .with_height(UiLength::Px(40.0)),
        WidgetNode::label(format!(
            "LINK MONITOR / LIMIT {}",
            if preset == EvangelionPreset::Original {
                75
            } else {
                80
            }
        ))
        .with_style(style(theme.palette.muted, 11.0))
        .with_height(UiLength::Px(24.0)),
        line,
        WidgetNode::label("ENERGY OUTPUT / STACKED")
            .with_style(style(theme.palette.muted, 11.0))
            .with_height(UiLength::Px(24.0)),
        bar,
        WidgetNode::label(match preset {
            EvangelionPreset::Original => "POWER DRAW / STACKED",
            EvangelionPreset::Modern => "POWER SHARE / EXPANDED",
            EvangelionPreset::Mono => "POWER DRAW / STEP",
        })
        .with_style(style(theme.palette.muted, 11.0))
        .with_height(UiLength::Px(24.0)),
        area,
    ])
    .with_width(UiLength::Px(390.0))
    .with_gap(8.0)
}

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
        WidgetNode::label("EVANGELION  /  LIVE CHARTS")
            .with_style(style(heading, 28.0))
            .with_height(UiLength::Px(46.0)),
        WidgetNode::label("Retained GPU paths / host-owned snapshots / threshold status")
            .with_style(style(heading, 14.0))
            .with_height(UiLength::Px(30.0)),
        WidgetNode::row([
            column("original", EvangelionPreset::Original, kind),
            column("modern", EvangelionPreset::Modern, kind),
            column("mono", EvangelionPreset::Mono, kind),
        ])
        .with_gap(18.0)
        .with_height(UiLength::Px(1000.0)),
    ])
    .with_gap(12.0);
    if let Err(error) = WidgetTree::new(gallery).spawn(world, Some(root)) {
        eprintln!("evangelion chart gallery setup: {error:?}");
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
                title: "BBUI Evangelion Chart Gallery".into(),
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
    let phase = frame as f32 / 120.0 * std::f32::consts::TAU;
    for name in ["original", "modern", "mono"] {
        if let Some(entity) = capture::keyed(world, &format!("line-{name}"))
            && let Some(mut chart) = world.get_mut::<EvangelionChart>(entity)
        {
            chart
                .set_values(0, line_values(phase))
                .expect("line update");
        }
        if let Some(entity) = capture::keyed(world, &format!("bar-{name}"))
            && let Some(mut chart) = world.get_mut::<EvangelionChart>(entity)
        {
            chart.set_values(0, bar_values(phase)).expect("bar update");
            chart.spike = Some(BarSpike {
                scale: 2.8,
                phase: if frame < 20 {
                    BarSpikePhase::Rest
                } else if frame < 42 {
                    BarSpikePhase::Rising {
                        elapsed_ms: (frame - 20) as f32 * (1000.0 / 60.0),
                    }
                } else {
                    BarSpikePhase::Live {
                        tick: ((frame - 42) / 5) as u32,
                    }
                },
            });
        }
        if let Some(entity) = capture::keyed(world, &format!("area-{name}"))
            && let Some(mut chart) = world.get_mut::<EvangelionChart>(entity)
        {
            chart
                .set_values(0, area_values(phase))
                .expect("area update");
            if name == "original" {
                chart
                    .set_hovered_sample(Some((frame / 5) % 24))
                    .expect("hovered sample");
            }
            if name == "modern" {
                chart
                    .set_range_points(Some([24, 12, 6][frame / 40]))
                    .expect("selected range");
            }
        }
    }
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
