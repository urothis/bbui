//! GPU Hex Field variants in three Eva presets.

use bbui::prelude::*;
#[cfg(test)]
use bbui_eva::hex_field::{HexRipple, HexSpreadCurve, spread_progress};
use bbui_eva::{
    EvaPreset, EvaTheme,
    hex_field::{EvaHexField, HexFieldBands, HexFieldMode, HexFieldTag},
};
use bbui_layout::Rect;
use bbui_render::{ClipRect, Primitive, UiPaint};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, WindowResolution};

const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 960.0;
#[cfg(test)]
const CAPTURE_PREFIX: &str = "hex-field-gallery";
#[cfg(test)]
const CAPTURE_FRAMES_ENV: &str = "BBUI_EVA_CAPTURE_DIR";

fn text_style(color: Rgba, size: f32) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    style.set(UiStyleProperty::FontSize, UiStyleValue::Scalar(size));
    style
}

fn variant(theme: EvaTheme, name: &str, second: bool) -> EvaHexField {
    let mut field = EvaHexField::new(theme.clone());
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
            field.bloom_strength = 1.0;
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

fn protein_wall(kind: ThemeKind) -> EvaHexField {
    let mut field = EvaHexField::new(EvaTheme::new(EvaPreset::Original, kind));
    field.mode = HexFieldMode::Lattice;
    field.progress = 0.46;
    field.cell_radius = 10.0;
    field.line_width = 1.4;
    field.interactive = false;
    field.bloom_strength = 0.9;
    field.eyebrow = Some("SIGMA UNIT D-17".into());
    field.title = Some("87TH PROTEIN WALL".into());
    field.subtitle = Some("SCANNER: No.8766".into());
    field.nameplate = Some("第87タンパク壁".into());
    field.alarm_line = Some("TO PRIORITY BOX".into());
    field.alarm_word = Some("TO CENTRAL DOGMA".into());
    field.label = false;
    field.frame = false;
    field.bands = HexFieldBands::None;
    if kind == ThemeKind::Dark {
        field.colors.grid = Rgba(0.64, 0.70, 0.94, 1.0);
        field.colors.accent = Rgba(0.92, 0.08, 0.17, 1.0);
        field.colors.active = field.colors.accent;
        field.background_palette = Some([
            Rgba(0.025, 0.014, 0.07, 1.0),
            Rgba(0.01, 0.012, 0.025, 1.0),
            Rgba(0.025, 0.04, 0.035, 1.0),
        ]);
    } else {
        // Keep the episode's structure while using an actual light surface.
        field.colors.grid = Rgba(0.68, 0.72, 0.82, 1.0);
        field.colors.accent = Rgba(0.66, 0.05, 0.12, 1.0);
        field.colors.active = field.colors.accent;
        field.fill_palette = Some([
            Rgba(0.72, 0.06, 0.12, 0.96),
            Rgba(0.66, 0.10, 0.16, 0.78),
            Rgba(0.58, 0.17, 0.22, 0.58),
        ]);
        field.background_palette = Some([
            Rgba(0.96, 0.95, 0.97, 1.0),
            Rgba(0.97, 0.97, 0.98, 1.0),
            Rgba(0.95, 0.97, 0.95, 1.0),
        ]);
        field.bloom_strength = 0.35;
    }
    field
}

#[cfg(test)]
#[test]
#[expect(
    clippy::expect_used,
    reason = "the gallery explicitly installs both palettes"
)]
fn protein_wall_uses_a_light_surface_in_the_light_gallery() {
    let dark = protein_wall(ThemeKind::Dark);
    let light = protein_wall(ThemeKind::Light);
    assert!(dark.background_palette.expect("dark palette")[0].0 < 0.1);
    assert!(light.background_palette.expect("light palette")[0].0 > 0.9);
    assert!(light.colors.grid.0 < light.background_palette.expect("light palette")[0].0);
}

fn compact_column(name: &str, preset: EvaPreset, kind: ThemeKind) -> WidgetNode {
    let theme = EvaTheme::new(preset, kind);
    let field = variant(theme.clone(), name, name == "mono");
    WidgetNode::column([
        WidgetNode::label(name.to_uppercase())
            .with_style(text_style(theme.palette.live, 24.0))
            .with_height(UiLength::Px(38.0)),
        WidgetNode::label(if name == "modern" {
            "SPREAD / CUSTOM PALETTE"
        } else {
            "BREACH / MONO"
        })
        .with_style(text_style(theme.palette.muted, 11.0))
        .with_height(UiLength::Px(22.0)),
        field
            .view()
            .with_key(format!("hex-compact-{name}"))
            .with_width(UiLength::Px(588.0))
            .with_height(UiLength::Px(245.0)),
    ])
    .with_width(UiLength::Px(590.0))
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
        WidgetNode::label("EVA  /  HEX FIELD")
            .with_style(text_style(heading, 28.0))
            .with_height(UiLength::Px(44.0)),
        WidgetNode::label("Episode 13 protein wall / sparse breach / one retained GPU surface")
            .with_style(text_style(heading, 14.0))
            .with_height(UiLength::Px(30.0)),
        WidgetNode::label("EPISODE 13  /  87TH PROTEIN WALL")
            .with_style(text_style(Rgba(1.0, 0.32, 0.1, 1.0), 19.0))
            .with_height(UiLength::Px(30.0)),
        protein_wall(kind)
            .view()
            .with_key("hex-protein-wall")
            .with_width(UiLength::Px(1214.0))
            .with_height(UiLength::Px(465.0)),
        WidgetNode::row([
            compact_column("modern", EvaPreset::Modern, kind),
            compact_column("mono", EvaPreset::Mono, kind),
        ])
        .with_gap(18.0)
        .with_height(UiLength::Px(335.0)),
    ])
    .with_gap(12.0);
    if let Err(error) = WidgetTree::new(gallery).spawn(world, Some(root)) {
        eprintln!("eva hex field gallery setup: {error:?}");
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
                title: "BBUI Eva Hex Field Gallery".into(),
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
    let progress = frame as f32 / 119.0;
    if let Some(entity) = capture::keyed(world, "hex-protein-wall")
        && let Some(mut field) = world.get_mut::<EvaHexField>(entity)
    {
        field.progress = 0.12 + progress * 0.62;
        field.animation_seconds = frame as f32 / 60.0;
    }
    for name in ["modern", "mono"] {
        let key = format!("hex-compact-{name}");
        if let Some(entity) = capture::keyed(world, &key)
            && let Some(mut field) = world.get_mut::<EvaHexField>(entity)
        {
            field.animation_seconds = frame as f32 / 60.0;
            match field.mode {
                HexFieldMode::Operation => {
                    field.progress = 0.22 + 0.3 * (progress * std::f32::consts::TAU).sin().abs();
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
                }
                HexFieldMode::Lattice => {}
            }
        }
    }
}

#[cfg(test)]
#[path = "capture.rs"]
mod capture;
