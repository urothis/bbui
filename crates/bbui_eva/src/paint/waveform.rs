use super::*;
use crate::waveform::EvaWaveform;
use crate::{EvaFontRole, EvaPreset, EvaTheme};
use bbui_style::Theme;
use bbui_text::UI_SYMBOL_FONT_FAMILY;
use bbui_widgets::actions::{styled_text_primitive, widget_paint_theme};
use bevy_text::{FontSource, Justify, LetterSpacing, LineHeight, TextFont};

#[derive(Clone, Copy)]
enum WaveTextRole {
    Title,
    Subtitle,
    ReadoutLabel,
    ReadoutValue,
    Axis,
    Legend,
}

fn wave_text_spec(theme: &EvaTheme, role: WaveTextRole) -> (EvaFontRole, f32, f32) {
    let fui = theme.preset != EvaPreset::Original;
    match role {
        WaveTextRole::Title if fui => (EvaFontRole::Wide, 18.0, 0.9),
        WaveTextRole::Title => (EvaFontRole::Action, 17.0, 0.68),
        WaveTextRole::Subtitle if fui => (EvaFontRole::Wide, 12.0, 0.0),
        WaveTextRole::Subtitle => (EvaFontRole::Mono, 12.0, 0.0),
        WaveTextRole::ReadoutLabel => (EvaFontRole::Mono, 10.0, 1.0),
        WaveTextRole::ReadoutValue => (EvaFontRole::Mono, 20.0, 0.0),
        WaveTextRole::Axis if fui => (EvaFontRole::Wide, 9.0, 0.0),
        WaveTextRole::Axis => (EvaFontRole::Action, 11.0, 0.0),
        WaveTextRole::Legend => (EvaFontRole::Mono, 11.0, 0.66),
    }
}

fn wave_line(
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

#[expect(
    clippy::too_many_arguments,
    reason = "paint geometry and source font role are independent inputs"
)]
fn wave_text(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    origin: [f32; 2],
    text: impl Into<String>,
    color: Rgba,
    eva: &EvaTheme,
    ui: &Theme,
    role: WaveTextRole,
) {
    let (face_role, size, spacing) = wave_text_spec(eva, role);
    let face = eva.typography.face(face_role);
    let mut primitive = styled_text_primitive(clip, origin, text.into(), color, ui, false);
    if let Primitive::TextWrapped {
        max_width,
        style: Some(style),
        ..
    } = &mut primitive
    {
        style.font = Some(TextFont {
            font: FontSource::list([
                FontSource::Family(face.family.clone().into()),
                FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
            ]),
            weight: bevy_text::FontWeight(face.weight),
            ..TextFont::from_font_size(size * eva.font_scale)
        });
        style.line_height = Some(LineHeight::RelativeToFont(1.0));
        style.letter_spacing = LetterSpacing::Px(spacing * eva.font_scale);
        if matches!(
            role,
            WaveTextRole::ReadoutLabel | WaveTextRole::ReadoutValue
        ) {
            *max_width = 96.0;
            style.justify = Justify::Right;
        }
    }
    output.push(item(clip, z, primitive));
}

struct WaveTubeSpec {
    cycles: f32,
    scroll: f32,
    phase: f32,
    amplitude: f32,
    colors: [Rgba; 3],
    width: f32,
    strands: u8,
    ring_every: u8,
}

fn wave_tube(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    plot: ClipRect,
    spec: WaveTubeSpec,
) {
    output.push(item(
        clip,
        z,
        crate::gpu_paint::primitive(crate::gpu_paint::EvaGpuPaint::WaveformTube {
            rect: plot,
            cycles: spec.cycles,
            scroll_cycles: spec.scroll,
            phase_radians: spec.phase,
            amplitude: spec.amplitude,
            strands: spec.strands,
            ring_every: spec.ring_every,
            colors: spec.colors,
            width: spec.width,
        }),
    ));
}

pub(crate) fn paint_eva_waveform(paint: &mut PaintEntityContext<'_>) {
    let Some(source_wave) = paint.world.get::<EvaWaveform>(paint.entity) else {
        return;
    };
    let themed = crate::themed_for_entity(paint.world, paint.entity, source_wave);
    let wave = themed.as_ref().unwrap_or(source_wave);
    if wave.validate().is_err() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if !rect.width.is_finite()
        || !rect.height.is_finite()
        || rect.width < 160.0
        || rect.height < 100.0
    {
        return;
    }
    let clip = paint.clip;
    let z = paint.z;
    let ui_theme = widget_paint_theme(paint.world, paint.entity);
    let output = &mut *paint.output;
    let colors = wave.colors;
    let palette = wave.theme.palette;
    let has_header = wave.header
        && (wave.title.is_some()
            || wave.subtitle.is_some()
            || wave.readout
            || wave.readout_label.is_some()
            || wave.readout_value.is_some());
    let has_chrome = has_header || wave.legend;
    if has_chrome {
        output.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect,
                radius: wave.theme.corner_radius,
                color: if wave.theme.kind == bbui_style::ThemeKind::Dark
                    && wave.theme.preset == EvaPreset::Original
                {
                    colors.background
                } else {
                    palette.raised
                },
            },
        ));
        output.push(item(
            clip,
            z + 1,
            Primitive::RoundedBorder {
                rect,
                radius: wave.theme.corner_radius,
                width: if wave.theme.preset == EvaPreset::Original {
                    1.5
                } else {
                    1.0
                } * wave.theme.border_width,
                color: palette.border,
            },
        ));
    }
    if has_header {
        if let Some(title) = &wave.title {
            wave_text(
                output,
                clip,
                z + 5,
                [rect.x + 12.0, rect.y + 10.0],
                title.clone(),
                palette.text,
                &wave.theme,
                &ui_theme,
                WaveTextRole::Title,
            );
        }
        if let Some(subtitle) = &wave.subtitle {
            wave_text(
                output,
                clip,
                z + 5,
                [rect.x + 12.0, rect.y + 31.0],
                subtitle.clone(),
                palette.muted,
                &wave.theme,
                &ui_theme,
                WaveTextRole::Subtitle,
            );
        }
        if wave.readout || wave.readout_label.is_some() || wave.readout_value.is_some() {
            let panel = ClipRect {
                x: rect.x + rect.width - 120.0,
                y: rect.y + 6.0,
                width: 108.0,
                height: 46.0,
            };
            output.push(item(
                clip,
                z + 4,
                Primitive::RoundedBorder {
                    rect: panel,
                    radius: wave.theme.corner_radius,
                    width: if wave.theme.preset == EvaPreset::Mono
                        && wave.phase.abs() > wave.tolerance
                    {
                        2.0
                    } else {
                        1.0
                    },
                    color: if wave.phase.abs() > wave.tolerance {
                        colors.offset_alert
                    } else {
                        palette.border
                    },
                },
            ));
            let x = panel.x + 6.0;
            wave_text(
                output,
                clip,
                z + 5,
                [x, panel.y + 5.0],
                wave.readout_label.as_deref().unwrap_or("PHASE"),
                palette.muted,
                &wave.theme,
                &ui_theme,
                WaveTextRole::ReadoutLabel,
            );
            wave_text(
                output,
                clip,
                z + 5,
                [x, panel.y + 20.0],
                format!(
                    "{}{}",
                    wave.readout_value
                        .clone()
                        .unwrap_or_else(|| format!("{:+.0}", wave.phase)),
                    wave.readout_unit.as_deref().unwrap_or("")
                ),
                if wave.phase.abs() > wave.tolerance {
                    colors.offset_alert
                } else {
                    colors.signal[0]
                },
                &wave.theme,
                &ui_theme,
                WaveTextRole::ReadoutValue,
            );
        }
    }
    let top = rect.y + if has_header { 61.0 } else { 0.0 } + if wave.rails { 24.0 } else { 12.0 };
    let bottom = if wave.axis {
        30.0
    } else if wave.rails {
        14.0
    } else {
        12.0
    } + if wave.legend { 22.0 } else { 0.0 };
    let plot = ClipRect {
        x: rect.x + if has_chrome { 12.0 } else { 0.0 },
        y: top,
        width: rect.width - if has_chrome { 24.0 } else { 0.0 },
        height: (rect.y + rect.height - bottom - top).max(1.0),
    };
    if colors.background.3 > 0.0 && (!has_chrome || wave.theme.preset != EvaPreset::Original) {
        let canvas_top = rect.y + if has_header { 61.0 } else { 0.0 };
        output.push(item(
            clip,
            z + 1,
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: plot.x,
                    y: canvas_top,
                    width: plot.width,
                    height: rect.y + rect.height
                        - if wave.legend { 22.0 } else { 0.0 }
                        - canvas_top,
                },
                radius: 0.0,
                color: colors.background,
            },
        ));
    }
    if wave.grid {
        for column in 1..=4 {
            let x = plot.x + plot.width * column as f32 / 5.0;
            for y in [
                plot.y + 20.0,
                plot.y + plot.height * 0.5,
                plot.y + plot.height - 20.0,
            ] {
                wave_line(
                    output,
                    clip,
                    z + 2,
                    [x - 6.0, y],
                    [x + 6.0, y],
                    colors.grid,
                    1.0,
                );
                wave_line(
                    output,
                    clip,
                    z + 2,
                    [x, y - 6.0],
                    [x, y + 6.0],
                    colors.grid,
                    1.0,
                );
            }
        }
    }
    if wave.rails {
        for y in [plot.y - 2.0, plot.y + plot.height - 1.0] {
            output.push(item(
                clip,
                z + 3,
                Primitive::RoundedRect {
                    rect: ClipRect {
                        x: plot.x,
                        y,
                        width: plot.width,
                        height: wave.rail_height,
                    },
                    radius: 0.0,
                    color: colors.rail,
                },
            ));
        }
    }
    let drift = if wave.reference {
        0.0
    } else {
        wave.phase / 50.0 * 1.15
    };
    wave_tube(
        output,
        clip,
        z + 4,
        plot,
        WaveTubeSpec {
            cycles: wave.cycles,
            scroll: wave.scroll_cycles,
            phase: 1.9 + drift * 0.7,
            amplitude: wave.amplitude,
            colors: [colors.carrier; 3],
            width: 1.6,
            strands: 5,
            ring_every: 0,
        },
    );
    if wave.reference {
        wave_tube(
            output,
            clip,
            z + 4,
            plot,
            WaveTubeSpec {
                cycles: wave.cycles,
                scroll: wave.scroll_cycles,
                phase: 0.0,
                amplitude: wave.amplitude,
                colors: [
                    colors.reference[0],
                    colors.reference[1],
                    colors.reference[1],
                ],
                width: 1.5,
                strands: 10,
                ring_every: 6,
            },
        );
    } else {
        wave_tube(
            output,
            clip,
            z + 5,
            plot,
            WaveTubeSpec {
                cycles: wave.cycles,
                scroll: wave.scroll_cycles,
                phase: 0.0,
                amplitude: wave.amplitude,
                colors: colors.signal,
                width: 1.5,
                strands: 11,
                ring_every: 5,
            },
        );
        let offset = if wave.phase.abs() > wave.tolerance {
            colors.offset_alert
        } else {
            colors.offset_ok
        };
        wave_tube(
            output,
            clip,
            z + 6,
            plot,
            WaveTubeSpec {
                cycles: wave.cycles,
                scroll: wave.scroll_cycles,
                phase: drift + 0.35,
                amplitude: wave.amplitude,
                colors: [offset; 3],
                width: 1.3,
                strands: 6,
                ring_every: 0,
            },
        );
    }
    if wave.axis {
        for index in 0..wave.ticks.count() {
            let tick = wave.ticks.min + (index * wave.ticks.step) as i32;
            let x = plot.x
                + plot.width
                    * (0.06
                        + 0.88 * (tick - wave.ticks.min) as f32
                            / (wave.ticks.max - wave.ticks.min) as f32);
            wave_line(
                output,
                clip,
                z + 3,
                [x, plot.y + plot.height],
                [x, plot.y + plot.height + 4.0],
                colors.scale,
                1.0,
            );
            wave_text(
                output,
                clip,
                z + 4,
                [x - 9.0, plot.y + plot.height + 7.0],
                wave.ticks
                    .labels
                    .as_ref()
                    .and_then(|labels| labels.get(index))
                    .cloned()
                    .unwrap_or_else(|| format!("{tick:+}")),
                colors.scale,
                &wave.theme,
                &ui_theme,
                WaveTextRole::Axis,
            );
        }
    }
    if wave.legend {
        let y = rect.y + rect.height - 17.0;
        let reference = [("REFERENCE", colors.reference[0])];
        let signal = [
            ("SIGNAL", colors.signal[0]),
            ("OFFSET", colors.offset_ok),
            ("CARRIER", colors.carrier),
        ];
        let entries: &[(&str, Rgba)] = if wave.reference { &reference } else { &signal };
        let mut draw_entry = |index: usize, label: &str, color: Rgba| {
            let x = rect.x + 12.0 + index as f32 * 95.0;
            wave_line(
                output,
                clip,
                z + 5,
                [x, y + 6.0],
                [x + 12.0, y + 6.0],
                color,
                2.0,
            );
            wave_text(
                output,
                clip,
                z + 5,
                [x + 16.0, y],
                label,
                palette.muted,
                &wave.theme,
                &ui_theme,
                WaveTextRole::Legend,
            );
        };
        if wave.legend_items.is_empty() {
            for (index, &(label, color)) in entries.iter().enumerate() {
                draw_entry(index, label, color);
            }
        } else {
            for (index, entry) in wave.legend_items.iter().enumerate() {
                draw_entry(index, &entry.label, entry.color);
            }
        }
    }
}
