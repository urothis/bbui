use super::*;
use crate::actions::table_sync::compact_table_treatment;

pub(in crate::actions) struct TablePaintGeometry {
    pub rect: Rect,
    pub clip: ClipRect,
    pub z: i32,
}

pub(in crate::actions) fn paint_data_table_root(
    world: &World,
    owner: Entity,
    table: &DataTable,
    label: &str,
    geometry: TablePaintGeometry,
    theme: &Theme,
    output: &mut Vec<DrawItem>,
) {
    let TablePaintGeometry { rect, clip, z } = geometry;
    if let Some(fui) = compact_table_treatment(world, owner) {
        let style = world.get::<UiComputedStyle>(owner);
        let background = style
            .and_then(|style| style.color(UiStyleProperty::Background))
            .unwrap_or(theme.surface);
        let border = style
            .and_then(|style| style.color(UiStyleProperty::BorderColor))
            .unwrap_or(theme.border);
        output.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: ClipRect::from(rect),
                radius: 0.0,
                color: background,
            },
        ));
        push_rect_outline_with_width(
            rect,
            border,
            clip,
            z.saturating_add(1),
            if fui { 1.0 } else { 1.5 },
            output,
        );
        return;
    }
    let title_height = theme.control_height.max(1.0).min(rect.height.max(0.0));
    let column_height = theme
        .spacing
        .table
        .header_height
        .max(1.0)
        .min((rect.height - title_height).max(0.0));
    output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect: ClipRect::from(rect),
            radius: theme.corner_radius,
            color: theme.background,
        },
    ));
    output.push(item(
        clip,
        z.saturating_add(1),
        Primitive::RoundedRect {
            rect: ClipRect {
                height: title_height,
                ..ClipRect::from(rect)
            },
            radius: theme.corner_radius,
            color: theme.color(ThemeColorToken::DataTableTitleSurface),
        },
    ));
    output.push(item(
        clip,
        z.saturating_add(1),
        Primitive::RoundedRect {
            rect: ClipRect {
                x: rect.x,
                y: rect.y + title_height,
                width: rect.width,
                height: column_height,
            },
            radius: 0.0,
            color: theme.color(ThemeColorToken::DataTableHeaderSurface),
        },
    ));
    output.push(item(
        clip,
        z.saturating_add(2),
        styled_text_primitive(
            clip,
            [
                rect.x + theme.spacing.control.padding_x,
                rect.y + theme.spacing.control.padding_y,
            ],
            format!(
                "{label}  ·  {} rows × {} columns",
                table.rows.len(),
                table.columns.len()
            ),
            theme.text,
            theme,
            false,
        ),
    ));
    output.push(item(
        clip,
        z.saturating_add(2),
        Primitive::Line {
            from: [rect.x, rect.y + title_height + column_height],
            to: [rect.x + rect.width, rect.y + title_height + column_height],
            width: 1.0,
            color: theme.border,
        },
    ));
}

pub(in crate::actions) fn paint_data_table_header(
    world: &World,
    header: &DataTableHeaderControl,
    rect: Rect,
    clip: ClipRect,
    z: i32,
    theme: &Theme,
    output: &mut Vec<DrawItem>,
) {
    if let Some(fui) = compact_table_treatment(world, header.owner) {
        let density = rect.height / 30.0;
        let style = world.get::<UiComputedStyle>(header.owner);
        let accent = style
            .and_then(|style| style.color(UiStyleProperty::AccentColor))
            .unwrap_or(theme.focus);
        let border = style
            .and_then(|style| style.color(UiStyleProperty::BorderColor))
            .unwrap_or(theme.border);
        if !fui {
            let background = style
                .and_then(|style| style.color(UiStyleProperty::Background))
                .unwrap_or(theme.surface)
                .mix(accent, 0.08);
            output.push(item(
                clip,
                z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(rect),
                    radius: 0.0,
                    color: background,
                },
            ));
        }
        let sort_glyph = match header.sort_ascending {
            Some(true) => "  ↑",
            Some(false) => "  ↓",
            None => "",
        };
        let mut heading = styled_text_primitive_for_entity(
            world,
            header.owner,
            clip,
            TextPlacement {
                origin: [rect.x + 12.0 * density, rect.y + 9.0 * density],
                text: format!("{}{sort_glyph}", header.label),
            },
            accent,
            theme,
            false,
        );
        if let Some(face) = world.get::<TableHeaderFace>(header.owner)
            && let Primitive::TextWrapped {
                style: Some(text_style),
                ..
            } = &mut heading
        {
            let size = style
                .and_then(|style| style.scalar(UiStyleProperty::FontSize))
                .unwrap_or(12.5)
                * (12.0 / 12.5);
            let mut font = text_style
                .font
                .clone()
                .unwrap_or_else(|| ui_default_text_font(size));
            font.font = bevy_text::FontSource::list([
                bevy_text::FontSource::Family(face.0.family.clone().into()),
                bevy_text::FontSource::Family(bbui_text::UI_DEFAULT_FONT_FAMILY.into()),
                bevy_text::FontSource::Family(bbui_text::UI_SYMBOL_FONT_FAMILY.into()),
            ]);
            font.font_size = FontSize::Px(size);
            font.weight = bevy_text::FontWeight(face.0.weight);
            text_style.font = Some(font);
            text_style.line_height = Some(LineHeight::RelativeToFont(1.0));
            text_style.letter_spacing = LetterSpacing::Px(size * 0.08);
        }
        output.push(item(clip, z.saturating_add(1), heading));
        output.push(item(
            clip,
            z.saturating_add(1),
            Primitive::Line {
                from: [rect.x, rect.y + rect.height - 0.75],
                to: [rect.x + rect.width, rect.y + rect.height - 0.75],
                width: if fui { 1.0 } else { 1.5 },
                color: border,
            },
        ));
        return;
    }
    let background = if header.active {
        theme.color(ThemeColorToken::DataTableSelectedHeaderSurface)
    } else {
        theme.color(ThemeColorToken::DataTableHeaderSurface)
    };
    output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect: ClipRect::from(rect),
            radius: 0.0,
            color: background,
        },
    ));
    let sort_glyph = match header.sort_ascending {
        Some(true) => "  ↑",
        Some(false) => "  ↓",
        None => "",
    };
    output.push(item(
        clip,
        z.saturating_add(1),
        styled_text_primitive(
            clip,
            [
                rect.x + theme.spacing.table.cell_padding_x,
                rect.y + theme.spacing.table.cell_padding_y,
            ],
            format!("{}{sort_glyph}", header.label),
            theme.text,
            theme,
            false,
        ),
    ));
    output.push(item(
        clip,
        z.saturating_add(1),
        Primitive::Line {
            from: [
                rect.x + rect.width - 1.0,
                rect.y + theme.spacing.table.cell_padding_y.min(rect.height * 0.5),
            ],
            to: [
                rect.x + rect.width - 1.0,
                rect.y + rect.height - theme.spacing.table.cell_padding_y.min(rect.height * 0.5),
            ],
            width: 1.0,
            color: if header.active {
                theme.focus
            } else {
                theme.border
            },
        },
    ));
}

pub(in crate::actions) fn paint_data_table_cell(
    world: &World,
    cell: &DataTableCellControl,
    rect: Rect,
    clip: ClipRect,
    z: i32,
    theme: &Theme,
    output: &mut Vec<DrawItem>,
) {
    if compact_table_treatment(world, cell.owner).is_some() {
        let density = rect.height / 36.0;
        let style = world.get::<UiComputedStyle>(cell.owner);
        let background = style
            .and_then(|style| style.color(UiStyleProperty::Background))
            .unwrap_or(theme.surface);
        let foreground = style
            .and_then(|style| style.color(UiStyleProperty::Foreground))
            .unwrap_or(theme.text);
        let accent = style
            .and_then(|style| style.color(UiStyleProperty::AccentColor))
            .unwrap_or(theme.focus);
        let border = style
            .and_then(|style| style.color(UiStyleProperty::BorderColor))
            .unwrap_or(theme.border);
        if cell.active || cell.selected {
            output.push(item(
                clip,
                z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(rect),
                    radius: 0.0,
                    color: background.mix(accent, if cell.active { 0.14 } else { 0.08 }),
                },
            ));
        }
        output.push(item(
            clip,
            z.saturating_add(1),
            styled_text_primitive_for_entity(
                world,
                cell.owner,
                clip,
                TextPlacement {
                    origin: [rect.x + 12.0 * density, rect.y + 9.0 * density],
                    text: cell.value.clone(),
                },
                foreground,
                theme,
                false,
            ),
        ));
        if cell.row_index + 1
            < world
                .get::<DataTable>(cell.owner)
                .map_or(0, |table| table.rows.len())
        {
            output.push(item(
                clip,
                z.saturating_add(1),
                Primitive::Line {
                    from: [rect.x, rect.y + rect.height - 0.5],
                    to: [rect.x + rect.width, rect.y + rect.height - 0.5],
                    width: 1.0,
                    color: border.mix(background, 0.55),
                },
            ));
        }
        return;
    }
    let background = if cell.active {
        theme.color(ThemeColorToken::DataTableActiveCellSurface)
    } else if cell.selected {
        theme.color(ThemeColorToken::DataTableSelectedCellSurface)
    } else if cell.row_index % 2 == 1 {
        theme.surface.mix(theme.background, 0.24)
    } else {
        theme.surface
    };
    output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect: ClipRect::from(rect),
            radius: 0.0,
            color: background,
        },
    ));
    output.push(item(
        clip,
        z.saturating_add(1),
        styled_text_primitive(
            clip,
            [
                rect.x + theme.spacing.table.cell_padding_x,
                rect.y + theme.spacing.table.cell_padding_y,
            ],
            cell.value.clone(),
            theme.text,
            theme,
            false,
        ),
    ));
    output.push(item(
        clip,
        z.saturating_add(if cell.active { 3 } else { 2 }),
        Primitive::Line {
            from: [rect.x, rect.y + rect.height - 1.0],
            to: [rect.x + rect.width, rect.y + rect.height - 1.0],
            width: 1.0,
            color: if cell.active {
                theme.focus
            } else {
                theme.border.mix(theme.surface, 0.5)
            },
        },
    ));
    output.push(item(
        clip,
        z.saturating_add(2),
        Primitive::Line {
            from: [rect.x + rect.width - 1.0, rect.y + 4.0],
            to: [rect.x + rect.width - 1.0, rect.y + rect.height - 4.0],
            width: 1.0,
            color: theme.border.mix(theme.surface, 0.5),
        },
    ));
    if cell.active {
        output.push(item(
            clip,
            z.saturating_add(3),
            Primitive::Line {
                from: [rect.x + 1.0, rect.y + 1.0],
                to: [rect.x + 1.0, rect.y + rect.height - 1.0],
                width: 2.0,
                color: theme.focus,
            },
        ));
    }
}
