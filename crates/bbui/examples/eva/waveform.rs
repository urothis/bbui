//! Retained, host-clocked Waveform variants in three Eva presets.

use bbui::eva::{
    EvaPreset, EvaTheme,
    waveform::{EvaWaveform, WaveformLegendItem, WaveformOrientation},
};
use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 1580.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "waveform-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn variant(theme: EvaTheme, name: &str, second: bool) -> EvaWaveform {
    let mut wave = EvaWaveform::new(theme.clone());
    wave.speed = 2.0;
    match (name, second) {
        ("original", false) => {
            wave.title = Some("KESTREL-04".into());
            wave.subtitle = Some("Phase alignment · live".into());
            wave.readout_label = Some("OFFSET".into());
            wave.legend = true;
        }
        ("original", true) => {
            wave.header = false;
            wave.grid = false;
            wave.axis = false;
            wave.rails = false;
        }
        ("modern", false) => {
            wave.title = Some("CUSTOM TUBES".into());
            wave.readout_label = Some("PHASE".into());
            wave.colors.signal = [
                theme.palette.nominal,
                theme.palette.secondary,
                theme.palette.live,
            ];
            wave.ticks.min = -3;
            wave.ticks.max = 3;
            wave.legend_items = vec![
                WaveformLegendItem {
                    label: "SIGNAL".into(),
                    color: wave.colors.signal[0],
                },
                WaveformLegendItem {
                    label: "DELTA".into(),
                    color: wave.colors.offset_ok,
                },
            ];
            wave.legend = true;
        }
        ("modern", true) => {
            wave.reference = true;
            wave.title = Some("REFERENCE CARRIER".into());
            wave.axis = false;
        }
        ("mono", false) => {
            wave.reference = true;
            wave.title = Some("REFERENCE".into());
            wave.legend = true;
        }
        _ => {
            wave.phase = 31.0;
            wave.title = Some("OUT OF TOLERANCE".into());
            wave.readout_label = Some("OFFSET".into());
            wave.legend = true;
        }
    }
    wave
}

fn column(name: &str, preset: EvaPreset, kind: ThemeKind) -> WidgetNode {
    let theme = EvaTheme::new(preset, kind);
    let first = variant(theme.clone(), name, false);
    let second = variant(theme.clone(), name, true);
    WidgetNode::column([
        WidgetNode::label(name.to_uppercase())
            .with_style(text_style(theme.palette.live, 24.0))
            .with_height(UiLength::Px(38.0)),
        WidgetNode::label(match name {
            "original" => "HEADER / READOUT / LEGEND",
            "modern" => "CUSTOM COLORS / AXIS",
            _ => "REFERENCE TUBE",
        })
        .with_style(text_style(theme.palette.muted, 11.0))
        .with_height(UiLength::Px(22.0)),
        first
            .view()
            .with_key(format!("wave-first-{name}"))
            .with_width(UiLength::Px(374.0))
            .with_height(UiLength::Px(280.0)),
        WidgetNode::label(match name {
            "original" => "BARE / NO GRID OR RAILS",
            "modern" => "REFERENCE CARRIER / MOTION",
            _ => "ALERT OFFSET",
        })
        .with_style(text_style(theme.palette.muted, 11.0))
        .with_height(UiLength::Px(22.0)),
        second
            .view()
            .with_key(format!("wave-second-{name}"))
            .with_width(UiLength::Px(374.0))
            .with_height(UiLength::Px(235.0)),
    ])
    .with_width(UiLength::Px(390.0))
    .with_gap(8.0)
}

fn source_panel(wave: EvaWaveform, object: &str, key: &str, amber: Rgba) -> WidgetNode {
    WidgetNode::column([
        WidgetNode::label("SOLENOID GRAPH PATTERN A+")
            .with_style(text_style(amber, 21.0))
            .with_height(UiLength::Px(36.0)),
        WidgetNode::label(object)
            .with_style(text_style(amber, 14.0))
            .with_height(UiLength::Px(24.0)),
        wave.view()
            .with_key(key)
            .with_width(UiLength::Px(500.0))
            .with_height(UiLength::Px(650.0)),
    ])
    .with_width(UiLength::Px(500.0))
    .with_gap(5.0)
}

fn field_scale(amber: Rgba) -> WidgetNode {
    WidgetNode::column(
        [
            ("−100   ┼   +100", 17.0, 55.0),
            ("FIELD", 18.0, 30.0),
            ("NEGATIVE", 18.0, 205.0),
            ("±0   ┼   ±0", 17.0, 155.0),
            ("FIELD", 18.0, 30.0),
            ("POSITIVE", 18.0, 185.0),
            ("+100   ┼   −100", 17.0, 55.0),
        ]
        .map(|(label, size, height)| {
            WidgetNode::label(label)
                .with_style(text_style(amber, size))
                .with_height(UiLength::Px(height))
        }),
    )
    .with_width(UiLength::Px(176.0))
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
    let mut pilot = EvaWaveform::new(EvaTheme::new(EvaPreset::Original, kind));
    pilot.orientation = WaveformOrientation::Vertical;
    pilot.mirrored = true;
    pilot.header = false;
    pilot.axis = false;
    pilot.rails = false;
    pilot.show_carrier = false;
    pilot.show_offset = false;
    pilot.amplitude = 0.4;
    pilot.cycles = 0.5;
    pilot.colors.signal = if kind == ThemeKind::Dark {
        [
            Rgba(0.2, 0.95, 0.55, 1.0),
            Rgba(0.08, 0.68, 0.32, 1.0),
            Rgba(0.45, 1.0, 0.72, 1.0),
        ]
    } else {
        [
            Rgba(0.03, 0.48, 0.26, 1.0),
            Rgba(0.02, 0.36, 0.16, 1.0),
            Rgba(0.10, 0.55, 0.38, 1.0),
        ]
    };
    let amber = if kind == ThemeKind::Dark {
        Rgba(1.0, 0.53, 0.18, 1.0)
    } else {
        Rgba(0.58, 0.25, 0.04, 1.0)
    };
    pilot.colors.grid = amber;
    let mut entry = pilot.clone();
    entry.mirrored = false;
    entry.colors.signal = if kind == ThemeKind::Dark {
        [
            Rgba(1.0, 0.25, 0.18, 1.0),
            Rgba(0.82, 0.11, 0.08, 1.0),
            Rgba(1.0, 0.42, 0.25, 1.0),
        ]
    } else {
        [
            Rgba(0.65, 0.12, 0.08, 1.0),
            Rgba(0.48, 0.06, 0.04, 1.0),
            Rgba(0.73, 0.25, 0.13, 1.0),
        ]
    };
    entry.colors.grid = amber;
    let gallery = WidgetNode::column([
        WidgetNode::label("EVA  /  WAVEFORM")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(44.0)),
        WidgetNode::label("Solenoid graph / host-clocked cycle / retained GPU mesh")
            .with_style(text_style(heading, 14.0))
            .with_height(UiLength::Px(30.0)),
        WidgetNode::label("SOURCE SCREEN  /  SOLENOID GRAPH")
            .with_style(text_style(heading, 12.0))
            .with_height(UiLength::Px(20.0)),
        WidgetNode::row([
            source_panel(pilot, "OBJECT: EVA-M PILOT", "wave-source-pilot", amber),
            field_scale(amber),
            source_panel(
                entry,
                "OBJECT: EVA-M ENTRY PLUG",
                "wave-source-entry",
                amber,
            ),
        ])
        .with_gap(14.0)
        .with_height(UiLength::Px(720.0)),
        WidgetNode::row([
            column("original", EvaPreset::Original, kind),
            column("modern", EvaPreset::Modern, kind),
            column("mono", EvaPreset::Mono, kind),
        ])
        .with_gap(18.0)
        .with_height(UiLength::Px(620.0)),
    ])
    .with_gap(12.0);
    if let Err(error) = WidgetTree::new(gallery).spawn(world, Some(root)) {
        eprintln!("eva waveform gallery setup: {error:?}");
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

fn animate_waveforms(world: &mut World, elapsed_seconds: f32) {
    let mut waves = world.query::<&mut EvaWaveform>();
    for mut wave in waves.iter_mut(world) {
        if !wave.paused {
            wave.scroll_cycles =
                (elapsed_seconds * wave.speed * 1.55 / std::f32::consts::TAU).rem_euclid(1.0);
        }
    }
}

fn tick(world: &mut World) {
    let elapsed_seconds = world.resource::<Time>().elapsed_secs();
    animate_waveforms(world, elapsed_seconds);
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BBUI Eva Waveform Gallery".into(),
                resolution: WindowResolution::new(WIDTH as u32, HEIGHT as u32),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(BbuiPlugin)
        .add_systems(Startup, setup)
        .add_systems(Update, tick)
        .run();
}

#[cfg(test)]
fn animate(world: &mut World, frame: usize) {
    animate_waveforms(world, frame as f32 / 60.0);
}

#[cfg(test)]
#[test]
fn gallery_clock_advances_live_and_reference_waveforms() {
    let mut world = World::new();
    for (name, preset) in [
        ("original", EvaPreset::Original),
        ("modern", EvaPreset::Modern),
        ("mono", EvaPreset::Mono),
    ] {
        let theme = EvaTheme::new(preset, ThemeKind::Dark);
        for second in [false, true] {
            world.spawn(variant(theme.clone(), name, second));
        }
    }
    animate_waveforms(&mut world, 0.5);
    let mut total = 0;
    let mut references = 0;
    for wave in world.query::<&EvaWaveform>().iter(&world) {
        assert!(wave.scroll_cycles > 0.0);
        total += 1;
        references += usize::from(wave.reference);
    }
    assert_eq!(total, 6);
    assert_eq!(references, 2);
}

#[cfg(test)]
#[path = "capture.rs"]
mod capture;
