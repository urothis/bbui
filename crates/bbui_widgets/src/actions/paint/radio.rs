use super::*;

pub(in crate::actions) struct RadioGroupPaint<'a> {
    pub(in crate::actions) world: &'a World,
    pub(in crate::actions) entity: Entity,
    pub(in crate::actions) group: &'a RadioGroup,
    pub(in crate::actions) label: &'a str,
    pub(in crate::actions) rect: Rect,
    pub(in crate::actions) clip: ClipRect,
    pub(in crate::actions) z: i32,
    pub(in crate::actions) enabled: bool,
    pub(in crate::actions) theme: &'a Theme,
    pub(in crate::actions) row_cells: bool,
}

pub(in crate::actions) fn paint_radio_group(
    paint: RadioGroupPaint<'_>,
    output: &mut Vec<DrawItem>,
) {
    if paint.row_cells {
        paint_cell_radio_group(paint, output);
        return;
    }
    let RadioGroupPaint {
        world: _,
        entity: _,
        group,
        label,
        rect,
        clip,
        z,
        enabled,
        theme,
        row_cells: _,
    } = paint;
    let control_height = theme.control_height.max(1.0);
    let label_y = rect.y + (control_height - theme.font_size * theme.line_height).max(0.0) * 0.5;
    output.push(item(
        clip,
        z,
        styled_text_primitive(
            clip,
            [rect.x + theme.spacing.control.padding_x, label_y],
            label.to_owned(),
            if enabled && group.enabled {
                theme.text
            } else {
                theme.color(ThemeColorToken::ControlDisabledText)
            },
            theme,
            false,
        ),
    ));
    for (index, option) in group.options.iter().enumerate() {
        let row_y = rect.y + control_height * (index as f32 + 1.0);
        if row_y >= rect.y + rect.height {
            break;
        }
        let option_enabled = enabled && group.enabled && option.enabled;
        let diameter = (control_height - 8.0).clamp(8.0, 16.0);
        let circle = Rect {
            x: rect.x + theme.spacing.control.padding_x,
            y: row_y + (control_height - diameter) * 0.5,
            width: diameter,
            height: diameter,
        };
        let color = if option_enabled {
            theme.border
        } else {
            theme.color(ThemeColorToken::ControlDisabledMark)
        };
        output.push(item(
            clip,
            z.saturating_add(1 + index as i32 * 2),
            Primitive::Ellipse {
                rect: ClipRect::from(circle),
                color,
            },
        ));
        output.push(item(
            clip,
            z.saturating_add(2 + index as i32 * 2),
            Primitive::Ellipse {
                rect: ClipRect::from(circle.inset(2.0, 2.0, 2.0, 2.0)),
                color: theme.surface,
            },
        ));
        if group.selected == Some(index) {
            let inset = (diameter * 0.30).max(3.0);
            output.push(item(
                clip,
                z.saturating_add(3 + index as i32 * 2),
                Primitive::Ellipse {
                    rect: ClipRect::from(circle.inset(inset, inset, inset, inset)),
                    color: if option_enabled {
                        theme.accent
                    } else {
                        theme.color(ThemeColorToken::ControlDisabledMark)
                    },
                },
            ));
        }
        output.push(item(
            clip,
            z.saturating_add(2 + index as i32 * 2),
            styled_text_primitive(
                clip,
                [
                    circle.x + circle.width + theme.spacing.control.checkbox_label_gap,
                    row_y + (control_height - theme.font_size * theme.line_height).max(0.0) * 0.5,
                ],
                option.label.clone(),
                if option_enabled {
                    theme.text
                } else {
                    theme.color(ThemeColorToken::ControlDisabledText)
                },
                theme,
                false,
            ),
        ));
    }
}

fn paint_cell_radio_group(paint: RadioGroupPaint<'_>, output: &mut Vec<DrawItem>) {
    let RadioGroupPaint {
        world,
        entity,
        group,
        label,
        rect,
        clip,
        z,
        enabled,
        theme,
        row_cells: _,
    } = paint;
    let Some(metrics) = group.row_metrics else {
        return;
    };
    let count = group.options.len();
    let total = f32::from(metrics.header)
        + count as f32 * f32::from(metrics.row)
        + count.saturating_sub(1) as f32 * f32::from(metrics.gap);
    let scale = (rect.height / total.max(1.0)).max(0.0);
    let border_width = world
        .get::<UiComputedStyle>(entity)
        .and_then(|style| style.scalar(UiStyleProperty::BorderWidth))
        .unwrap_or(1.5)
        .clamp(0.0, 8.0);
    output.push(item(
        clip,
        z,
        styled_text_primitive_for_entity(
            world,
            entity,
            clip,
            TextPlacement {
                origin: [rect.x, rect.y],
                text: label.to_owned(),
            },
            theme.accent,
            theme,
            false,
        ),
    ));
    for (index, option) in group.options.iter().enumerate() {
        let row = metrics.rect(rect, index, count);
        if row.y >= rect.y + rect.height {
            break;
        }
        let base_z = z.saturating_add(1 + index as i32 * 5);
        let option_enabled = enabled && group.enabled && option.enabled;
        output.push(item(
            clip,
            base_z,
            Primitive::RoundedRect {
                rect: ClipRect::from(row),
                radius: theme.corner_radius,
                color: theme.surface,
            },
        ));
        if border_width > 0.0 {
            output.push(item(
                clip,
                base_z.saturating_add(1),
                Primitive::RoundedBorder {
                    rect: ClipRect::from(row),
                    radius: theme.corner_radius,
                    width: border_width,
                    color: theme.border,
                },
            ));
        }
        let circle = Rect {
            x: row.x + 12.0 * scale,
            y: row.y + (row.height - 18.0 * scale) * 0.5,
            width: 18.0 * scale,
            height: 18.0 * scale,
        };
        let ring = if option_enabled {
            theme.accent
        } else {
            theme.disabled
        };
        output.push(item(
            clip,
            base_z.saturating_add(2),
            Primitive::Ellipse {
                rect: ClipRect::from(circle),
                color: ring,
            },
        ));
        output.push(item(
            clip,
            base_z.saturating_add(3),
            Primitive::Ellipse {
                rect: ClipRect::from(circle.inset(
                    1.5 * scale,
                    1.5 * scale,
                    1.5 * scale,
                    1.5 * scale,
                )),
                color: theme.surface,
            },
        ));
        if group.selected == Some(index) {
            output.push(item(
                clip,
                base_z.saturating_add(4),
                Primitive::Ellipse {
                    rect: ClipRect::from(circle.inset(
                        5.0 * scale,
                        5.0 * scale,
                        5.0 * scale,
                        5.0 * scale,
                    )),
                    color: ring,
                },
            ));
        }
        output.push(item(
            clip,
            base_z.saturating_add(4),
            styled_text_primitive_for_entity(
                world,
                entity,
                clip,
                TextPlacement {
                    origin: [
                        circle.x + circle.width + 10.0 * scale,
                        row.y + (row.height - theme.font_size * theme.line_height) * 0.5,
                    ],
                    text: option.label.clone(),
                },
                if option_enabled {
                    theme.text
                } else {
                    theme.disabled
                },
                theme,
                false,
            ),
        ));
    }
}
