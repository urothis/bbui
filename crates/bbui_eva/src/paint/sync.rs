use super::*;
use crate::{
    EvaFontRole, EvaPalette, EvaPreset,
    signals::{EvaSyncView, SyncState, SyncViewKind},
};
use bbui_render::{DeferredMaterial, SharedTextRenderStyle, TextRenderStyle};
use bbui_style::ThemeKind;
use bbui_text::UI_SYMBOL_FONT_FAMILY;
use bbui_widgets::actions::measured_text_width_with_font;
use bevy_text::{FontSource, FontWeight, Justify, LetterSpacing, LineBreak, LineHeight, TextFont};

fn source_rgb(red: u8, green: u8, blue: u8) -> Rgba {
    Rgba(
        f32::from(red) / 255.0,
        f32::from(green) / 255.0,
        f32::from(blue) / 255.0,
        1.0,
    )
}

fn strip_inks(view: &EvaSyncView) -> (Rgba, Rgba, Rgba, Rgba) {
    let palette = view.theme.palette;
    match (view.theme.preset, view.theme.kind) {
        (EvaPreset::Original, ThemeKind::Dark) => (
            source_rgb(243, 215, 106),
            palette.danger,
            palette.nominal.with_alpha(0.1),
            palette.nominal.with_alpha(0.55),
        ),
        (EvaPreset::Modern, ThemeKind::Dark) => (
            source_rgb(138, 115, 63),
            palette.danger,
            source_rgb(31, 31, 35),
            source_rgb(113, 113, 123),
        ),
        (EvaPreset::Mono, ThemeKind::Dark) => (
            source_rgb(95, 95, 95),
            source_rgb(255, 255, 255),
            source_rgb(26, 26, 26),
            source_rgb(95, 95, 95),
        ),
        _ => (
            palette.caution,
            palette.danger,
            palette.nominal.with_alpha(0.1),
            palette.nominal.with_alpha(0.55),
        ),
    }
}

#[derive(Clone, Copy)]
struct DiagnosticInks {
    labels: Rgba,
    trace: Rgba,
    band: Rgba,
    scan: Rgba,
}

fn diagnostic_inks(view: &EvaSyncView) -> DiagnosticInks {
    let theme = &view.theme;
    let palette = theme.palette;
    // Keep the episode colors for the unmodified dark preset. Scoped palette
    // overrides and every light preset follow the host's semantic colors.
    if theme.preset == EvaPreset::Original
        && theme.kind == ThemeKind::Dark
        && palette == EvaPalette::preset(EvaPreset::Original, ThemeKind::Dark)
    {
        DiagnosticInks {
            labels: Rgba(1.0, 0.38, 0.04, 1.0),
            trace: Rgba(0.78, 0.98, 0.91, 1.0),
            band: Rgba(0.38, 0.36, 0.12, 0.48),
            scan: Rgba(0.98, 0.07, 0.06, 0.95),
        }
    } else {
        DiagnosticInks {
            labels: palette.caution,
            trace: palette.nominal,
            band: palette.raised.with_alpha(0.75),
            scan: palette.danger,
        }
    }
}

/// Split a linear history segment where it crosses either limit edge.
/// The fixed array avoids allocating per sample during a changed snapshot.
fn strip_limit_splits(from: f32, to: f32, threshold: f32) -> ([f32; 4], usize) {
    let mut points = [0.0, 1.0, 1.0, 1.0];
    let mut len = 2;
    let delta = to - from;
    if delta.abs() > f32::EPSILON {
        for edge in [-threshold, threshold] {
            let t = (edge - from) / delta;
            if t > 0.0 && t < 1.0 {
                points[len] = t;
                len += 1;
            }
        }
    }
    points[..len].sort_by(f32::total_cmp);
    (points, len)
}

fn lost_tag_opacity(time_seconds: f64, reduced_motion: bool) -> f32 {
    if !reduced_motion && time_seconds.rem_euclid(1.0) >= 0.63 {
        0.22
    } else {
        1.0
    }
}

fn sync_line(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    from: [f32; 2],
    to: [f32; 2],
    color: Rgba,
    width: f32,
) {
    output.push(item(
        clip,
        z,
        Primitive::Line {
            from,
            to,
            color,
            width,
        },
    ));
}

#[derive(Clone, Copy)]
#[repr(usize)]
enum SyncTextRole {
    Caption,
    CaptionJp,
    Unit,
    Channel,
    Number,
    Value,
    Tag,
}

#[derive(Clone, Component)]
struct SyncTextStyles {
    typography: crate::EvaTypography,
    preset: EvaPreset,
    font_scale: f32,
    styles: [SharedTextRenderStyle; 7],
}

impl SyncTextStyles {
    fn new(theme: &crate::EvaTheme) -> Self {
        const ROLES: [SyncTextRole; 7] = [
            SyncTextRole::Caption,
            SyncTextRole::CaptionJp,
            SyncTextRole::Unit,
            SyncTextRole::Channel,
            SyncTextRole::Number,
            SyncTextRole::Value,
            SyncTextRole::Tag,
        ];
        Self {
            typography: theme.typography.clone(),
            preset: theme.preset,
            font_scale: theme.font_scale,
            styles: std::array::from_fn(|index| {
                SharedTextRenderStyle::new(sync_text_style(theme, ROLES[index]))
            }),
        }
    }

    fn matches(&self, theme: &crate::EvaTheme) -> bool {
        self.preset == theme.preset
            && self.font_scale == theme.font_scale
            && self.typography == theme.typography
    }

    fn get(&self, role: SyncTextRole) -> SharedTextRenderStyle {
        self.styles[role as usize].clone()
    }
}

#[derive(Component)]
struct SyncHeaderWidths {
    caption: Option<String>,
    caption_jp: Option<String>,
    unit: Option<String>,
    caption_width: f32,
    unit_width: f32,
    channel_labels: Vec<String>,
    channel_width: f32,
}

impl SyncHeaderWidths {
    fn matches(&self, view: &EvaSyncView, unit: &Option<String>) -> bool {
        self.caption == view.caption
            && self.caption_jp == view.caption_jp
            && self.unit == *unit
            && self.channel_labels.len() == view.model.channels.len()
            && self
                .channel_labels
                .iter()
                .zip(&view.model.channels)
                .all(|(cached, channel)| cached == &channel.label)
    }
}

fn sync_label_gutter(rect_width: f32, measured_width: f32, show_labels: bool) -> f32 {
    if !show_labels {
        return 0.0;
    }
    (measured_width + 12.0)
        .max(68.0)
        .min((rect_width - 110.0).max(68.0))
}

#[derive(Clone, Copy)]
struct SyncPlotGeometry {
    rect: ClipRect,
    label_gutter: f32,
}

fn measure_sync_header_width(
    world: &mut World,
    styles: &SyncTextStyles,
    role: SyncTextRole,
    text: Option<&str>,
) -> f32 {
    let Some(text) = text else { return 0.0 };
    let style = &styles.styles[role as usize];
    let Some(font) = &style.font else { return 0.0 };
    measured_text_width_with_font(
        world,
        None,
        text,
        font,
        style.letter_spacing,
        match font.font_size {
            bevy_text::FontSize::Px(size) => size,
            _ => return 0.0,
        },
    )
}

fn sync_text_style(theme: &crate::EvaTheme, role: SyncTextRole) -> TextRenderStyle {
    let fui = theme.preset != EvaPreset::Original;
    let (face_role, size, spacing) = match (role, fui) {
        (SyncTextRole::Caption, false) => (EvaFontRole::Action, 12.0, 1.2),
        (SyncTextRole::Caption, true) => (EvaFontRole::Wide, 10.0, 1.4),
        (SyncTextRole::CaptionJp, _) => (EvaFontRole::Mincho, 10.0, 0.4),
        (SyncTextRole::Unit, false) => (EvaFontRole::Action, 10.0, 1.0),
        (SyncTextRole::Unit, true) => (EvaFontRole::Wide, 9.0, 1.08),
        (SyncTextRole::Channel, false) => (EvaFontRole::Action, 12.0, 0.72),
        (SyncTextRole::Channel, true) => (EvaFontRole::Wide, 11.0, 0.88),
        (SyncTextRole::Number, false) => (EvaFontRole::Mono, 11.0, 0.0),
        (SyncTextRole::Number, true) => (EvaFontRole::Mono, 10.0, 0.0),
        (SyncTextRole::Value, false) => (EvaFontRole::Mono, 15.0, 0.0),
        (SyncTextRole::Value, true) => (EvaFontRole::Mono, 13.0, 0.0),
        (SyncTextRole::Tag, false) => (EvaFontRole::Action, 12.0, 0.96),
        (SyncTextRole::Tag, true) => (EvaFontRole::Wide, 10.0, 1.2),
    };
    let face = theme.typography.face(face_role);
    let font_source = FontSource::list([
        FontSource::Family(face.family.clone().into()),
        FontSource::Family(
            theme
                .typography
                .face(EvaFontRole::Mincho)
                .family
                .clone()
                .into(),
        ),
        FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
    ]);
    TextRenderStyle {
        font: Some(TextFont {
            font: font_source,
            weight: FontWeight(face.weight),
            ..TextFont::from_font_size(size * theme.font_scale)
        }),
        line_height: Some(LineHeight::RelativeToFont(1.0)),
        letter_spacing: LetterSpacing::Px(spacing * theme.font_scale),
        justify: Justify::Left,
        line_break: LineBreak::NoWrap,
        effect: None,
        horizontal_scale: 1.0,
        transform: None,
    }
}

fn sync_text(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    origin: [f32; 2],
    text: impl Into<String>,
    color: Rgba,
    typeface: (&SyncTextStyles, SyncTextRole),
) {
    output.push(item(
        clip,
        z,
        Primitive::TextShared {
            origin,
            text: text.into(),
            color,
            max_width: (clip.x + clip.width - origin[0]).max(1.0),
            wrap: false,
            style: typeface.0.get(typeface.1),
        },
    ));
}

fn sync_text_bounded(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    origin: [f32; 2],
    text: impl Into<String>,
    color: Rgba,
    typeface: (&SyncTextStyles, SyncTextRole, f32),
) {
    output.push(item(
        clip,
        z,
        Primitive::TextShared {
            origin,
            text: text.into(),
            color,
            max_width: typeface.2.max(1.0),
            wrap: false,
            style: typeface.0.get(typeface.1),
        },
    ));
}

fn alarm_text(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    origin: [f32; 2],
    text: &str,
    color: Rgba,
    typeface: (&crate::EvaTheme, f32, EvaFontRole, f32),
) {
    let (theme, size, role, max_width) = typeface;
    let face = theme.typography.face(role);
    output.push(item(
        clip,
        z,
        Primitive::TextWrapped {
            origin,
            text: text.to_owned(),
            color,
            max_width,
            wrap: false,
            style: Some(TextRenderStyle {
                font: Some(TextFont {
                    font: FontSource::list([
                        FontSource::Family(face.family.clone().into()),
                        FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
                    ]),
                    weight: FontWeight(face.weight),
                    ..TextFont::from_font_size(size * theme.font_scale)
                }),
                line_height: Some(LineHeight::RelativeToFont(1.0)),
                letter_spacing: LetterSpacing::Px(
                    size * if role == EvaFontRole::Mincho {
                        0.12
                    } else {
                        0.08
                    },
                ),
                justify: Justify::Left,
                line_break: LineBreak::NoWrap,
                effect: None,
                horizontal_scale: 1.0,
                transform: None,
            }),
        },
    ));
}

fn sync_curve(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    points: [[f32; 2]; 4],
    color: Rgba,
    gradient: Option<[Rgba; 2]>,
) {
    output.push(item(
        clip,
        z,
        if let Some([start_color, end_color]) = gradient {
            Primitive::BezierGradient {
                points,
                width: 2.0,
                start_color,
                end_color,
            }
        } else {
            Primitive::Bezier {
                points,
                width: 2.0,
                color,
            }
        },
    ));
}

fn channel_color(view: &EvaSyncView, index: usize) -> Rgba {
    let channel = &view.model.channels[index];
    channel.color.unwrap_or_else(|| {
        if channel.offset_degrees.abs() > view.model.threshold_degrees {
            view.theme.palette.danger
        } else if channel.offset_degrees.abs() > view.model.threshold_degrees * 0.5 {
            view.theme.palette.caution
        } else {
            view.theme.palette.tone(channel.tone)
        }
    })
}

pub(crate) fn paint_eva_sync_view(paint: &mut PaintEntityContext<'_>) {
    let Some(source_view) = paint.world.get::<EvaSyncView>(paint.entity) else {
        return;
    };
    let themed = crate::themed_for_entity(paint.world, paint.entity, source_view);
    let view = themed.as_ref().unwrap_or(source_view);
    if view.validate().is_err() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width < 160.0
        || rect.height < 110.0
    {
        return;
    }
    let clip = paint.clip;
    let z = paint.z;
    let reduced_motion = paint
        .world
        .get_resource::<bbui_style::UiReducedMotion>()
        .is_some_and(|state| state.0);
    let cached_styles = paint.world.get::<SyncTextStyles>(paint.entity);
    let new_styles = cached_styles
        .filter(|styles| styles.matches(&view.theme))
        .is_none()
        .then(|| SyncTextStyles::new(&view.theme));
    let Some(styles) = new_styles.as_ref().or(cached_styles) else {
        return;
    };
    let unit = view.unit_text();
    let header_matches = new_styles.is_none()
        && paint
            .world
            .get::<SyncHeaderWidths>(paint.entity)
            .is_some_and(|header| header.matches(view, &unit));
    let new_header = if header_matches {
        None
    } else {
        let styles = styles.clone();
        let caption = view.caption.clone();
        let caption_jp = view.caption_jp.clone();
        let channel_labels: Vec<String> = view
            .model
            .channels
            .iter()
            .map(|channel| channel.label.clone())
            .collect();
        Some(SyncHeaderWidths {
            caption_width: measure_sync_header_width(
                paint.world,
                &styles,
                SyncTextRole::Caption,
                caption.as_deref(),
            ),
            unit_width: measure_sync_header_width(
                paint.world,
                &styles,
                SyncTextRole::Unit,
                unit.as_deref(),
            ),
            channel_width: channel_labels
                .iter()
                .map(|label| {
                    measure_sync_header_width(
                        paint.world,
                        &styles,
                        SyncTextRole::Channel,
                        Some(label),
                    )
                })
                .fold(0.0, f32::max),
            channel_labels,
            caption,
            caption_jp,
            unit: unit.clone(),
        })
    };
    let Some(source_view) = paint.world.get::<EvaSyncView>(paint.entity) else {
        return;
    };
    let themed = crate::themed_for_entity(paint.world, paint.entity, source_view);
    let view = themed.as_ref().unwrap_or(source_view);
    let cached_styles = paint.world.get::<SyncTextStyles>(paint.entity);
    let Some(styles) = new_styles.as_ref().or(cached_styles) else {
        return;
    };
    let cached_header = paint.world.get::<SyncHeaderWidths>(paint.entity);
    let Some(header) = new_header.as_ref().or(cached_header) else {
        return;
    };
    let output = &mut *paint.output;
    let palette = view.theme.palette;
    output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect,
            radius: view.theme.corner_radius,
            color: palette.surface,
        },
    ));
    output.push(item(
        clip,
        z + 1,
        Primitive::RoundedBorder {
            rect,
            radius: view.theme.corner_radius,
            width: view.theme.border_width,
            color: palette.border,
        },
    ));
    let unit_display_width = header.unit_width.min(rect.width * 0.3);
    let unit_x = rect.x + rect.width - unit_display_width - 9.0;
    let caption_jp_limit = if unit.is_some() {
        unit_x - 24.0
    } else {
        rect.x + rect.width - 24.0
    };
    let caption_jp_x = (rect.x + (header.caption_width + 30.0).max(145.0))
        .min(caption_jp_limit)
        .max(rect.x + 24.0);
    if let Some(caption) = &view.caption {
        let next_x = if view.caption_jp.is_some() {
            caption_jp_x
        } else if unit.is_some() {
            unit_x
        } else {
            rect.x + rect.width - 9.0
        };
        sync_text_bounded(
            output,
            clip,
            z + 3,
            [rect.x + 10.0, rect.y + 7.0],
            caption.clone(),
            palette.muted,
            (styles, SyncTextRole::Caption, next_x - rect.x - 20.0),
        );
    }
    if let Some(caption_jp) = &view.caption_jp {
        sync_text_bounded(
            output,
            clip,
            z + 3,
            [caption_jp_x, rect.y + 7.0],
            caption_jp.clone(),
            palette.muted,
            (
                styles,
                SyncTextRole::CaptionJp,
                if unit.is_some() {
                    unit_x - caption_jp_x - 8.0
                } else {
                    rect.x + rect.width - caption_jp_x - 9.0
                },
            ),
        );
    }
    if let Some(unit) = &unit {
        sync_text_bounded(
            output,
            clip,
            z + 3,
            [unit_x, rect.y + 7.0],
            unit.clone(),
            palette.muted,
            (styles, SyncTextRole::Unit, unit_display_width),
        );
    }
    let heading_height = if view.caption.is_some() || view.caption_jp.is_some() || unit.is_some() {
        29.0
    } else {
        10.0
    };
    // Source labels fit in a 68 px gutter. Longer host labels get a measured
    // gutter, bounded so the plot keeps useful width on a compact card.
    let label_gutter = sync_label_gutter(rect.width, header.channel_width, view.show_labels);
    let plot = ClipRect {
        x: rect.x
            + if view.show_labels {
                label_gutter + 10.0
            } else {
                12.0
            },
        y: rect.y + heading_height,
        width: (rect.width
            - if view.show_labels {
                label_gutter + 30.0
            } else {
                24.0
            })
        .max(1.0),
        height: (rect.height
            - heading_height
            - if view.show_scale || view.show_time_axis {
                24.0
            } else {
                12.0
            })
        .max(1.0),
    };
    match view.kind {
        SyncViewKind::PhasePlot => {
            paint_phase_plot(output, clip, z, view, plot, label_gutter, styles)
        }
        SyncViewKind::OffsetStrips => paint_offset_strips(
            output,
            clip,
            z,
            view,
            SyncPlotGeometry {
                rect: plot,
                label_gutter,
            },
            reduced_motion,
            styles,
        ),
        SyncViewKind::Scope => paint_scope(output, clip, z, view, plot, reduced_motion, styles),
        SyncViewKind::Diagnostic => {
            paint_diagnostic(output, clip, z, view, plot, reduced_motion, styles)
        }
    }
    if let Some(styles) = new_styles {
        paint.world.entity_mut(paint.entity).insert(styles);
    }
    if let Some(header) = new_header {
        paint.world.entity_mut(paint.entity).insert(header);
    }
}

/// Episode 13's five independent vertical neural traces. Each channel is one
/// retained GPU material; only the shared scan and host snapshot change.
fn paint_diagnostic(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    view: &EvaSyncView,
    plot: ClipRect,
    reduced_motion: bool,
    styles: &SyncTextStyles,
) {
    let count = view.model.channels.len().min(5);
    if count == 0 {
        return;
    }
    let cell_width = plot.width / count as f32;
    let inks = diagnostic_inks(view);
    for tick in 0..=20 {
        let y = plot.y + 28.0 + (plot.height - 35.0) * tick as f32 / 20.0;
        sync_line(
            output,
            clip,
            z + 3,
            [plot.x + 2.0, y],
            [plot.x + if tick % 5 == 0 { 17.0 } else { 10.0 }, y],
            inks.labels,
            1.0,
        );
    }
    for (index, channel) in view.model.channels.iter().take(count).enumerate() {
        let left = plot.x + index as f32 * cell_width;
        output.push(item(
            clip,
            z + 1,
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: left + cell_width * 0.72,
                    y: plot.y,
                    width: cell_width * 0.23,
                    height: plot.height,
                },
                radius: 0.0,
                color: inks.band,
            },
        ));
        sync_text_bounded(
            output,
            clip,
            z + 5,
            [left + 7.0, plot.y + 7.0],
            channel.label.clone(),
            inks.labels,
            (styles, SyncTextRole::Channel, cell_width - 14.0),
        );
        let trace_rect = ClipRect {
            x: left + 8.0,
            y: plot.y + 28.0,
            width: cell_width - 16.0,
            height: (plot.height - 35.0).max(1.0),
        };
        let frequency =
            channel.frequency_hz.unwrap_or(view.model.reference_hz) / view.model.reference_hz;
        let jitter = if reduced_motion {
            0.0
        } else {
            channel.noise_degrees * 0.01
        };
        output.push(item(
            clip,
            z + 4,
            Primitive::DeferredMaterial {
                rect: trace_rect,
                payload: DeferredMaterial::new(
                    crate::gpu::scope::ScopeTraceMaterial::new(
                        channel.offset_degrees.to_radians(),
                        frequency,
                        channel.amplitude,
                        0.0,
                        0.0,
                        view.model.scope_time_seconds as f32,
                        index,
                        jitter,
                        channel.color.unwrap_or(inks.trace),
                        channel.color.unwrap_or(inks.trace),
                    )
                    .vertical(),
                ),
            },
        ));
    }
    let scan_fraction = if reduced_motion {
        0.29
    } else {
        (0.29 + view.model.scope_time_seconds as f32 * 0.35).fract()
    };
    let scan_y = plot.y + 28.0 + (plot.height - 35.0) * scan_fraction;
    sync_line(
        output,
        clip,
        z + 6,
        [plot.x, scan_y],
        [plot.x + plot.width, scan_y],
        inks.scan,
        2.0,
    );
}

/// Reference math for verifying the published Scope phase, height, and noise.
/// Production traces evaluate the same 240 sample positions in a GPU material.
#[derive(Clone, Copy)]
struct ScopeTraceMotion {
    loss: f32,
    loss_phase: f32,
    noise_time: f64,
    channel_index: usize,
    jitter: f32,
}

impl ScopeTraceMotion {
    const NONE: Self = Self {
        loss: 0.0,
        loss_phase: 0.0,
        noise_time: 0.0,
        channel_index: 0,
        jitter: 0.0,
    };

    fn new(loss: f32, time_seconds: f64, channel_index: usize, jitter: f32) -> Self {
        let loss_phase = if loss > 0.0 {
            (time_seconds * (1.1 + channel_index as f64 * 0.37)).rem_euclid(std::f64::consts::TAU)
                as f32
                + channel_index as f32
        } else {
            0.0
        };
        Self {
            loss,
            loss_phase,
            noise_time: if jitter > 0.0 {
                time_seconds * 24.0
            } else {
                0.0
            },
            channel_index,
            jitter,
        }
    }
}

/// Published `vnoise(j * 0.9 + t * 24, channel + 31)` and its slope.
/// The slope keeps the retained cubic trace tangent continuous between samples.
#[cfg(test)]
fn source_scope_noise(position: f64, channel_index: usize) -> (f64, f64) {
    let base = position.floor();
    let fraction = position - base;
    let seed = (channel_index + 31) as f64 * 57.3;
    let hash = |sample: f64| {
        let value = ((sample + seed) * 127.1 + 311.7).sin() * 43_758.545_3;
        value - value.floor()
    };
    let a = hash(base);
    let b = hash(base + 1.0);
    let smooth = fraction * fraction * (3.0 - 2.0 * fraction);
    let slope = 6.0 * fraction * (1.0 - fraction);
    ((a + (b - a) * smooth) * 2.0 - 1.0, (b - a) * slope * 2.0)
}

#[cfg(test)]
fn scope_sample(
    screen: ClipRect,
    x: f32,
    offset_degrees: f32,
    frequency_ratio: f32,
    amplitude: f32,
    motion: ScopeTraceMotion,
) -> (f32, f32) {
    let reference_phase = (x * 4.0 - 2.0) * std::f32::consts::TAU;
    let phase = reference_phase * frequency_ratio + offset_degrees.to_radians();
    let phase_rate = 4.0 * std::f32::consts::TAU * frequency_ratio;
    let (sine, cosine) = phase.sin_cos();
    let (loss_sine, loss_cosine) = if motion.loss > 0.0 {
        let loss_phase = 3.0 * reference_phase * frequency_ratio + motion.loss_phase;
        loss_phase.sin_cos()
    } else {
        (0.0, 0.0)
    };
    let (noise, noise_slope) = if motion.jitter > 0.0 {
        source_scope_noise(
            x as f64 * 239.0 * 0.9 + motion.noise_time,
            motion.channel_index,
        )
    } else {
        (0.0, 0.0)
    };
    let value = amplitude * sine + motion.loss * 0.34 * loss_sine + motion.jitter * noise as f32;
    let derivative = amplitude * cosine * phase_rate
        + motion.loss * 0.34 * loss_cosine * 3.0 * phase_rate
        + motion.jitter * (noise_slope * 239.0 * 0.9) as f32;
    let height = screen.height * 0.37;
    (
        screen.y + screen.height * 0.5 - value.clamp(-1.25, 1.25) * height,
        if value.abs() >= 1.25 {
            0.0
        } else {
            -derivative * height
        },
    )
}

fn paint_scope(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    view: &EvaSyncView,
    plot: ClipRect,
    reduced_motion: bool,
    styles: &SyncTextStyles,
) {
    let palette = view.theme.palette;
    let screen = ClipRect {
        x: plot.x,
        y: plot.y,
        width: plot.width,
        height: plot.height - 12.0,
    };
    if view.show_grid {
        for division in 0..=8 {
            let x = screen.x + screen.width * division as f32 / 8.0;
            sync_line(
                output,
                clip,
                z + 2,
                [x, screen.y],
                [x, screen.y + screen.height],
                palette.grid,
                1.0,
            );
        }
        for division in 0..=4 {
            let y = screen.y + screen.height * division as f32 / 4.0;
            sync_line(
                output,
                clip,
                z + 2,
                [screen.x, y],
                [screen.x + screen.width, y],
                palette.grid,
                1.0,
            );
        }
    }
    let trace = |output: &mut Vec<DrawItem>,
                 offset: f32,
                 frequency: f32,
                 amplitude: f32,
                 motion: ScopeTraceMotion,
                 color: Rgba,
                 gradient: Option<[Rgba; 2]>| {
        let [start_color, end_color] = gradient.unwrap_or([color, color]);
        output.push(item(
            clip,
            z + 4,
            Primitive::DeferredMaterial {
                rect: screen,
                payload: DeferredMaterial::new(crate::gpu::scope::ScopeTraceMaterial::new(
                    offset.to_radians(),
                    frequency,
                    amplitude,
                    motion.loss,
                    motion.loss_phase,
                    motion.noise_time as f32,
                    motion.channel_index,
                    motion.jitter,
                    start_color,
                    end_color,
                )),
            },
        ));
    };
    if view.show_reference {
        trace(
            output,
            0.0,
            1.0,
            1.0,
            ScopeTraceMotion::NONE,
            palette.muted.with_alpha(0.65),
            None,
        );
    }
    for (index, channel) in view.model.channels.iter().enumerate() {
        trace(
            output,
            channel.offset_degrees,
            channel.frequency_hz.unwrap_or(view.model.reference_hz) / view.model.reference_hz,
            channel.amplitude,
            ScopeTraceMotion::new(
                view.model.scope_loss,
                view.model.scope_time_seconds,
                index,
                if view.model.scope_controlled {
                    0.0
                } else {
                    (channel.noise_degrees * 0.01).min(0.06)
                },
            ),
            channel_color(view, index),
            channel.gradient,
        );
    }
    if view.show_scale {
        for (division, label) in [
            (0, "−360"),
            (2, "−180"),
            (4, "±0"),
            (6, "+180"),
            (8, "+360"),
        ] {
            let x = screen.x + screen.width * division as f32 / 8.0;
            let offset = match division {
                0 => 0.0,
                8 => 36.0,
                _ => 15.0,
            };
            sync_text(
                output,
                clip,
                z + 5,
                [x - offset, screen.y + screen.height + 4.0],
                label,
                palette.muted,
                (styles, SyncTextRole::Number),
            );
        }
    }
    if let Some(alarm) = &view.alarm
        && view
            .model
            .channels
            .iter()
            .any(|channel| channel.offset_degrees.abs() > view.model.threshold_degrees)
    {
        // Source scope geometry is 480 units wide. Keep its alarm proportion
        // when the native panel is embedded in a narrower Sync Block.
        let scale = screen.width / 480.0;
        let blink = if reduced_motion || view.model.scope_time_seconds.rem_euclid(1.0) < 0.63 {
            1.0
        } else {
            0.22
        };
        let plate = ClipRect {
            x: screen.x + 12.0 * scale,
            y: screen.y + 12.0 * scale,
            width: 182.0 * scale,
            height: 50.0 * scale,
        };
        output.push(item(
            clip,
            z + 6,
            Primitive::RoundedRect {
                rect: plate,
                radius: 0.0,
                color: palette.danger.with_alpha(blink),
            },
        ));
        alarm_text(
            output,
            clip,
            z + 7,
            [plate.x + 10.0 * scale, plate.y + 3.0 * scale],
            alarm,
            palette.surface.with_alpha(blink),
            (
                &view.theme,
                22.0 * scale,
                EvaFontRole::Action,
                plate.width - 20.0 * scale,
            ),
        );
        if let Some(alarm_jp) = &view.alarm_jp {
            alarm_text(
                output,
                clip,
                z + 7,
                [plate.x + 10.0 * scale, plate.y + 24.0 * scale],
                alarm_jp,
                palette.surface.with_alpha(blink),
                (
                    &view.theme,
                    16.0 * scale,
                    EvaFontRole::Mincho,
                    plate.width - 20.0 * scale,
                ),
            );
        }
    }
}

fn paint_phase_plot(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    view: &EvaSyncView,
    plot: ClipRect,
    label_gutter: f32,
    styles: &SyncTextStyles,
) {
    let palette = view.theme.palette;
    let center = plot.x + plot.width * 0.5;
    let axis_y = plot.y + plot.height - 12.0;
    if view.show_limit {
        let half = plot.width * 0.5 * view.model.threshold_degrees / view.model.range_degrees;
        output.push(item(
            clip,
            z + 2,
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: center - half,
                    y: axis_y - 10.0,
                    width: half * 2.0,
                    height: 10.0,
                },
                radius: 0.0,
                color: palette.live.with_alpha(0.075),
            },
        ));
        for x in [center - half, center + half] {
            sync_line(
                output,
                clip,
                z + 3,
                [x, axis_y - 10.0],
                [x, axis_y + 6.0],
                palette.caution.with_alpha(0.6),
                1.0,
            );
        }
    }
    sync_line(
        output,
        clip,
        z + 4,
        [plot.x, axis_y],
        [plot.x + plot.width, axis_y],
        palette.muted,
        1.0,
    );
    let count = view.model.channels.len();
    let row_height = if count > 1 {
        ((axis_y - plot.y - 54.0) / (count - 1) as f32).clamp(5.0, 24.0)
    } else {
        0.0
    };
    for (index, channel) in view.model.channels.iter().enumerate() {
        let start_y = plot.y + 8.0 + index as f32 * row_height;
        let end_x = center
            + (channel.offset_degrees / view.model.range_degrees).clamp(-1.0, 1.0)
                * plot.width
                * 0.5;
        let color = channel_color(view, index);
        if view.show_labels {
            sync_text_bounded(
                output,
                clip,
                z + 6,
                [plot.x - label_gutter, start_y - 6.0],
                channel.label.clone(),
                color,
                (styles, SyncTextRole::Channel, label_gutter - 8.0),
            );
        }
        let source_lead = if view.show_labels {
            label_gutter + 16.0
        } else {
            16.0
        };
        let bend = (150.0 + index as f32 * 6.0 - source_lead) / (470.0 - source_lead);
        let bend_x = plot.x + plot.width * bend;
        for (from, to, gradient) in [
            ([plot.x, start_y], [bend_x, start_y], channel.gradient),
            ([bend_x, start_y], [end_x, axis_y], channel.gradient),
        ] {
            let dx = (to[0] - from[0]) / 3.0;
            let dy = (to[1] - from[1]) / 3.0;
            sync_curve(
                output,
                clip,
                z + 5,
                [
                    from,
                    [from[0] + dx, from[1] + dy],
                    [to[0] - dx, to[1] - dy],
                    to,
                ],
                color,
                gradient,
            );
        }
        output.push(item(
            clip,
            z + 6,
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: end_x - 3.5,
                    y: axis_y - 3.5,
                    width: 7.0,
                    height: 7.0,
                },
                radius: 0.0,
                color,
            },
        ));
    }
    if view.show_scale {
        let step: f32 = if view.model.range_degrees <= 60.0 {
            10.0
        } else if view.model.range_degrees <= 120.0 {
            15.0
        } else {
            30.0
        };
        let mut value = -view.model.range_degrees;
        while value <= view.model.range_degrees + 0.001 {
            let x = center + value / view.model.range_degrees * plot.width * 0.5;
            let major = (value / (step * 2.0)).round() * step * 2.0;
            let major = (value - major).abs() < 0.001;
            let length = if value.abs() < 0.001 {
                10.0
            } else if major {
                7.0
            } else {
                4.0
            };
            sync_line(
                output,
                clip,
                z + 5,
                [x, axis_y],
                [x, axis_y + length],
                palette.muted,
                1.0,
            );
            if major {
                sync_text(
                    output,
                    clip,
                    z + 6,
                    [x - 14.0, axis_y + 10.0],
                    if value.abs() < 0.001 {
                        "±0".into()
                    } else {
                        format!("{value:+.0}")
                    },
                    palette.muted,
                    (styles, SyncTextRole::Number),
                );
            }
            value += step;
        }
    }
}

fn paint_offset_strips(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    view: &EvaSyncView,
    geometry: SyncPlotGeometry,
    reduced_motion: bool,
    styles: &SyncTextStyles,
) {
    let SyncPlotGeometry {
        rect: plot,
        label_gutter,
    } = geometry;
    let palette = view.theme.palette;
    let (in_ink, out_ink, band_fill, band_edge) = strip_inks(view);
    let count = view.model.channels.len();
    let row_height = plot.height / count as f32;
    let compact = plot.width < 462.0;
    let lost_opacity = lost_tag_opacity(view.model.scope_time_seconds, reduced_motion);
    let tag_width = if view.show_tags {
        if compact { 56.0 } else { 174.0 }
    } else {
        0.0
    };
    let history_width =
        (plot.width - if view.show_values { 72.0 } else { 0.0 } - tag_width).max(1.0);
    for (index, channel) in view.model.channels.iter().enumerate() {
        let row_top = plot.y + index as f32 * row_height;
        let baseline = row_top + row_height * 0.5;
        let amplitude = (row_height * (18.0 / 46.0)).min(18.0);
        let band_half = amplitude * (view.model.threshold_degrees / view.model.range_degrees);
        let map_y = |offset: f32| {
            baseline - (offset / view.model.range_degrees).clamp(-1.0, 1.0) * amplitude
        };
        let color = channel_color(view, index);
        output.push(item(
            clip,
            z + 1,
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: plot.x,
                    y: baseline - band_half,
                    width: history_width,
                    height: band_half * 2.0,
                },
                radius: 0.0,
                color: band_fill,
            },
        ));
        for y in [baseline - band_half, baseline + band_half] {
            sync_line(
                output,
                clip,
                z + 2,
                [plot.x, y],
                [plot.x + history_width, y],
                band_edge.with_alpha(band_edge.3 * 0.5),
                1.0,
            );
        }
        output.push(item(
            clip,
            z + 2,
            Primitive::RoundedBorder {
                rect: ClipRect {
                    x: plot.x,
                    y: baseline - amplitude,
                    width: history_width,
                    height: amplitude * 2.0,
                },
                radius: 0.0,
                width: 1.0,
                color: palette.border.with_alpha(0.34),
            },
        ));
        sync_line(
            output,
            clip,
            z + 2,
            [plot.x, baseline],
            [plot.x + history_width, baseline],
            palette.grid,
            1.0,
        );
        if view.show_labels {
            sync_text_bounded(
                output,
                clip,
                z + 5,
                [plot.x - label_gutter, baseline - 7.0],
                channel.label.clone(),
                color,
                (styles, SyncTextRole::Channel, label_gutter - 8.0),
            );
        }
        let values = &channel.history_degrees;
        if values.len() >= 2 {
            // Adjacent source samples are subpixel in compact strips. Keep the
            // full 50 ms history in the model, but bound painted segments by
            // horizontal screen resolution.
            let painted_segments = (history_width * 0.5).ceil() as usize;
            let painted_segments = painted_segments.clamp(1, values.len() - 1);
            for segment in 0..painted_segments {
                let first_index = segment * (values.len() - 1) / painted_segments;
                let last_index = (segment + 1) * (values.len() - 1) / painted_segments;
                let from = values[first_index];
                let to = values[last_index];
                if (to - from).abs() > 180.0 {
                    continue;
                }
                let x0 = plot.x + history_width * first_index as f32 / (values.len() - 1) as f32;
                let x1 = plot.x + history_width * last_index as f32 / (values.len() - 1) as f32;
                let threshold = view.model.threshold_degrees;
                let inside = from.abs() <= threshold && to.abs() <= threshold;
                if inside
                    || (from >= threshold && to >= threshold)
                    || (from <= -threshold && to <= -threshold)
                {
                    let y0 = map_y(from);
                    let y1 = map_y(to);
                    let dx = (x1 - x0) / 3.0;
                    let dy = (y1 - y0) / 3.0;
                    let gradient = if inside {
                        channel.gradient.map(|[first, last]| {
                            let denom = (values.len() - 1) as f32;
                            [
                                first.mix(last, first_index as f32 / denom),
                                first.mix(last, last_index as f32 / denom),
                            ]
                        })
                    } else {
                        None
                    };
                    sync_curve(
                        output,
                        clip,
                        z + 4,
                        [[x0, y0], [x0 + dx, y0 + dy], [x1 - dx, y1 - dy], [x1, y1]],
                        channel
                            .color
                            .unwrap_or(if inside { in_ink } else { out_ink }),
                        gradient,
                    );
                    continue;
                }
                let (splits, len) = strip_limit_splits(from, to, threshold);
                for pair in splits[..len].windows(2) {
                    let (start_t, end_t) = (pair[0], pair[1]);
                    let start_value = from + (to - from) * start_t;
                    let end_value = from + (to - from) * end_t;
                    let outside = (from + (to - from) * (start_t + end_t) * 0.5).abs() > threshold;
                    let start = [x0 + (x1 - x0) * start_t, map_y(start_value)];
                    let end = [x0 + (x1 - x0) * end_t, map_y(end_value)];
                    let dx = (end[0] - start[0]) / 3.0;
                    let dy = (end[1] - start[1]) / 3.0;
                    let gradient = if outside {
                        None
                    } else {
                        channel.gradient.map(|[first, last]| {
                            let denom = (values.len() - 1) as f32;
                            [
                                first.mix(
                                    last,
                                    (first_index as f32
                                        + (last_index - first_index) as f32 * start_t)
                                        / denom,
                                ),
                                first.mix(
                                    last,
                                    (first_index as f32
                                        + (last_index - first_index) as f32 * end_t)
                                        / denom,
                                ),
                            ]
                        })
                    };
                    sync_curve(
                        output,
                        clip,
                        z + 4,
                        [
                            start,
                            [start[0] + dx, start[1] + dy],
                            [end[0] - dx, end[1] - dy],
                            end,
                        ],
                        channel
                            .color
                            .unwrap_or(if outside { out_ink } else { in_ink }),
                        gradient,
                    );
                }
            }
        }
        sync_line(
            output,
            clip,
            z + 3,
            [plot.x + history_width, baseline - amplitude - 2.0],
            [plot.x + history_width, baseline + amplitude + 2.0],
            palette.border,
            2.0,
        );
        if view.show_values {
            sync_text(
                output,
                clip,
                z + 5,
                [plot.x + history_width + 6.0, baseline - 7.0],
                format!("{:+.1}°", channel.offset_degrees),
                color,
                (styles, SyncTextRole::Value),
            );
        }
        if view.show_tags {
            let state = channel.status.unwrap_or_else(|| {
                if channel.offset_degrees.abs() > view.model.threshold_degrees {
                    SyncState::Lost
                } else if channel.offset_degrees.abs() > view.model.threshold_degrees * 0.5 {
                    SyncState::Drifting
                } else {
                    SyncState::Locked
                }
            });
            let (state_index, default_label, short_label, default_jp, tone) = match state {
                SyncState::Locked => (0, "LOCK", "LOCK", "同期", palette.live),
                SyncState::Drifting => (1, "DRIFT", "DRIFT", "偏差", palette.caution),
                SyncState::Lost => (2, "OUT OF PHASE", "OUT", "位相逸脱", palette.danger),
            };
            let custom = view.tags[state_index].as_ref();
            let tag = custom.map_or(if compact { short_label } else { default_label }, |tag| {
                tag.label.as_str()
            });
            let japanese = custom.map_or(Some(default_jp), |tag| tag.japanese.as_deref());
            let tag_x = plot.x + plot.width - tag_width;
            let tag_rect = ClipRect {
                x: tag_x,
                y: row_top + 1.0,
                width: tag_width - 1.0,
                height: (row_height - 2.0).max(1.0),
            };
            let tag_opacity = if state == SyncState::Lost {
                lost_opacity
            } else {
                1.0
            };
            output.push(item(
                clip,
                z + 4,
                if state == SyncState::Lost {
                    Primitive::RoundedRect {
                        rect: tag_rect,
                        radius: view.theme.corner_radius.min(2.0),
                        color: tone.with_alpha(tone.3 * tag_opacity),
                    }
                } else {
                    Primitive::RoundedBorder {
                        rect: tag_rect,
                        radius: view.theme.corner_radius.min(2.0),
                        width: if view.theme.preset == EvaPreset::Original {
                            1.5
                        } else {
                            1.0
                        },
                        color: if state == SyncState::Drifting {
                            tone
                        } else {
                            palette.border
                        }
                        .with_alpha(
                            if state == SyncState::Drifting {
                                tone.3
                            } else {
                                palette.border.3
                            } * tag_opacity,
                        ),
                    }
                },
            ));
            sync_text(
                output,
                clip,
                z + 5,
                [tag_x + if compact { 7.0 } else { 10.0 }, baseline - 7.0],
                if compact {
                    tag.to_owned()
                } else if let Some(japanese) = japanese {
                    format!("{tag} {japanese}")
                } else {
                    tag.to_owned()
                },
                if state == SyncState::Lost {
                    palette
                        .background
                        .with_alpha(palette.background.3 * tag_opacity)
                } else {
                    tone
                },
                (styles, SyncTextRole::Tag),
            );
        }
    }
    if view.show_time_axis {
        sync_text(
            output,
            clip,
            z + 5,
            [plot.x, plot.y + plot.height + 3.0],
            format!("−{:.0}s", view.model.history_seconds),
            palette.muted,
            (styles, SyncTextRole::Number),
        );
        sync_text(
            output,
            clip,
            z + 5,
            [plot.x + history_width - 22.0, plot.y + plot.height + 3.0],
            "NOW",
            palette.muted,
            (styles, SyncTextRole::Number),
        );
    }
}

#[cfg(test)]
mod sync_source_tests {
    use super::*;

    #[test]
    fn diagnostic_uses_light_and_scoped_inks_without_changing_dark_film_preset() {
        let channel = crate::signals::SyncChannel::new(
            "neural-1",
            "AMYGDALA",
            0.0,
            vec![],
            crate::EvaTone::Live,
        );
        let model = std::sync::Arc::new(
            crate::signals::SyncModel::new(vec![channel], 30.0, 90.0, 1.0, 12.0).unwrap(),
        );
        let view =
            |theme| EvaSyncView::new(SyncViewKind::Diagnostic, theme, model.clone()).unwrap();
        let dark = diagnostic_inks(&view(crate::EvaTheme::new(
            EvaPreset::Original,
            ThemeKind::Dark,
        )));
        assert_eq!(dark.trace, Rgba(0.78, 0.98, 0.91, 1.0));

        let light_theme = crate::EvaTheme::new(EvaPreset::Original, ThemeKind::Light);
        let light = diagnostic_inks(&view(light_theme.clone()));
        assert_eq!(light.trace, light_theme.palette.nominal);
        assert_eq!(light.labels, light_theme.palette.caution);
        assert_eq!(light.scan, light_theme.palette.danger);

        let mut custom = crate::EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        custom.palette.nominal = source_rgb(40, 120, 210);
        assert_eq!(
            diagnostic_inks(&view(custom)).trace,
            source_rgb(40, 120, 210)
        );
    }

    #[test]
    fn header_width_cache_invalidates_for_text_and_style_cache_for_typography() {
        let theme = crate::EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let channel = crate::signals::SyncChannel::new(
            "link-1",
            "LINK 01",
            5.0,
            vec![],
            crate::EvaTone::Live,
        );
        let model = std::sync::Arc::new(
            crate::signals::SyncModel::new(vec![channel], 30.0, 90.0, 1.0, 12.0).unwrap(),
        );
        let mut view = EvaSyncView::new(SyncViewKind::Scope, theme, model).expect("scope");
        view.caption = Some("CHANNEL A".into());
        let unit = view.unit_text();
        let cached = SyncHeaderWidths {
            caption: view.caption.clone(),
            caption_jp: view.caption_jp.clone(),
            unit: unit.clone(),
            caption_width: 70.0,
            unit_width: 30.0,
            channel_labels: vec!["LINK 01".into()],
            channel_width: 40.0,
        };
        assert!(cached.matches(&view, &unit));
        view.caption = Some("CHANNEL B LONG".into());
        assert!(!cached.matches(&view, &unit));
        view.caption = cached.caption.clone();
        let mut renamed = (*view.model).clone();
        renamed.channels[0].label = "HOST SUPPLIED LONG CHANNEL NAME".into();
        view.model = std::sync::Arc::new(renamed);
        assert!(!cached.matches(&view, &unit));
        let styles = SyncTextStyles::new(&view.theme);
        view.theme.font_scale = 1.2;
        assert!(!styles.matches(&view.theme));
    }

    #[test]
    fn measured_channel_gutter_preserves_plot_width() {
        assert_eq!(sync_label_gutter(500.0, 40.0, true), 68.0);
        assert_eq!(sync_label_gutter(500.0, 140.0, true), 152.0);
        assert_eq!(sync_label_gutter(200.0, 140.0, true), 90.0);
        assert_eq!(sync_label_gutter(200.0, 140.0, false), 0.0);
    }

    #[test]
    fn telemetry_labels_use_published_original_and_fui_type_sizes() {
        let clip = ClipRect {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 180.0,
        };
        let mut items = Vec::new();
        for (preset, role, expected) in [
            (EvaPreset::Original, SyncTextRole::Caption, 12.0),
            (EvaPreset::Modern, SyncTextRole::Caption, 10.0),
            (EvaPreset::Original, SyncTextRole::Value, 15.0),
            (EvaPreset::Mono, SyncTextRole::Value, 13.0),
        ] {
            let theme = crate::EvaTheme::new(preset, ThemeKind::Dark);
            sync_text(
                &mut items,
                clip,
                1,
                [8.0, 8.0],
                "LINK 01",
                theme.palette.text,
                (&SyncTextStyles::new(&theme), role),
            );
            let Primitive::TextShared { style, .. } = &items.last().unwrap().primitive else {
                panic!("telemetry label should carry its source font");
            };
            assert_eq!(
                style.font.as_ref().unwrap().font_size,
                bevy_text::FontSize::Px(expected)
            );
        }
    }

    #[test]
    fn telemetry_type_cache_invalidates_for_font_and_scale_overrides() {
        let original = crate::EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let cached = SyncTextStyles::new(&original);
        assert!(cached.matches(&original));
        assert!(!cached.matches(&original.clone().with_font_scale(1.2)));
        assert!(
            !cached.matches(
                &original
                    .clone()
                    .with_japanese_font(bbui_text::UiFontFace::new("Host Japanese", 700))
            )
        );
    }

    #[test]
    fn lost_strip_tag_uses_source_one_second_stepped_blink() {
        assert_eq!(lost_tag_opacity(0.62, false), 1.0);
        assert_eq!(lost_tag_opacity(0.63, false), 0.22);
        assert_eq!(lost_tag_opacity(1.64, false), 0.22);
        assert_eq!(lost_tag_opacity(0.9, true), 1.0);
    }
    use crate::{
        EvaTheme, EvaTone,
        signals::{SyncChannel, SyncModel},
    };
    use std::sync::Arc;

    #[test]
    fn scope_alarm_uses_source_plate_and_host_clocked_step_with_reduced_motion() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let channel = SyncChannel::new("link-1", "LINK 01", 45.0, vec![], EvaTone::Danger);
        let mut model = SyncModel::new(vec![channel], 30.0, 90.0, 1.0, 12.0).unwrap();
        let rect = ClipRect {
            x: 0.0,
            y: 0.0,
            width: 480.0,
            height: 208.0,
        };
        let paint = |model: &SyncModel, reduced_motion| {
            let view =
                EvaSyncView::new(SyncViewKind::Scope, theme.clone(), Arc::new(model.clone()))
                    .unwrap();
            let mut output = Vec::new();
            paint_scope(
                &mut output,
                rect,
                0,
                &view,
                rect,
                reduced_motion,
                &SyncTextStyles::new(&view.theme),
            );
            output
        };
        model.scope_time_seconds = 0.2;
        let lit = paint(&model, false);
        let plate = lit
            .iter()
            .find_map(|item| match item.primitive {
                Primitive::RoundedRect { rect, color, .. } if rect.width == 182.0 => {
                    Some((rect, color))
                }
                _ => None,
            })
            .unwrap();
        assert_eq!((plate.0.x, plate.0.y, plate.0.height), (12.0, 12.0, 50.0));
        assert_eq!(plate.1.3, 1.0);
        assert!(lit.iter().any(|item| matches!(&item.primitive,
            Primitive::TextWrapped { text, style: Some(style), .. }
                if text == "OUT OF PHASE" && style.font.as_ref().is_some_and(|font| font.font_size == bevy_text::FontSize::Px(22.0))
        )));
        model.scope_time_seconds = 0.8;
        let dim = paint(&model, false);
        assert!(dim.iter().any(|item| matches!(item.primitive,
            Primitive::RoundedRect { rect, color, .. } if rect.width == 182.0 && (color.3 - 0.22).abs() < 0.001
        )));
        let reduced = paint(&model, true);
        assert!(reduced.iter().any(|item| matches!(item.primitive,
            Primitive::RoundedRect { rect, color, .. } if rect.width == 182.0 && color.3 == 1.0
        )));
    }

    #[test]
    fn reference_scope_matches_source_four_cycle_phase_and_height() {
        let screen = ClipRect {
            x: 0.0,
            y: 30.0,
            width: 480.0,
            height: 196.0,
        };
        let center = 128.0;
        let peak = center - 196.0 * 0.37;
        for x in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert!(
                (scope_sample(screen, x, 0.0, 1.0, 1.0, ScopeTraceMotion::NONE).0 - center).abs()
                    < 0.001
            );
        }
        for x in [0.0625, 0.3125, 0.5625, 0.8125] {
            let (y, tangent) = scope_sample(screen, x, 0.0, 1.0, 1.0, ScopeTraceMotion::NONE);
            assert!((y - peak).abs() < 0.001);
            assert!(tangent.abs() < 0.01);
        }
        let shifted = scope_sample(screen, 0.0, 90.0, 1.0, 1.0, ScopeTraceMotion::NONE);
        assert!((shifted.0 - peak).abs() < 0.001);
    }

    #[test]
    fn lost_scope_harmonic_uses_source_phase_and_keeps_reference_still() {
        let screen = ClipRect {
            x: 0.0,
            y: 30.0,
            width: 480.0,
            height: 196.0,
        };
        let center = screen.y + screen.height * 0.5;
        let actual = scope_sample(
            screen,
            0.0,
            0.0,
            1.0,
            1.0,
            ScopeTraceMotion::new(1.0, 0.0, 1, 0.0),
        )
        .0;
        let expected = center - 0.34 * 1.0_f32.sin() * screen.height * 0.37;
        assert!((actual - expected).abs() < 0.001);
        let later = scope_sample(
            screen,
            0.0,
            0.0,
            1.0,
            1.0,
            ScopeTraceMotion::new(1.0, 2.0, 1, 0.0),
        )
        .0;
        assert!((later - actual).abs() > 0.1);
        assert!(
            (scope_sample(
                screen,
                0.0,
                0.0,
                1.0,
                1.0,
                ScopeTraceMotion::new(0.0, 2.0, 1, 0.0)
            )
            .0 - center)
                .abs()
                < 0.001
        );
    }

    #[test]
    fn scope_noise_matches_published_seeded_value_noise_samples() {
        for (position, expected) in [
            (0.0, 0.806_468_515_860_615_3),
            (0.25, 0.559_235_478_650_862_2),
            (1.5, -0.678_641_663_034_795_8),
            (43.2, 0.319_265_598_980_242),
            (-2.4, -0.252_710_715_853_725_84),
        ] {
            let (actual, slope) = source_scope_noise(position, 0);
            assert!((actual - expected).abs() < 1e-9, "position {position}");
            assert!(slope.is_finite());
        }
    }

    #[test]
    fn scope_jitter_uses_host_time_and_remains_bounded() {
        let screen = ClipRect {
            x: 0.0,
            y: 30.0,
            width: 480.0,
            height: 196.0,
        };
        let motion = ScopeTraceMotion::new(0.0, 0.0, 2, 0.06);
        let clean = scope_sample(screen, 0.3, 0.0, 1.0, 1.0, ScopeTraceMotion::NONE).0;
        let noisy = scope_sample(screen, 0.3, 0.0, 1.0, 1.0, motion).0;
        let later = scope_sample(
            screen,
            0.3,
            0.0,
            1.0,
            1.0,
            ScopeTraceMotion::new(0.0, 0.1, 2, 0.06),
        )
        .0;
        assert!((noisy - clean).abs() <= screen.height * 0.37 * 0.06 + 0.001);
        assert!((later - noisy).abs() > 0.001);
    }

    #[test]
    fn history_trace_splits_at_both_edges_without_zero_length_pieces() {
        let (crossing, len) = strip_limit_splits(-45.0, 45.0, 30.0);
        assert_eq!(len, 4);
        assert!((crossing[1] - 1.0 / 6.0).abs() < 0.0001);
        assert!((crossing[2] - 5.0 / 6.0).abs() < 0.0001);
        let (touching, len) = strip_limit_splits(30.0, 45.0, 30.0);
        assert_eq!(&touching[..len], &[0.0, 1.0]);
    }

    #[test]
    fn strip_paint_uses_outside_ink_and_breaks_wrapped_offsets() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let paint = |history: Vec<f32>| {
            let channel = SyncChannel::new("link-1", "LINK 01", 0.0, history, EvaTone::Live);
            let model = Arc::new(
                SyncModel::new(vec![channel], 30.0, 180.0, 1.0, 12.0).expect("valid fixture"),
            );
            let view = EvaSyncView::new(SyncViewKind::OffsetStrips, theme.clone(), model)
                .expect("valid view");
            let rect = ClipRect {
                x: 0.0,
                y: 0.0,
                width: 500.0,
                height: 100.0,
            };
            let mut output = Vec::new();
            paint_offset_strips(
                &mut output,
                rect,
                0,
                &view,
                SyncPlotGeometry {
                    rect,
                    label_gutter: 68.0,
                },
                false,
                &SyncTextStyles::new(&view.theme),
            );
            output
                .into_iter()
                .filter_map(|item| match item.primitive {
                    Primitive::Bezier { color, .. } => Some(color),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            paint(vec![-45.0, 45.0]),
            vec![
                theme.palette.danger,
                source_rgb(243, 215, 106),
                theme.palette.danger
            ]
        );
        assert!(paint(vec![170.0, -170.0]).is_empty());
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn compact_strip_keeps_240_history_samples_but_bounds_painted_curves() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let channel = SyncChannel::new("link-1", "LINK 01", 5.0, vec![5.0; 240], EvaTone::Live);
        let model = Arc::new(SyncModel::new(vec![channel], 30.0, 90.0, 1.0, 12.0).expect("model"));
        assert_eq!(model.channels[0].history_degrees.len(), 240);
        let view = EvaSyncView::new(SyncViewKind::OffsetStrips, theme, model).expect("view");
        let count = |width| {
            let rect = ClipRect {
                x: 0.0,
                y: 0.0,
                width,
                height: 100.0,
            };
            let mut output = Vec::new();
            paint_offset_strips(
                &mut output,
                rect,
                0,
                &view,
                SyncPlotGeometry {
                    rect,
                    label_gutter: 68.0,
                },
                false,
                &SyncTextStyles::new(&view.theme),
            );
            output
                .iter()
                .filter(|item| matches!(item.primitive, Primitive::Bezier { .. }))
                .count()
        };
        assert_eq!(count(250.0), 61);
        assert_eq!(count(900.0), 239);
    }
}
