//! Deterministic layout and host-clock motion for the published Emergency wall.

use super::*;
use bbui_core::{UiChildren, UiKey, UiModalScopes};
use bbui_motion::MotionCurve;
use bbui_render::UiPaint;
use bevy::prelude::{Window, World};
use std::collections::HashMap;
use std::time::Duration;

const HEX_RATIO: f32 = 0.866_025_4;
const GAP: f32 = 0.05;
const SETTLE_MS: u32 = 240;
const FRAME_MS: u32 = 40;
const STRIKE_MS: u32 = 220;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmergencyOrigin {
    #[default]
    Scatter,
    Right,
    Left,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmergencyPulse {
    #[default]
    Strobe,
    Steady,
    Breathe,
    Blink,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmergencyWallOptions {
    pub viewport: [f32; 2],
    pub seed: u32,
    pub from: EmergencyOrigin,
    pub ignite_ms: u32,
    pub pulse: EmergencyPulse,
    pub elapsed: Duration,
    pub reduced_motion: bool,
    /// Optional retained GPU grain on each tile. Zero disables it.
    pub grain: f32,
    /// Optional shape-following GPU bloom on the wall tiles.
    pub bloom_strength: f32,
}

impl EmergencyWallOptions {
    pub fn new(viewport: [f32; 2]) -> Self {
        Self {
            viewport,
            seed: 1995,
            from: EmergencyOrigin::Scatter,
            ignite_ms: 2_800,
            pulse: EmergencyPulse::Strobe,
            elapsed: Duration::ZERO,
            reduced_motion: false,
            grain: 0.0,
            bloom_strength: 0.0,
        }
    }

    pub fn frame(&self) -> EmergencyWallFrame {
        if self.reduced_motion {
            return EmergencyWallFrame {
                haze: 1.0,
                dock: 1.0,
                wall_opacity: 1.0,
                brightness: 1.0,
                strobe_dark: false,
                settled: true,
            };
        }
        let elapsed = self.elapsed.as_secs_f32() * 1_000.0;
        let full = self.ignite_ms as f32 + SETTLE_MS as f32;
        let haze = MotionCurve::cubic_bezier(0.5, 0.0, 0.75, 0.0)
            .unwrap_or(MotionCurve::EaseIn)
            .sample((elapsed / full.max(1.0)).clamp(0.0, 1.0));
        let dock = MotionCurve::cubic_bezier(0.23, 1.0, 0.32, 1.0)
            .unwrap_or(MotionCurve::EaseOut)
            .sample(((elapsed - full) / STRIKE_MS as f32).clamp(0.0, 1.0));
        let settled = elapsed >= full + 400.0;
        if elapsed < full {
            return EmergencyWallFrame {
                haze,
                dock,
                wall_opacity: 1.0,
                brightness: 1.0,
                strobe_dark: false,
                settled,
            };
        }
        let phase = elapsed - full;
        let (wall_opacity, brightness, strobe_dark) = match self.pulse {
            EmergencyPulse::Strobe => (1.0, 1.0, (phase / 500.0).fract() >= 0.5),
            EmergencyPulse::Steady => (1.0, 1.0, false),
            EmergencyPulse::Breathe => {
                let cycle = (phase / 2_000.0).rem_euclid(2.0);
                let fraction = if cycle <= 1.0 { cycle } else { 2.0 - cycle };
                (
                    1.0,
                    1.0 - 0.12 * MotionCurve::EaseInOut.sample(fraction),
                    false,
                )
            }
            EmergencyPulse::Blink => (
                if (phase / 1_000.0).fract() < 0.62 {
                    1.0
                } else {
                    0.22
                },
                1.0,
                false,
            ),
        };
        EmergencyWallFrame {
            haze,
            dock,
            wall_opacity,
            brightness,
            strobe_dark,
            settled,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmergencyWallFrame {
    pub haze: f32,
    pub dock: f32,
    pub wall_opacity: f32,
    pub brightness: f32,
    pub strobe_dark: bool,
    pub settled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EmergencyWallTile {
    pub column: i32,
    pub row: i32,
    pub x: f32,
    pub y: f32,
    pub delay_ms: u32,
    pub high_opacity: f32,
    pub lit: bool,
}

impl EmergencyWallTile {
    pub fn frame(&self, options: &EmergencyWallOptions) -> EmergencyTileFrame {
        if options.reduced_motion {
            return EmergencyTileFrame {
                visible: true,
                strike_progress: 1.0,
            };
        }
        let elapsed = options.elapsed.as_secs_f32() * 1_000.0;
        let visible = elapsed >= self.delay_ms as f32;
        let strike_progress = if !visible || options.pulse == EmergencyPulse::Strobe {
            1.0
        } else {
            super::emergency_hex_strike_progress((elapsed - self.delay_ms as f32) / 1_000.0, false)
        };
        EmergencyTileFrame {
            visible,
            strike_progress,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmergencyTileFrame {
    pub visible: bool,
    pub strike_progress: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EmergencyWallLayout {
    pub tile_size: f32,
    pub tile_height: f32,
    pub tiles: Vec<EmergencyWallTile>,
}

#[derive(Clone, Copy)]
struct Mulberry32(u32);

impl Mulberry32 {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4_294_967_296.0
    }
}

/// Compute the source's centred, clipped flat-top honeycomb once per viewport,
/// seed, origin, and ignition duration. No random work is done on frame ticks.
pub fn emergency_wall_layout(options: &EmergencyWallOptions) -> EmergencyWallLayout {
    let [vw, vh] = options.viewport;
    if !vw.is_finite() || !vh.is_finite() || vw <= 0.0 || vh <= 0.0 {
        return EmergencyWallLayout {
            tile_size: 0.0,
            tile_height: 0.0,
            tiles: Vec::new(),
        };
    }
    let size = (vw / 8.2).clamp(96.0, 210.0);
    let height = size * HEX_RATIO;
    let pitch_y = height + size * GAP;
    let pitch_x = pitch_y * 3.0_f32.sqrt() * 0.5;
    let cols = ((vw / pitch_x / 2.0).ceil() as i32 + 1).min(256);
    let rows = ((vh / pitch_y / 2.0).ceil() as i32 + 1).min(256);
    let mut random = Mulberry32(options.seed);
    let mut tiles = Vec::new();
    for column in -cols..=cols {
        let drop = if column.rem_euclid(2) != 0 {
            pitch_y * 0.5
        } else {
            0.0
        };
        for row in -rows..=rows {
            let x = vw * 0.5 + column as f32 * pitch_x - size * 0.5;
            let y = vh * 0.5 + row as f32 * pitch_y + drop - height * 0.5;
            if x + size < 0.0 || y + height < 0.0 || x > vw || y > vh {
                continue;
            }
            tiles.push(EmergencyWallTile {
                column,
                row,
                x,
                y,
                delay_ms: 0,
                high_opacity: 0.95 + random.next() as f32 * 0.05,
                lit: random.next() < 0.3,
            });
        }
    }
    let seeds: Vec<_> = (0..7).map(|_| (random.next(), random.next())).collect();
    let mut scored: Vec<_> = tiles
        .iter()
        .enumerate()
        .map(|(index, tile)| {
            let nx = (tile.x + size * 0.5) as f64 / vw as f64;
            let ny = (tile.y + height * 0.5) as f64 / vh as f64;
            let score = match options.from {
                EmergencyOrigin::Scatter => {
                    let nearest = seeds
                        .iter()
                        .map(|(sx, sy)| (nx - sx).hypot((ny - sy) * vh as f64 / vw as f64))
                        .fold(f64::INFINITY, f64::min);
                    nearest * 2.4 + random.next() * 0.35
                }
                EmergencyOrigin::Left => nx + ny * 0.12 + random.next() * 0.22,
                EmergencyOrigin::Right => 1.0 - nx + ny * 0.12 + random.next() * 0.22,
                EmergencyOrigin::Center => {
                    (nx - 0.5).hypot((ny - 0.5) * 0.7) * 1.6 + ny * 0.12 + random.next() * 0.22
                }
            };
            (index, score)
        })
        .collect();
    scored.sort_by(|a, b| a.1.total_cmp(&b.1));
    let denominator = scored.len().saturating_sub(1).max(1) as f64;
    for (rank, (index, _)) in scored.into_iter().enumerate() {
        let fraction = rank as f64 / denominator;
        let delay = (options.ignite_ms as f64 * fraction.powf(0.62) / FRAME_MS as f64).round();
        tiles[index].delay_ms = (delay as u32).saturating_mul(FRAME_MS);
    }
    EmergencyWallLayout {
        tile_size: size,
        tile_height: height,
        tiles,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EmergencyTakeoverOptions {
    pub open: bool,
    pub label: String,
    pub message: Option<String>,
    pub code: Option<String>,
    pub dismissible: bool,
    /// Source CRT layer intensity. Zero disables the GPU overlay.
    pub crt_strength: f32,
    pub wall: EmergencyWallOptions,
}

impl EmergencyTakeoverOptions {
    pub fn new(viewport: [f32; 2]) -> Self {
        Self {
            open: true,
            label: "EMERGENCY".into(),
            message: None,
            code: None,
            dismissible: true,
            crt_strength: 0.0,
            wall: EmergencyWallOptions::new(viewport),
        }
    }
}

fn source_color(hex: u32) -> Rgba {
    Rgba(
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
        1.0,
    )
}

fn emergency_label(theme: &EvaTheme, text: &str, color: Rgba, size: f32) -> WidgetNode {
    let mut style = colored_style(theme, color, Rgba::TRANSPARENT, Rgba::TRANSPARENT);
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(size * theme.font_scale),
    );
    style.set(UiStyleProperty::BorderWidth, UiStyleValue::Scalar(0.0));
    style.set(UiStyleProperty::ZIndex, UiStyleValue::Integer(200));
    WidgetNode::label(text).with_style(style)
}

fn dock_size(viewport: [f32; 2]) -> [f32; 2] {
    let height: f32 = if viewport[0] >= 1050.0 { 94.0 } else { 148.0 };
    [viewport[0], height.min(viewport[1] * 0.36)]
}

/// Build the published wall and low dock for a host-owned time snapshot.
#[must_use]
pub fn emergency_takeover_source(
    theme: &EvaTheme,
    options: &EmergencyTakeoverOptions,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let [width, height] = options.wall.viewport;
    if !options.open || width <= 0.0 || height <= 0.0 || !width.is_finite() || !height.is_finite() {
        return WidgetNode::column([]);
    }
    let layout = emergency_wall_layout(&options.wall);
    let frame = options.wall.frame();
    let wall_intensity = frame.wall_opacity;
    let wide_dock = width >= 1050.0;
    let dock_height = dock_size([width, height])[1];
    let original = theme.preset == EvaPreset::Original;
    let source_original = original && theme.kind == ThemeKind::Dark;
    let stock = EvaPalette::preset(theme.preset, theme.kind);
    let ground = visuals.background.unwrap_or(
        if theme.kind == ThemeKind::Light || theme.palette.background != stock.background {
            theme.palette.background
        } else {
            source_color(0x000000)
        },
    );
    let accent =
        visuals
            .accent
            .unwrap_or(if source_original && theme.palette.danger == stock.danger {
                source_color(0xff6a55)
            } else {
                theme.palette.danger
            });
    let ink =
        visuals
            .foreground
            .unwrap_or(if source_original && theme.palette.text == stock.text {
                source_color(0xffe3dc)
            } else {
                theme.palette.text
            });
    let gutter = if let Some(accent) = visuals.accent {
        accent.with_alpha(0.12)
    } else if source_original && theme.palette.danger == stock.danger {
        source_color(0x5e0905)
    } else {
        theme.palette.danger.with_alpha(0.12)
    };
    let tiles = layout.tiles.iter().map(|tile| {
        let tile_frame = tile.frame(&options.wall);
        let visibility = f32::from(tile_frame.visible);
        let label_visibility =
            visibility * f32::from(tile.y + layout.tile_height * 0.5 <= height - dock_height + 8.0);
        let mut tile_node = emergency_hex_with(
            theme,
            &options.label,
            EmergencyHexOptions {
                size: layout.tile_size / theme.density.max(0.01),
                lit: tile.lit,
                strike_progress: Some(tile_frame.strike_progress),
                grain: options.wall.grain,
                bloom_strength: options.wall.bloom_strength,
                decorative: true,
                ..Default::default()
            },
            visuals,
        );
        if let Some(paint) = tile_node.component_mut::<bbui_render::UiPaint>() {
            let _ = crate::gpu_paint::edit_recipe(&mut paint.0, |recipe| {
                let crate::gpu_paint::EvaGpuPaint::HexTile {
                    fill,
                    fill_gradient,
                    outline,
                    mark_fill,
                    border_width,
                    ..
                } = recipe
                else {
                    return;
                };
                if frame.strobe_dark {
                    fill.3 *= 0.07;
                    if let Some(pair) = fill_gradient.as_mut() {
                        for color in pair {
                            color.3 *= 0.07;
                        }
                    }
                    *outline = accent;
                    *mark_fill = accent;
                    *border_width = if original { 4.0 } else { 1.0 };
                }
                fill.3 *= tile.high_opacity * visibility * wall_intensity;
                if let Some(pair) = fill_gradient.as_mut() {
                    for color in pair {
                        color.3 *= tile.high_opacity * visibility * wall_intensity;
                    }
                }
                outline.3 *= visibility * wall_intensity;
                mark_fill.3 *= visibility * wall_intensity;
            });
        }
        if let Some(label) = tile_node.children.first_mut()
            && let Some(style) = label.style.as_mut()
        {
            style.set(
                UiStyleProperty::Opacity,
                UiStyleValue::Scalar(label_visibility * wall_intensity),
            );
            if frame.strobe_dark {
                style.set(UiStyleProperty::Foreground, UiStyleValue::Color(accent));
            }
        }
        let mut position = UiInlineStyle::default();
        position.set(UiStyleProperty::TranslateX, UiStyleValue::Scalar(tile.x));
        position.set(UiStyleProperty::TranslateY, UiStyleValue::Scalar(tile.y));
        tile_node
            .with_key(format!("emg:tile:{}:{}", tile.column, tile.row))
            .with_style(position)
    });
    let haze_spec = radial_haze_spec(theme, visuals, frame.haze);
    let mut wall_layers = vec![
        WidgetNode::overlay([])
            .with_key("emg:haze")
            .with_width(UiLength::Px(width))
            .with_height(UiLength::Px(height))
            .with_paint(radial_haze_paint([width, height], haze_spec)),
    ];
    wall_layers.extend(tiles);
    let wall = WidgetNode::overlay(wall_layers)
        .with_key("emg:wall")
        .with_width(UiLength::Px(width))
        .with_height(UiLength::Px(height))
        .with_paint(gutter_paint(gutter, [width, height], frame));
    let title_size = if original { 20.0 } else { 13.0 };
    let jp_size = if original { 24.0 } else { 18.0 };
    let code = options.code.as_deref().unwrap_or("");
    let message = options.message.as_deref().unwrap_or("");
    let mut heading = vec![
        emergency_label(theme, "非常事態", accent, jp_size)
            .with_key("emg:jp")
            .with_font_face(theme.typography.mincho.clone()),
        emergency_label(theme, &options.label, accent, title_size)
            .with_key("emg:title")
            .with_font_face(if original {
                theme.typography.display.clone()
            } else {
                theme.typography.wide.clone()
            }),
    ];
    if !code.is_empty() {
        heading.push(
            emergency_label(theme, code, ink, 12.0)
                .with_key("emg:code")
                .with_font_face(theme.typography.mono.clone()),
        );
    }
    let mut detail = Vec::new();
    if !message.is_empty() {
        detail.push(
            emergency_label(theme, message, ink, 12.5)
                .with_key("emg:message")
                .with_font_face(theme.typography.mono.clone())
                .with_width(UiLength::Fill(1.0)),
        );
    }
    if options.dismissible {
        let mut button = WidgetNode::button("ACKNOWLEDGE")
            .with_key("modal:action:0")
            .with_width(UiLength::Px(138.0));
        let button_ink = if theme.preset == EvaPreset::Mono {
            theme.palette.background
        } else {
            ink
        };
        let mut style = colored_style(theme, button_ink, accent, accent);
        style.set(UiStyleProperty::ZIndex, UiStyleValue::Integer(200));
        button.style = Some(style);
        detail.push(button);
    }
    for control in heading.iter_mut().chain(detail.iter_mut()) {
        control
            .style
            .get_or_insert_with(UiInlineStyle::default)
            .set(UiStyleProperty::Opacity, UiStyleValue::Scalar(frame.dock));
    }
    let mut dock_layout = if wide_dock {
        UiLayoutNode::row(22.0)
    } else {
        UiLayoutNode::column(8.0)
    };
    dock_layout.translation[1] = height - dock_height;
    dock_layout.z_index = 100;
    dock_layout.padding = UiEdges {
        left: (width * 0.04).clamp(16.0, 40.0),
        top: if wide_dock { 44.0 } else { 40.0 },
        right: (width * 0.04).clamp(16.0, 40.0),
        bottom: 18.0,
    };
    let heading = WidgetNode::row(heading).with_gap(14.0);
    let detail = WidgetNode::row(detail)
        .with_gap(22.0)
        .with_width(UiLength::Fill(1.0));
    let dock = if wide_dock {
        WidgetNode::row([heading, detail])
    } else {
        WidgetNode::column([heading, detail])
    }
    .with_key("emg:dock")
    .with_layout(dock_layout)
    .with_width(UiLength::Px(width))
    .with_height(UiLength::Px(dock_height))
    .with_paint(dock_gradient_paint(ground, width, dock_height, frame.dock));
    let crt_strength = if options.crt_strength.is_finite() {
        options.crt_strength.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut layers = vec![wall];
    layers.push(
        WidgetNode::overlay([])
            .with_key("emg:brightness")
            .with_layout(UiLayoutNode {
                mode: bbui_layout::UiLayoutMode::Overlay,
                z_index: 40,
                ..Default::default()
            })
            .with_width(UiLength::Px(width))
            .with_height(UiLength::Px(height))
            .with_paint(brightness_shade_paint([width, height], frame.brightness)),
    );
    if crt_strength > 0.0 {
        let fui = theme.preset != EvaPreset::Original;
        let (scanline_alpha, vignette_alpha, inner_radius, center, radii) = if fui {
            (0.0, 0.5, 0.60, [0.5, 0.48], [0.475, 0.45])
        } else {
            (0.08, 0.45, 0.62, [0.55, 0.5], [0.5, 0.475])
        };
        layers.push(
            WidgetNode::overlay([])
                .with_key("emg:crt")
                .with_layout(UiLayoutNode {
                    mode: bbui_layout::UiLayoutMode::Overlay,
                    z_index: 60,
                    ..Default::default()
                })
                .with_width(UiLength::Px(width))
                .with_height(UiLength::Px(height))
                .with_paint(crate::gpu_paint::primitive(
                    crate::gpu_paint::EvaGpuPaint::CrtOverlay {
                        rect: ClipRect {
                            x: 0.0,
                            y: 0.0,
                            width,
                            height,
                        },
                        scanline_alpha: scanline_alpha * crt_strength,
                        vignette_alpha: vignette_alpha * crt_strength,
                        inner_radius,
                        center,
                        radii,
                    },
                ))
                .with_component(crate::gpu_paint::EvaDirectPaint),
        );
    }
    layers.push(dock);
    WidgetNode::overlay(layers)
        .with_key("emg:root")
        .with_role("alert")
        .with_accessible_name(&options.label)
        .with_layout(UiLayoutNode {
            mode: bbui_layout::UiLayoutMode::Overlay,
            clip_contents: true,
            ..Default::default()
        })
        .with_width(UiLength::Px(width))
        .with_height(UiLength::Px(height))
        .with_paint(Primitive::RoundedRect {
            rect: ClipRect {
                x: 0.0,
                y: 0.0,
                width,
                height,
            },
            radius: 0.0,
            color: ground,
        })
}

fn dock_gradient_paint(ground: Rgba, width: f32, height: f32, opacity: f32) -> Primitive {
    Primitive::LinearGradient {
        rect: ClipRect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        },
        stops: vec![
            (0.0, ground.with_alpha(0.0)),
            (0.18, ground.with_alpha(0.95 * opacity)),
            (0.34, ground.with_alpha(0.98 * opacity)),
            (1.0, ground.with_alpha(0.98 * opacity)),
        ],
    }
}

fn brightness_shade_paint(viewport: [f32; 2], brightness: f32) -> Primitive {
    Primitive::RoundedRect {
        rect: ClipRect {
            x: 0.0,
            y: 0.0,
            width: viewport[0],
            height: viewport[1],
        },
        radius: 0.0,
        color: source_color(0x000000).with_alpha((1.0 - brightness).clamp(0.0, 1.0)),
    }
}

fn gutter_paint(gutter: Rgba, viewport: [f32; 2], frame: EmergencyWallFrame) -> Primitive {
    Primitive::RoundedRect {
        rect: ClipRect {
            x: 0.0,
            y: 0.0,
            width: viewport[0],
            height: viewport[1],
        },
        radius: 0.0,
        color: gutter
            .with_alpha(gutter.3 * frame.haze * if frame.strobe_dark { 0.15 } else { 1.0 }),
    }
}

#[derive(Clone, Copy)]
struct RadialHazeSpec {
    color: Rgba,
    center: [f32; 2],
    radii: [f32; 2],
    fade_at: f32,
}

fn radial_haze_spec(theme: &EvaTheme, visuals: &EvaVisuals, opacity: f32) -> RadialHazeSpec {
    if let Some(accent) = visuals.accent {
        RadialHazeSpec {
            color: accent.with_alpha(0.22 * opacity),
            center: [0.5, 0.48],
            radii: [0.325, 0.35],
            fade_at: 0.75,
        }
    } else if theme.preset == EvaPreset::Original
        && theme.kind == ThemeKind::Dark
        && theme.palette.danger == EvaPalette::preset(theme.preset, theme.kind).danger
    {
        RadialHazeSpec {
            color: source_color(0x78100a).with_alpha(0.6 * opacity),
            center: [0.6, 0.5],
            radii: [0.4, 0.45],
            fade_at: 0.85,
        }
    } else {
        RadialHazeSpec {
            color: theme.palette.danger.with_alpha(0.22 * opacity),
            center: [0.5, 0.48],
            radii: [0.325, 0.35],
            fade_at: 0.75,
        }
    }
}

fn radial_haze_paint(viewport: [f32; 2], spec: RadialHazeSpec) -> Primitive {
    crate::gpu_paint::primitive(crate::gpu_paint::EvaGpuPaint::RadialOverlay {
        rect: ClipRect {
            x: 0.0,
            y: 0.0,
            width: viewport[0],
            height: viewport[1],
        },
        color: spec.color,
        center: spec.center,
        radii: spec.radii,
        fade_at: spec.fade_at,
    })
}

/// Mount the Emergency takeover in BBUI's window modal scope. The host owns
/// the open state and receives `ModalEvent::Action("acknowledge")` or Escape.
/// A non-dismissible takeover can still be closed programmatically.
pub fn show_emergency_takeover(
    world: &mut World,
    window: bevy::prelude::Entity,
    theme: &EvaTheme,
    options: &EmergencyTakeoverOptions,
    visuals: &EvaVisuals,
) -> Result<(), bbui::modal::ModalError> {
    let Some(window_state) = world.get::<Window>(window) else {
        return Err(bbui::modal::ModalError::MissingWindow);
    };
    let mut options = options.clone();
    options.open = true;
    options.wall.viewport = [
        window_state.resolution.width(),
        window_state.resolution.height(),
    ];
    let actions = if options.dismissible {
        vec![ModalAction::new("acknowledge", "ACKNOWLEDGE")]
    } else {
        Vec::new()
    };
    ModalDialog::new(
        &options.label,
        options.message.as_deref().unwrap_or(""),
        actions,
    )
    .with_content(emergency_takeover_source(theme, &options, visuals))
    .with_escape_dismissal(options.dismissible)
    .full_screen()
    .show(world, window)
}

struct MountedEmergencyTile {
    tile: EmergencyWallTile,
    entity: bevy::prelude::Entity,
    label: Option<bevy::prelude::Entity>,
    base_paint: Primitive,
    base_label_color: Option<Rgba>,
    label_behind_dock: bool,
    last_frame: Option<EmergencyTileFrame>,
}

/// Retained motion handle. Bind once after mounting, then advance when the
/// host clock or viewport changes. Seed/layout work stays out of the frame path.
pub struct EmergencyTakeoverHandle {
    root: bevy::prelude::Entity,
    scene: bevy::prelude::Entity,
    window: Option<bevy::prelude::Entity>,
    theme: EvaTheme,
    visuals: EvaVisuals,
    takeover: EmergencyTakeoverOptions,
    wall: bevy::prelude::Entity,
    haze: bevy::prelude::Entity,
    brightness: bevy::prelude::Entity,
    dock: bevy::prelude::Entity,
    dock_controls: Vec<bevy::prelude::Entity>,
    dock_ground: Rgba,
    dock_size: [f32; 2],
    gutter: Rgba,
    haze_spec: RadialHazeSpec,
    viewport: [f32; 2],
    tiles: Vec<MountedEmergencyTile>,
    accent: Rgba,
    original: bool,
    last_motion: Option<(Duration, EmergencyPulse, bool)>,
    last_strobe_dark: Option<bool>,
    last_wall_intensity: Option<f32>,
    last_brightness: Option<f32>,
    last_dock: Option<f32>,
}

impl EmergencyTakeoverHandle {
    pub fn bind_window(
        world: &World,
        window: bevy::prelude::Entity,
        theme: &EvaTheme,
        options: &EmergencyTakeoverOptions,
        visuals: &EvaVisuals,
    ) -> Option<Self> {
        let root = *world.get_resource::<UiModalScopes>()?.0.get(&window)?;
        let window_state = world.get::<Window>(window)?;
        let mut options = options.clone();
        options.wall.viewport = [
            window_state.resolution.width(),
            window_state.resolution.height(),
        ];
        let mut handle = Self::bind(world, root, theme, &options, visuals)?;
        handle.window = Some(window);
        Some(handle)
    }

    /// Bind a takeover that was mounted as an ordinary widget tree.
    pub fn bind(
        world: &World,
        root: bevy::prelude::Entity,
        theme: &EvaTheme,
        options: &EmergencyTakeoverOptions,
        visuals: &EvaVisuals,
    ) -> Option<Self> {
        let mut keys = HashMap::new();
        let mut pending = vec![root];
        while let Some(entity) = pending.pop() {
            if let Some(key) = world.get::<UiKey>(entity) {
                keys.insert(key.0.clone(), entity);
            }
            if let Some(children) = world.get::<UiChildren>(entity) {
                pending.extend(children.0.iter().copied());
            }
        }
        let wall = *keys.get("emg:wall")?;
        let scene = *keys.get("emg:root")?;
        let haze = *keys.get("emg:haze")?;
        let brightness = *keys.get("emg:brightness")?;
        let dock = *keys.get("emg:dock")?;
        let dock_controls = [
            "emg:jp",
            "emg:title",
            "emg:code",
            "emg:message",
            "modal:action:0",
        ]
        .into_iter()
        .filter_map(|key| keys.get(key).copied())
        .collect();
        let layout = emergency_wall_layout(&options.wall);
        let dock_height = dock_size(options.wall.viewport)[1];
        let mut tiles = Vec::with_capacity(layout.tiles.len());
        for tile in layout.tiles {
            let entity = *keys.get(&format!("emg:tile:{}:{}", tile.column, tile.row))?;
            let label = world.get::<UiChildren>(entity)?.0.first().copied();
            let base = emergency_hex_with(
                theme,
                &options.label,
                EmergencyHexOptions {
                    size: layout.tile_size / theme.density.max(0.01),
                    lit: tile.lit,
                    strike_progress: Some(1.0),
                    bloom_strength: options.wall.bloom_strength,
                    decorative: true,
                    ..Default::default()
                },
                visuals,
            );
            let label_behind_dock =
                tile.y + layout.tile_height * 0.5 > options.wall.viewport[1] - dock_height + 8.0;
            tiles.push(MountedEmergencyTile {
                tile,
                entity,
                label,
                base_paint: base.component::<bbui_render::UiPaint>()?.0.clone(),
                base_label_color: base
                    .children
                    .first()
                    .and_then(|child| child.style.as_ref())
                    .and_then(|style| match style.0.get(&UiStyleProperty::Foreground) {
                        Some(UiStyleValue::Color(color)) => Some(*color),
                        _ => None,
                    }),
                label_behind_dock,
                last_frame: None,
            });
        }
        let original = theme.preset == EvaPreset::Original;
        let source_original = original && theme.kind == ThemeKind::Dark;
        let stock = EvaPalette::preset(theme.preset, theme.kind);
        let dock_ground = visuals.background.unwrap_or(
            if theme.kind == ThemeKind::Light || theme.palette.background != stock.background {
                theme.palette.background
            } else {
                source_color(0x000000)
            },
        );
        Some(Self {
            root,
            scene,
            window: None,
            theme: theme.clone(),
            visuals: visuals.clone(),
            takeover: options.clone(),
            wall,
            haze,
            brightness,
            dock,
            dock_controls,
            dock_ground,
            dock_size: dock_size(options.wall.viewport),
            gutter: if let Some(accent) = visuals.accent {
                accent.with_alpha(0.12)
            } else if source_original && theme.palette.danger == stock.danger {
                source_color(0x5e0905)
            } else {
                theme.palette.danger.with_alpha(0.12)
            },
            haze_spec: radial_haze_spec(theme, visuals, 1.0),
            viewport: options.wall.viewport,
            tiles,
            accent: visuals.accent.unwrap_or(
                if source_original && theme.palette.danger == stock.danger {
                    source_color(0xff6a55)
                } else {
                    theme.palette.danger
                },
            ),
            original,
            last_motion: None,
            last_strobe_dark: None,
            last_wall_intensity: None,
            last_brightness: None,
            last_dock: None,
        })
    }

    pub fn advance(&mut self, world: &mut World, options: &EmergencyWallOptions) {
        let mut options = *options;
        if let Some(window) = self.window.and_then(|window| world.get::<Window>(window)) {
            options.viewport = [window.resolution.width(), window.resolution.height()];
        }
        if options.viewport != self.viewport && !self.rebuild_for_viewport(world, &options) {
            return;
        }
        let options = &options;
        let motion = (options.elapsed, options.pulse, options.reduced_motion);
        if self.last_motion == Some(motion) {
            return;
        }
        self.last_motion = Some(motion);
        let frame = options.frame();
        let strobe_changed = self.last_strobe_dark != Some(frame.strobe_dark);
        self.last_strobe_dark = Some(frame.strobe_dark);
        let wall_intensity = frame.wall_opacity;
        let intensity_changed = self.last_wall_intensity != Some(wall_intensity);
        self.last_wall_intensity = Some(wall_intensity);
        if self.last_brightness != Some(frame.brightness) {
            self.last_brightness = Some(frame.brightness);
            let paint = brightness_shade_paint(self.viewport, frame.brightness);
            if let Some(mut current) = world.get_mut::<UiPaint>(self.brightness)
                && current.0 != paint
            {
                current.0 = paint;
            }
        }
        let gutter_paint = gutter_paint(self.gutter, self.viewport, frame);
        if let Some(mut current) = world.get_mut::<UiPaint>(self.wall)
            && current.0 != gutter_paint
        {
            current.0 = gutter_paint;
        }
        let mut haze_spec = self.haze_spec;
        haze_spec.color.3 *= frame.haze;
        let haze_paint = radial_haze_paint(self.viewport, haze_spec);
        if let Some(mut current) = world.get_mut::<UiPaint>(self.haze)
            && current.0 != haze_paint
        {
            current.0 = haze_paint;
        }
        if self.last_dock != Some(frame.dock) {
            self.last_dock = Some(frame.dock);
            let paint = dock_gradient_paint(
                self.dock_ground,
                self.dock_size[0],
                self.dock_size[1],
                frame.dock,
            );
            if let Some(mut current) = world.get_mut::<UiPaint>(self.dock)
                && current.0 != paint
            {
                current.0 = paint;
            }
            for control in &self.dock_controls {
                set_opacity(world, *control, frame.dock);
            }
        }
        for mounted in &mut self.tiles {
            let tile_frame = mounted.tile.frame(options);
            if mounted.last_frame == Some(tile_frame) && !strobe_changed && !intensity_changed {
                continue;
            }
            mounted.last_frame = Some(tile_frame);
            let visibility = f32::from(tile_frame.visible);
            let mut paint = mounted.base_paint.clone();
            let _ = crate::gpu_paint::edit_recipe(&mut paint, |recipe| {
                let crate::gpu_paint::EvaGpuPaint::HexTile {
                    fill,
                    fill_gradient,
                    outline,
                    mark_fill,
                    border_width,
                    strike_progress,
                    ..
                } = recipe
                else {
                    return;
                };
                if frame.strobe_dark {
                    fill.3 *= 0.07;
                    if let Some(pair) = fill_gradient.as_mut() {
                        for color in pair {
                            color.3 *= 0.07;
                        }
                    }
                    *outline = self.accent;
                    *mark_fill = self.accent;
                    *border_width = if self.original { 4.0 } else { 1.0 };
                }
                fill.3 *= mounted.tile.high_opacity * visibility * wall_intensity;
                if let Some(pair) = fill_gradient.as_mut() {
                    for color in pair {
                        color.3 *= mounted.tile.high_opacity * visibility * wall_intensity;
                    }
                }
                outline.3 *= visibility * wall_intensity;
                mark_fill.3 *= visibility * wall_intensity;
                *strike_progress = tile_frame.strike_progress;
            });
            if let Some(mut current) = world.get_mut::<UiPaint>(mounted.entity)
                && current.0 != paint
            {
                current.0 = paint;
            }
            if let Some(label) = mounted.label
                && !mounted.label_behind_dock
                && let Some(mut style) = world.get_mut::<UiInlineStyle>(label)
            {
                let opacity = UiStyleValue::Scalar(visibility * wall_intensity);
                if style.0.get(&UiStyleProperty::Opacity) != Some(&opacity) {
                    style.set(UiStyleProperty::Opacity, opacity);
                }
                if let Some(base) = mounted.base_label_color {
                    let foreground =
                        UiStyleValue::Color(if frame.strobe_dark { self.accent } else { base });
                    if style.0.get(&UiStyleProperty::Foreground) != Some(&foreground) {
                        style.set(UiStyleProperty::Foreground, foreground);
                    }
                }
            }
        }
    }

    fn rebuild_for_viewport(&mut self, world: &mut World, wall: &EmergencyWallOptions) -> bool {
        let mut takeover = self.takeover.clone();
        takeover.wall = *wall;
        let tree = bbui_widgets::WidgetTree::new(emergency_takeover_source(
            &self.theme,
            &takeover,
            &self.visuals,
        ));
        if tree.reconcile(world, self.scene).is_err() {
            return false;
        }
        let Some(mut rebound) = Self::bind(world, self.root, &self.theme, &takeover, &self.visuals)
        else {
            return false;
        };
        rebound.window = self.window;
        *self = rebound;
        true
    }
}

fn set_opacity(world: &mut World, entity: bevy::prelude::Entity, opacity: f32) {
    if let Some(mut style) = world.get_mut::<UiInlineStyle>(entity) {
        let value = UiStyleValue::Scalar(opacity);
        if style.0.get(&UiStyleProperty::Opacity) != Some(&value) {
            style.set(UiStyleProperty::Opacity, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_dark_takeover_uses_custom_palette_and_accent() {
        let mut theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let options = EmergencyTakeoverOptions::new([640.0, 480.0]);
        let stock = emergency_takeover_source(&theme, &options, &EvaVisuals::default());
        assert!(
            matches!(stock.component::<bbui_render::UiPaint>().cloned(), Some(bbui_render::UiPaint(Primitive::RoundedRect { color, .. })) if color == source_color(0x000000))
        );

        theme.palette.background = source_color(0x123456);
        theme.palette.danger = source_color(0xab1234);
        let custom = emergency_takeover_source(&theme, &options, &EvaVisuals::default());
        assert!(
            matches!(custom.component::<bbui_render::UiPaint>().cloned(), Some(bbui_render::UiPaint(Primitive::RoundedRect { color, .. })) if color == theme.palette.background)
        );
        assert_eq!(
            radial_haze_spec(&theme, &EvaVisuals::default(), 1.0).color,
            theme.palette.danger.with_alpha(0.22)
        );

        let accent = source_color(0x32aabb);
        let visuals = EvaVisuals {
            accent: Some(accent),
            ..Default::default()
        };
        assert_eq!(
            radial_haze_spec(&theme, &visuals, 1.0).color,
            accent.with_alpha(0.22)
        );
    }

    #[test]
    fn crt_layer_is_opt_in() {
        fn contains_crt(node: &WidgetNode) -> bool {
            node.key.as_deref() == Some("emg:crt") || node.children.iter().any(contains_crt)
        }
        fn tile_effects(node: &WidgetNode) -> Option<(f32, f32)> {
            if let Some(crate::gpu_paint::EvaGpuPaint::HexTile {
                grain,
                bloom_strength,
                ..
            }) = node
                .component::<bbui_render::UiPaint>()
                .and_then(|paint| crate::gpu_paint::recipe(&paint.0))
            {
                return Some((*grain, *bloom_strength));
            }
            node.children.iter().find_map(tile_effects)
        }
        let theme = EvaTheme::default();
        let visuals = EvaVisuals::default();
        let mut options = EmergencyTakeoverOptions::new([640.0, 480.0]);
        let plain = emergency_takeover_source(&theme, &options, &visuals);
        assert!(!contains_crt(&plain));
        assert_eq!(tile_effects(&plain), Some((0.0, 0.0)));
        options.crt_strength = 1.0;
        options.wall.grain = 0.26;
        options.wall.bloom_strength = 0.55;
        let textured = emergency_takeover_source(&theme, &options, &visuals);
        assert!(contains_crt(&textured));
        assert_eq!(tile_effects(&textured), Some((0.26, 0.55)));
    }

    #[test]
    fn source_wall_layout_is_seeded_clipped_and_frame_quantized() {
        let options = EmergencyWallOptions::new([1_600.0, 900.0]);
        let first = emergency_wall_layout(&options);
        assert_eq!(first, emergency_wall_layout(&options));
        assert!(first.tiles.len() > 40 && first.tiles.len() < 200);
        assert!(first.tiles.iter().all(|tile| {
            tile.delay_ms % FRAME_MS == 0
                && tile.x + first.tile_size >= 0.0
                && tile.x <= options.viewport[0]
                && tile.y + first.tile_height >= 0.0
                && tile.y <= options.viewport[1]
        }));
        let mut other = options;
        other.seed = 2_000;
        assert_ne!(first.tiles, emergency_wall_layout(&other).tiles);
    }

    #[test]
    fn origin_moves_early_ignition_to_requested_region() {
        let mut options = EmergencyWallOptions::new([1_600.0, 900.0]);
        options.from = EmergencyOrigin::Left;
        let left = emergency_wall_layout(&options);
        options.from = EmergencyOrigin::Right;
        let right = emergency_wall_layout(&options);
        let mean_early_x = |wall: &EmergencyWallLayout| {
            let mut tiles = wall.tiles.clone();
            tiles.sort_by_key(|tile| tile.delay_ms);
            tiles.iter().take(12).map(|tile| tile.x).sum::<f32>() / 12.0
        };
        assert!(mean_early_x(&left) < mean_early_x(&right));
    }

    #[test]
    fn reduced_motion_is_fully_settled_and_steady() {
        let mut options = EmergencyWallOptions::new([1_280.0, 720.0]);
        options.reduced_motion = true;
        let frame = options.frame();
        assert!(frame.settled);
        assert_eq!(frame.dock, 1.0);
        assert!(!frame.strobe_dark);
        let wall = emergency_wall_layout(&options);
        assert!(wall.tiles.iter().all(|tile| tile.frame(&options).visible));
    }

    #[test]
    fn pulse_modes_change_only_after_ignition_settles() {
        let mut options = EmergencyWallOptions::new([1_280.0, 720.0]);
        options.elapsed = Duration::from_millis(1_000);
        for pulse in [
            EmergencyPulse::Strobe,
            EmergencyPulse::Steady,
            EmergencyPulse::Breathe,
            EmergencyPulse::Blink,
        ] {
            options.pulse = pulse;
            let frame = options.frame();
            assert_eq!(frame.brightness, 1.0);
            assert_eq!(frame.wall_opacity, 1.0);
            assert!(!frame.strobe_dark);
        }
        options.elapsed = Duration::from_millis(3_340);
        options.pulse = EmergencyPulse::Strobe;
        assert!(options.frame().strobe_dark);
        options.pulse = EmergencyPulse::Steady;
        assert_eq!(options.frame().brightness, 1.0);
        options.pulse = EmergencyPulse::Breathe;
        assert!(options.frame().brightness < 1.0);
        options.pulse = EmergencyPulse::Blink;
        assert_eq!(options.frame().wall_opacity, 1.0);
        options.elapsed = Duration::from_millis(3_800);
        assert_eq!(options.frame().wall_opacity, 0.22);
    }
}
