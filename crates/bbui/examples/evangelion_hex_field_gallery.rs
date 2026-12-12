//! GPU Hex Field variants in three Evangelion presets.

#[cfg(test)]
use bbui::evangelion::hex_field::{HexRipple, HexSpreadCurve, spread_progress};
use bbui::evangelion::{
    EvangelionPreset, EvangelionTheme,
    hex_field::{EvangelionHexField, HexFieldBands, HexFieldMode, HexFieldTag},
};
use bbui::prelude::*;
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 800.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "evangelion-hex-field-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVANGELION_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn variant(theme: EvangelionTheme, name: &str, second: bool) -> EvangelionHexField {
    let mut field = EvangelionHexField::new(theme.clone());
    field.eyebrow = Some("NERV  /  FIELD MONITOR".into());
    field.title = Some(format!("{} HEX ARRAY", name.to_uppercase()));
    field.nameplate = Some("AT FIELD / 07".into());
    field.tags = vec![HexFieldTag {
        code: "SYN".into(),
        label: "SYNC".into(),
    }];
    match (name, second) {
        ("original", false) => {
            field.mode = HexFieldMode::Operation;
            field.progress = 0.38;
            field.subtitle = Some("OPERATION".into());
            field.pointer = Some([0.76, 0.34]);
            field.active_gradient = Some([theme.palette.live, theme.palette.nominal]);
        }
        ("original", true) => {
            field.mode = HexFieldMode::Breach;
            field.progress = 0.32;
            field.alarm_word = Some("PATTERN BLUE".into());
            field.alarm_line = Some("BARRIER INTEGRITY  /  COMPROMISED".into());
            field.colors.active = theme.palette.danger;
        }
        ("modern", false) => {
            field.mode = HexFieldMode::Spread;
            field.progress = 0.34;
            field.subtitle = Some("PROPAGATION".into());
            field.colors.active = theme.palette.secondary;
            field.colors.accent = theme.palette.secondary;
            field.active_gradient = Some([theme.palette.secondary, theme.palette.nominal]);
        }
        ("modern", true) => {
            field.mode = HexFieldMode::Operation;
            field.bands = HexFieldBands::None;
            field.frame = false;
            field.label = false;
            field.progress = 0.54;
        }
        ("mono", false) => {
            field.mode = HexFieldMode::Spread;
            field.progress = 0.24;
            field.cell_radius = 10.0;
            field.line_width = 1.5;
        }
        _ => {
            field.mode = HexFieldMode::Breach;
            field.progress = 0.18;
            field.bands = HexFieldBands::Top;
            field.pointer = Some([0.26, 0.68]);
        }
    }
    field
}

fn column(name: &str, preset: EvangelionPreset, kind: ThemeKind) -> WidgetNode {
    let theme = EvangelionTheme::new(preset, kind);
    let first = variant(theme.clone(), name, false);
    let second = variant(theme.clone(), name, true);
    WidgetNode::column([
        WidgetNode::label(name.to_uppercase())
            .with_style(text_style(theme.palette.live, 24.0))
            .with_height(UiLength::Px(38.0)),
        WidgetNode::label(match name {
            "original" => "OPERATION / HOVER",
            "modern" => "SPREAD / CUSTOM PALETTE",
            _ => "DENSE HEX GRID",
        })
        .with_style(text_style(theme.palette.muted, 11.0))
        .with_height(UiLength::Px(22.0)),
        first
            .view()
            .with_key(format!("hex-first-{name}"))
            .with_width(UiLength::Px(374.0))
            .with_height(UiLength::Px(280.0)),
        WidgetNode::label(match name {
            "original" => "BREACH / ALARM",
            "modern" => "BARE / NO BANDS OR FRAME",
            _ => "TOP BAND / POINTER GLOW",
        })
        .with_style(text_style(theme.palette.muted, 11.0))
        .with_height(UiLength::Px(22.0)),
        second
            .view()
            .with_key(format!("hex-second-{name}"))
            .with_width(UiLength::Px(374.0))
            .with_height(UiLength::Px(235.0)),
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
        WidgetNode::label("EVANGELION  /  HEX FIELD")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(44.0)),
        WidgetNode::label("Operation / breach / spread · one retained GPU surface")
            .with_style(text_style(heading, 14.0))
            .with_height(UiLength::Px(30.0)),
        WidgetNode::row([
            column("original", EvangelionPreset::Original, kind),
            column("modern", EvangelionPreset::Modern, kind),
            column("mono", EvangelionPreset::Mono, kind),
        ])
        .with_gap(18.0)
        .with_height(UiLength::Px(620.0)),
    ])
    .with_gap(12.0);
    if let Err(error) = WidgetTree::new(gallery).spawn(world, Some(root)) {
        eprintln!("evangelion hex field gallery setup: {error:?}");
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
                title: "BBUI Evangelion Hex Field Gallery".into(),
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
    let progress = frame as f32 / 119.0;
    for name in ["original", "modern", "mono"] {
        for (second, key) in [
            (false, format!("hex-first-{name}")),
            (true, format!("hex-second-{name}")),
        ] {
            if let Some(entity) = capture::keyed(world, &key)
                && let Some(mut field) = world.get_mut::<EvangelionHexField>(entity)
            {
                match field.mode {
                    HexFieldMode::Operation => {
                        field.progress =
                            0.22 + 0.3 * (progress * std::f32::consts::TAU).sin().abs();
                        if !second {
                            field.pointer = Some([0.13 + progress * 0.74, 0.32]);
                        }
                    }
                    HexFieldMode::Breach => {
                        field.progress = progress;
                        field.ripple = Some(HexRipple {
                            origin: [0.5, 0.5],
                            progress,
                        });
                    }
                    HexFieldMode::Spread => {
                        field.progress =
                            spread_progress(progress * 2.0, 2.0, false, HexSpreadCurve::EaseOut)
                                .unwrap_or(progress);
                        field.boil_phase = frame as f32 / 60.0 * 9.0;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "evangelion_gallery/capture.rs"]
mod capture;
