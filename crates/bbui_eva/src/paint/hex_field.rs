use super::*;
use crate::gpu_paint::AlarmTapeMode;
use crate::hex_field::{EvaHexField, HexFieldMode, HexSpreadTable};
use crate::{EvaFontRole, EvaPreset, EvaTheme};
use bbui_render::TextRenderStyle;
use bbui_text::UI_SYMBOL_FONT_FAMILY;
use bevy_text::{FontSource, FontWeight, Justify, LetterSpacing, LineBreak, LineHeight, TextFont};

fn label(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    origin: [f32; 2],
    text: (&str, Rgba),
    theme: &EvaTheme,
    typeface: (f32, EvaFontRole, f32),
) {
    let (value, color) = text;
    let (size, role, max_width) = typeface;
    let face = theme.typography.face(role);
    let horizontal_scale = label_horizontal_scale(value, size, max_width, theme, role);
    output.push(item(
        clip,
        z,
        Primitive::TextWrapped {
            origin,
            text: value.to_owned(),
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
                letter_spacing: LetterSpacing::default(),
                justify: Justify::Left,
                line_break: LineBreak::NoWrap,
                effect: None,
                horizontal_scale,
                transform: None,
            }),
        },
    ));
}

fn label_horizontal_scale(
    text: &str,
    size: f32,
    max_width: f32,
    theme: &EvaTheme,
    role: EvaFontRole,
) -> f32 {
    let source_scale = if role == EvaFontRole::Mincho {
        0.92
    } else if theme.preset != EvaPreset::Original && size >= 22.0 {
        0.85
    } else {
        1.0
    };
    if max_width >= 100.0 {
        return source_scale;
    }
    let em_width = if theme.preset == EvaPreset::Original {
        0.55
    } else {
        0.65
    };
    let estimated_width = text.chars().count().max(1) as f32 * size * em_width;
    source_scale.min((max_width / estimated_width).clamp(0.5, 1.0))
}

fn alarm_line_slices(value: &str, max_chars: usize) -> ([Option<&str>; 3], bool) {
    let mut lines = [None; 3];
    let mut rest = value.trim();
    let max_chars = max_chars.max(2);
    for (index, line) in lines.iter_mut().enumerate() {
        if rest.is_empty() {
            break;
        }
        let limit = if index == 2 {
            max_chars.saturating_sub(1)
        } else {
            max_chars
        };
        if rest.chars().count() <= limit {
            *line = Some(rest);
            rest = "";
            break;
        }
        let cut = rest
            .char_indices()
            .nth(limit)
            .map_or(rest.len(), |(offset, _)| offset);
        let split = if rest[..cut]
            .chars()
            .last()
            .is_some_and(|ch| !ch.is_alphanumeric() && !ch.is_whitespace())
        {
            cut
        } else {
            rest[..cut]
                .rfind(char::is_whitespace)
                .filter(|offset| *offset > 0)
                .unwrap_or(cut)
        };
        *line = Some(rest[..split].trim_end());
        rest = rest[split..].trim_start();
    }
    (lines, !rest.is_empty())
}

fn fitted_size(text: &str, preferred: f32, width: f32, width_per_em: f32) -> f32 {
    let estimated = text.chars().count().max(1) as f32 * width_per_em;
    preferred.min(width.max(1.0) / estimated).max(9.0)
}

pub(crate) fn paint_eva_hex_field(paint: &mut PaintEntityContext<'_>) {
    let Some(source_field) = paint.world.get::<EvaHexField>(paint.entity) else {
        return;
    };
    let themed = crate::themed_for_entity(paint.world, paint.entity, source_field);
    let field = themed.as_ref().unwrap_or(source_field);
    if field.validate().is_err() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if rect.width < 160.0 || rect.height < 100.0 {
        return;
    }
    let clip = paint.clip;
    let z = paint.z;
    let reduced_motion = paint
        .world
        .get_resource::<bbui_style::UiReducedMotion>()
        .is_some_and(|setting| setting.0);
    let output = &mut *paint.output;
    let colors = field.colors;
    let (top_height, bottom_height) = field.band_heights(rect.height);
    let top_band = top_height > 0.0;
    let bottom_band = bottom_height > 0.0;
    let original = field.theme.preset == EvaPreset::Original;
    output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect,
            radius: field.theme.corner_radius,
            color: colors.background,
        },
    ));
    let grid = ClipRect {
        x: rect.x + 2.0,
        y: rect.y + top_height + 2.0,
        width: rect.width - 4.0,
        height: rect.height - top_height - bottom_height - 4.0,
    };
    let progress = if field.mode == HexFieldMode::Spread {
        paint
            .world
            .get::<HexSpreadTable>(paint.entity)
            .filter(|table| {
                table.size
                    == [
                        grid.width.round().max(1.0) as u32,
                        grid.height.round().max(1.0) as u32,
                    ]
            })
            .map_or(field.progress, |table| table.reach(field.progress))
    } else {
        field.progress
    };
    let (cell_palette, horizontal_gradient) = field.cell_palette();
    let bed_palette = field.bed_palette();
    output.push(item(
        clip,
        z + 1,
        crate::gpu_paint::primitive(crate::gpu_paint::EvaGpuPaint::HexField {
            rect: grid,
            cell_radius: field.cell_radius,
            line_width: field.line_width,
            progress,
            mode: field.mode.shader_code(),
            animation_seconds: if !reduced_motion {
                field.animation_seconds
            } else {
                0.0
            },
            grille: colors.grille,
            pointer: if field.interactive {
                field.pointer
            } else {
                None
            }
            .unwrap_or([-1.0, -1.0]),
            background: bed_palette[0],
            background_mid: bed_palette[1],
            background_end: bed_palette[2],
            grid: colors.grid,
            active: cell_palette[0],
            active_mid: cell_palette[1],
            active_end: cell_palette[2],
            accent: colors.accent,
            horizontal_gradient,
            bloom_alpha: field.bloom_alpha(),
            ripple: field
                .ripple
                .filter(|_| field.interactive)
                .map_or([-1.0, -1.0, -1.0], |ripple| {
                    [ripple.origin[0], ripple.origin[1], ripple.progress]
                }),
        }),
    ));
    if field.frame && original {
        output.push(item(
            clip,
            z + 4,
            Primitive::RoundedBorder {
                rect,
                radius: field.theme.corner_radius,
                width: field.theme.border_width.max(1.0),
                color: colors.frame,
            },
        ));
    }
    for band in [
        top_band.then_some(ClipRect {
            height: top_height,
            ..rect
        }),
        bottom_band.then_some(ClipRect {
            y: rect.y + rect.height - bottom_height,
            height: bottom_height,
            ..rect
        }),
    ]
    .into_iter()
    .flatten()
    {
        output.push(item(
            clip,
            z + 2,
            crate::gpu_paint::primitive(crate::gpu_paint::EvaGpuPaint::AlarmTape {
                rect: band,
                mode: if original {
                    AlarmTapeMode::HatchWide
                } else {
                    AlarmTapeMode::HatchThin
                },
                color: colors.accent,
                field: if original {
                    field.theme.palette.danger
                } else {
                    colors.background
                },
                phase: 0.0,
            }),
        ));
        for edge in [band.y, band.y + band.height] {
            output.push(item(
                clip,
                z + 3,
                Primitive::Line {
                    from: [band.x, edge],
                    to: [band.x + band.width, edge],
                    width: if original { 2.0 } else { 1.0 },
                    color: colors.accent,
                },
            ));
        }
    }
    if top_band && let Some(nameplate) = &field.nameplate {
        let width = (nameplate.chars().count() as f32 * 9.0 + 32.0).min(rect.width - 24.0);
        let plate = ClipRect {
            x: rect.x + (rect.width - width) * 0.5,
            y: rect.y,
            width,
            height: top_height,
        };
        output.push(item(
            clip,
            z + 4,
            Primitive::RoundedRect {
                rect: plate,
                radius: 0.0,
                color: if original {
                    field.theme.palette.danger
                } else {
                    field.theme.palette.surface
                },
            },
        ));
        output.push(item(
            clip,
            z + 5,
            Primitive::RoundedBorder {
                rect: plate,
                radius: 0.0,
                width: 2.0,
                color: colors.accent,
            },
        ));
        label(
            output,
            clip,
            z + 6,
            [plate.x + 16.0, plate.y + if original { 6.0 } else { 8.0 }],
            (nameplate, colors.accent),
            &field.theme,
            (
                if original { 17.0 } else { 14.0 },
                if original {
                    EvaFontRole::Mincho
                } else {
                    EvaFontRole::Action
                },
                plate.width - 32.0,
            ),
        );
    }
    if field.mode == HexFieldMode::Lattice {
        let scale = (rect.width / 1214.0)
            .min(rect.height / 465.0)
            .clamp(0.45, 1.0);
        let ink = field.theme.palette.caution;
        let left = grid.x + 30.0 * scale;
        let top = grid.y + 24.0 * scale;
        if let Some(nameplate) = &field.nameplate {
            let plate = ClipRect {
                x: left,
                y: top,
                width: 230.0 * scale,
                height: 65.0 * scale,
            };
            output.push(item(
                clip,
                z + 4,
                Primitive::RoundedBorder {
                    rect: plate,
                    radius: 0.0,
                    width: 2.0 * scale,
                    color: ink,
                },
            ));
            label(
                output,
                clip,
                z + 5,
                [plate.x + 11.0 * scale, plate.y + 14.0 * scale],
                (nameplate, ink),
                &field.theme,
                (
                    29.0 * scale,
                    EvaFontRole::Mincho,
                    plate.width - 22.0 * scale,
                ),
            );
        }
        let caption_x = left
            + if field.nameplate.is_some() {
                253.0 * scale
            } else {
                0.0
            };
        for (text, y, size) in [
            (field.eyebrow.as_deref(), top, 22.0),
            (field.title.as_deref(), top + 30.0 * scale, 30.0),
            (field.subtitle.as_deref(), top + 68.0 * scale, 16.0),
        ] {
            if let Some(text) = text {
                label(
                    output,
                    clip,
                    z + 5,
                    [caption_x, y],
                    (text, ink),
                    &field.theme,
                    (
                        size * scale,
                        EvaFontRole::Action,
                        (grid.x + grid.width - caption_x - 16.0).max(1.0),
                    ),
                );
            }
        }
        if grid.width >= 640.0 {
            for (text, x) in [
                (field.alarm_line.as_deref(), grid.x + 30.0 * scale),
                (field.alarm_word.as_deref(), grid.x + grid.width * 0.66),
            ] {
                if let Some(text) = text {
                    let plate = ClipRect {
                        x,
                        y: grid.y + grid.height - 43.0 * scale,
                        width: (grid.width * 0.30).min(grid.x + grid.width - x - 8.0),
                        height: 32.0 * scale,
                    };
                    output.push(item(
                        clip,
                        z + 4,
                        Primitive::RoundedBorder {
                            rect: plate,
                            radius: 0.0,
                            width: 2.0 * scale,
                            color: ink,
                        },
                    ));
                    label(
                        output,
                        clip,
                        z + 5,
                        [plate.x + 8.0 * scale, plate.y + 6.0 * scale],
                        (text, ink),
                        &field.theme,
                        (
                            16.0 * scale,
                            EvaFontRole::Action,
                            plate.width - 16.0 * scale,
                        ),
                    );
                }
            }
        }
    }
    if !field.label {
        return;
    }
    let overlay_x = grid.x + grid.width * 0.05;
    let overlay_y = grid.y + grid.height * 0.045;
    let tag_width = |code: &str, label: &str| {
        (code.chars().count().max(label.chars().count()) as f32 * 8.5 + 20.0).min(grid.width * 0.43)
    };
    for (index, tag) in field.tags.iter().enumerate() {
        let tag_rect = ClipRect {
            x: overlay_x,
            y: overlay_y + index as f32 * 42.0,
            width: tag_width(&tag.code, &tag.label),
            height: 37.0,
        };
        output.push(item(
            clip,
            z + 3,
            Primitive::RoundedRect {
                rect: tag_rect,
                radius: 0.0,
                color: colors.background,
            },
        ));
        output.push(item(
            clip,
            z + 4,
            Primitive::RoundedBorder {
                rect: tag_rect,
                radius: 0.0,
                width: 2.0,
                color: colors.accent,
            },
        ));
        label(
            output,
            clip,
            z + 5,
            [tag_rect.x + 8.0, tag_rect.y + 3.0],
            (&tag.code, colors.accent),
            &field.theme,
            (11.0, EvaFontRole::Action, tag_rect.width - 16.0),
        );
        label(
            output,
            clip,
            z + 5,
            [tag_rect.x + 8.0, tag_rect.y + 16.0],
            (&tag.label, colors.text),
            &field.theme,
            (16.0, EvaFontRole::Action, tag_rect.width - 16.0),
        );
    }
    if let Some(word) = &field.alarm_word {
        let tag_right = field
            .tags
            .iter()
            .map(|tag| overlay_x + tag_width(&tag.code, &tag.label))
            .fold(overlay_x, f32::max);
        let right_edge = grid.x + grid.width * 0.95;
        let available_width = (right_edge - tag_right - 8.0).max(40.0);
        let desired_width = field
            .alarm_line
            .as_ref()
            .map_or(0.0, |line| line.chars().count() as f32 * 8.1 + 20.0)
            .max(word.chars().count() as f32 * 9.0 + 20.0);
        let width = desired_width.min(available_width).max(40.0);
        let alarm_glyph_width = if original { 5.5 } else { 6.8 };
        let (visible_lines, overflow) =
            field
                .alarm_line
                .as_ref()
                .map_or(([None; 3], false), |line| {
                    let max_chars = ((width - 18.0) / alarm_glyph_width).floor().max(1.0) as usize;
                    alarm_line_slices(line, max_chars)
                });
        let line_count = visible_lines.iter().flatten().count();
        let extra_line_height = line_count.saturating_sub(1) as f32 * 14.0;
        let alarm = ClipRect {
            x: right_edge - width,
            y: overlay_y,
            width,
            height: if field.alarm_line.is_some() {
                47.0 + extra_line_height
            } else {
                30.0
            },
        };
        output.push(item(
            clip,
            z + 3,
            Primitive::RoundedRect {
                rect: alarm,
                radius: 0.0,
                color: colors.background,
            },
        ));
        output.push(item(
            clip,
            z + 4,
            Primitive::RoundedBorder {
                rect: alarm,
                radius: 0.0,
                width: 2.0,
                color: colors.accent,
            },
        ));
        if line_count != 0 {
            for (index, line) in visible_lines.iter().flatten().enumerate() {
                label(
                    output,
                    clip,
                    z + 5,
                    [alarm.x + 9.0, alarm.y + 3.0 + index as f32 * 14.0],
                    (line, colors.accent),
                    &field.theme,
                    (11.0, EvaFontRole::Action, alarm.width - 18.0),
                );
                if overflow && index == 2 {
                    label(
                        output,
                        clip,
                        z + 5,
                        [
                            alarm.x + 9.0 + line.chars().count() as f32 * alarm_glyph_width,
                            alarm.y + 3.0 + index as f32 * 14.0,
                        ],
                        ("…", colors.accent),
                        &field.theme,
                        (11.0, EvaFontRole::Action, 12.0),
                    );
                }
            }
            output.push(item(
                clip,
                z + 5,
                Primitive::Line {
                    from: [alarm.x + 7.0, alarm.y + 18.0 + extra_line_height],
                    to: [
                        alarm.x + alarm.width - 7.0,
                        alarm.y + 18.0 + extra_line_height,
                    ],
                    width: 2.0,
                    color: colors.accent,
                },
            ));
        }
        let word_size = fitted_size(
            word,
            if original { 25.0 } else { 21.0 },
            alarm.width - 18.0,
            if original { 0.5 } else { 0.62 },
        );
        label(
            output,
            clip,
            z + 5,
            [
                alarm.x + 9.0,
                alarm.y
                    + if field.alarm_line.is_some() {
                        23.0 + extra_line_height
                    } else {
                        7.0
                    },
            ],
            (word, colors.text),
            &field.theme,
            (word_size, EvaFontRole::Action, alarm.width - 18.0),
        );
    }
    if grid.height >= 160.0
        && (field.eyebrow.is_some() || field.title.is_some() || field.subtitle.is_some())
    {
        // Reserve the same line advances used to place the text below.
        let advances = [26., 20., 14.];
        let height = 22.0
            + [
                field.eyebrow.is_some(),
                field.title.is_some(),
                field.subtitle.is_some(),
            ]
            .into_iter()
            .zip(advances)
            .filter_map(|(visible, dy)| visible.then_some(dy))
            .sum::<f32>()
            + if field.title.is_some() && field.subtitle.is_some() {
                5.0
            } else {
                0.0
            };
        let width = (grid.width * 0.76).min(320.0).min(grid.width - 16.0);
        let plate = ClipRect {
            x: grid.x + (grid.width - width) * 0.5,
            y: grid.y + grid.height * 0.91 - height,
            width,
            height,
        };
        output.push(item(
            clip,
            z + 3,
            Primitive::RoundedRect {
                rect: plate,
                radius: 8.0,
                color: colors.background,
            },
        ));
        output.push(item(
            clip,
            z + 4,
            Primitive::RoundedBorder {
                rect: plate,
                radius: 8.0,
                width: 2.0,
                color: colors.accent,
            },
        ));
        let inner = ClipRect {
            x: plate.x + 4.0,
            y: plate.y + 4.0,
            width: plate.width - 8.0,
            height: plate.height - 8.0,
        };
        output.push(item(
            clip,
            z + 4,
            Primitive::RoundedBorder {
                rect: inner,
                radius: 5.0,
                width: 2.0,
                color: colors.accent,
            },
        ));
        let mut y = inner.y + 7.0;
        for (index, text) in [&field.eyebrow, &field.title, &field.subtitle]
            .into_iter()
            .enumerate()
            .filter_map(|(index, text)| text.as_ref().map(|text| (index, text)))
        {
            let preferred = match (original, index) {
                (true, 0) => 25.0,
                (false, 0) => 22.0,
                (true, 1) => 20.0,
                (true, 2) => 13.0,
                (false, 1) => 10.0,
                (false, 2) => 9.0,
                _ => 13.0,
            };
            let size = fitted_size(
                text,
                preferred,
                inner.width - 24.0,
                if original { 0.5 } else { 0.62 },
            );
            label(
                output,
                clip,
                z + 5,
                [inner.x + 12.0, y],
                (text, colors.text),
                &field.theme,
                (size, EvaFontRole::Action, inner.width - 24.0),
            );
            y += advances[index];
            if index == 1 && field.subtitle.is_some() {
                output.push(item(
                    clip,
                    z + 5,
                    Primitive::Line {
                        from: [inner.x + 12.0, y],
                        to: [inner.x + inner.width - 12.0, y],
                        width: 2.0,
                        color: colors.accent,
                    },
                ));
                y += 5.0;
            }
        }
    }
}

#[cfg(test)]
mod alarm_tests {
    use super::{alarm_line_slices, fitted_size, label_horizontal_scale};
    use crate::{EvaFontRole, EvaPreset, EvaTheme};
    use bbui_style::ThemeKind;

    #[test]
    fn published_alarm_line_wraps_without_losing_its_state() {
        assert_eq!(
            alarm_line_slices("BARRIER INTEGRITY  /  COMPROMISED", 29),
            (
                [Some("BARRIER INTEGRITY  /"), Some("COMPROMISED"), None],
                false
            )
        );
        assert_eq!(
            alarm_line_slices("BARRIER INTEGRITY  /  COMPROMISED", 12),
            (
                [Some("BARRIER"), Some("INTEGRITY  /"), Some("COMPROMISED")],
                false,
            )
        );
    }

    #[test]
    fn long_chrome_labels_fit_compact_plates() {
        let text = "NERV / FIELD MONITOR";
        let size = fitted_size(text, 25.0, 116.0, 0.5);
        assert!(size < 25.0);
        assert!(text.chars().count() as f32 * size * 0.5 <= 116.0);
    }

    #[test]
    fn compact_alarm_and_tag_text_scale_inside_their_columns() {
        let original = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let scale =
            label_horizontal_scale("PATTERN BLUE", 9.0, 45.0, &original, EvaFontRole::Action);
        assert!(scale < 1.0);
        assert!(12.0 * 9.0 * 0.55 * scale <= 45.0);
        let tag = label_horizontal_scale("COMPROMISED", 9.0, 51.0, &original, EvaFontRole::Action);
        assert!(tag < 1.0);
        assert_eq!(
            label_horizontal_scale("SYNC", 16.0, 60.0, &original, EvaFontRole::Action),
            1.0
        );
    }
}
