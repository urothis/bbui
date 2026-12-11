use super::*;
use crate::evangelion::hex_field::{EvangelionHexField, HexFieldMode};

fn label(
    output: &mut Vec<DrawItem>,
    clip: ClipRect,
    z: i32,
    x: f32,
    y: f32,
    value: &str,
    color: Rgba,
) {
    output.push(item(
        clip,
        z,
        Primitive::Text {
            origin: [x, y],
            text: value.to_owned(),
            color,
        },
    ));
}

pub(super) fn paint_evangelion_hex_field(paint: &mut PaintEntityContext<'_>) {
    let Some(field) = paint.world.get::<EvangelionHexField>(paint.entity) else {
        return;
    };
    if field.validate().is_err() {
        return;
    }
    let rect = ClipRect::from(paint.rect);
    if rect.width < 160.0 || rect.height < 100.0 {
        return;
    }
    let clip = paint.clip;
    let z = paint.z;
    let output = &mut *paint.output;
    let colors = field.colors;
    let (top_height, bottom_height) = field.band_heights(rect.height);
    let top_band = top_height > 0.0;
    let bottom_band = bottom_height > 0.0;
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
    output.push(item(
        clip,
        z + 1,
        Primitive::HexField {
            rect: grid,
            cell_radius: field.cell_radius,
            line_width: field.line_width,
            progress: field.progress,
            mode: field.mode.shader_code(),
            pointer: field.pointer.unwrap_or([-1.0, -1.0]),
            background: colors.background,
            grid: colors.grid,
            active: field
                .active_gradient
                .map_or(colors.active, |gradient| gradient[0]),
            active_end: field
                .active_gradient
                .map_or(colors.active, |gradient| gradient[1]),
            accent: colors.accent,
            ripple: field.ripple.map_or([-1.0, -1.0, -1.0], |ripple| {
                [ripple.origin[0], ripple.origin[1], ripple.progress]
            }),
        },
    ));
    if field.frame {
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
    if top_band {
        output.push(item(
            clip,
            z + 2,
            Primitive::RoundedRect {
                rect: ClipRect {
                    height: top_height,
                    ..rect
                },
                radius: 0.0,
                color: field.theme.palette.raised,
            },
        ));
        if let Some(eyebrow) = &field.eyebrow {
            label(
                output,
                clip,
                z + 3,
                rect.x + 12.0,
                rect.y + 5.0,
                eyebrow,
                colors.muted,
            );
        }
        if let Some(title) = &field.title {
            label(
                output,
                clip,
                z + 3,
                rect.x + 12.0,
                rect.y + 26.0,
                title,
                colors.text,
            );
        }
        if let Some(subtitle) = &field.subtitle {
            let x = rect.x + rect.width - (subtitle.chars().count() as f32 * 8.5 + 18.0);
            label(
                output,
                clip,
                z + 3,
                x.max(rect.x + rect.width * 0.56),
                rect.y + 26.0,
                subtitle,
                colors.muted,
            );
        }
    }
    if bottom_band {
        output.push(item(
            clip,
            z + 2,
            Primitive::RoundedRect {
                rect: ClipRect {
                    y: rect.y + rect.height - bottom_height,
                    height: bottom_height,
                    ..rect
                },
                radius: 0.0,
                color: field.theme.palette.raised,
            },
        ));
        let y = rect.y + rect.height - bottom_height + 9.0;
        if let Some(nameplate) = &field.nameplate {
            label(
                output,
                clip,
                z + 3,
                rect.x + 12.0,
                y,
                nameplate,
                colors.text,
            );
        }
        let first_slot = usize::from(field.nameplate.is_some());
        for (index, tag) in field.tags.iter().enumerate() {
            let slot = first_slot + index;
            let x = rect.x + 12.0 + (slot % 2) as f32 * rect.width * 0.5;
            let row_y = y + (slot / 2) as f32 * 20.0;
            label(output, clip, z + 3, x, row_y, &tag.code, colors.accent);
            label(
                output,
                clip,
                z + 3,
                x + tag.code.chars().count() as f32 * 8.0 + 7.0,
                row_y,
                &tag.label,
                colors.muted,
            );
        }
    }
    if field.label && grid.height >= 54.0 {
        let mode = match field.mode {
            HexFieldMode::Operation => "OPERATION ACTIVE",
            HexFieldMode::Breach => "PATTERN BREACH",
            HexFieldMode::Spread => "FIELD PROPAGATION",
        };
        let text = field.alarm_word.as_deref().unwrap_or(mode);
        let label_width = (text.chars().count() as f32 * 8.3 + 30.0).min(grid.width - 16.0);
        let label_rect = ClipRect {
            x: grid.x + (grid.width - label_width) * 0.5,
            y: grid.y + (grid.height - 36.0) * 0.5,
            width: label_width,
            height: 36.0,
        };
        output.push(item(
            clip,
            z + 2,
            Primitive::RoundedRect {
                rect: label_rect,
                radius: 0.0,
                color: colors.background,
            },
        ));
        output.push(item(
            clip,
            z + 3,
            Primitive::RoundedBorder {
                rect: label_rect,
                radius: 0.0,
                width: 1.0,
                color: if field.mode == HexFieldMode::Breach {
                    field.theme.palette.danger
                } else {
                    colors.accent
                },
            },
        ));
        label(
            output,
            clip,
            z + 4,
            label_rect.x + 14.0,
            label_rect.y + 9.0,
            text,
            colors.text,
        );
        if let Some(line) = &field.alarm_line {
            let alarm = ClipRect {
                x: grid.x,
                y: grid.y + grid.height - 29.0,
                width: grid.width,
                height: 29.0,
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
            label(
                output,
                clip,
                z + 4,
                grid.x + 12.0,
                alarm.y + 6.0,
                line,
                field.theme.palette.danger,
            );
        }
    }
}
