use super::*;
use crate::{
    EvaFontRole, EvaPreset,
    disclosures::{DisclosureKind, EvaDisclosure},
};
use bbui_style::Theme;
use bbui_text::UI_SYMBOL_FONT_FAMILY;
use bbui_widgets::{
    Panel,
    actions::{
        FittedText, measured_text_width_with_font, paint_fitted_text,
        paint_fitted_text_with_measured_width, widget_paint_theme,
    },
};
use bevy_text::{FontSource, LetterSpacing, TextFont};

struct DisclosureGeometry {
    pub rect: Rect,
    pub clip: ClipRect,
    pub z: i32,
}

fn accordion_text_columns(
    world: &mut World,
    rect: Rect,
    density: f32,
    font_scale: f32,
    japanese: &str,
    face: &bbui_text::UiFontFace,
) -> (f32, f32, f32, f32) {
    // Source grid: 14px outer padding, 28px number, 16px chevron, and
    // three 10px gaps. The Japanese column is sized by its actual glyphs.
    let remaining = (rect.width - 102.0 * density).max(0.0);
    let measured_japanese_width = if japanese.is_empty() {
        0.0
    } else {
        let size = 15.0 * font_scale;
        let font = TextFont {
            font: FontSource::list([
                FontSource::Family(face.family.clone().into()),
                FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
            ]),
            weight: bevy_text::FontWeight(face.weight),
            ..TextFont::from_font_size(size)
        };
        measured_text_width_with_font(world, None, japanese, &font, LetterSpacing::default(), size)
    };
    let japanese_width = (measured_japanese_width * 0.78).min(remaining);
    let title_width = remaining - japanese_width;
    let japanese_x = rect.x + rect.width - 40.0 * density - japanese_width;
    (
        title_width,
        japanese_x,
        japanese_width,
        measured_japanese_width,
    )
}

pub(crate) fn paint_eva_disclosure(paint: &mut PaintEntityContext<'_>) {
    let Some(disclosure) = paint.world.get::<EvaDisclosure>(paint.entity).cloned() else {
        return;
    };
    let Some(panel) = paint.world.get::<Panel>(paint.entity).cloned() else {
        return;
    };
    let theme = widget_paint_theme(paint.world, paint.entity);
    paint_disclosure(
        paint.world,
        &panel,
        &disclosure,
        DisclosureGeometry {
            rect: paint.rect,
            clip: paint.clip,
            z: paint.z,
        },
        &theme,
        paint.output,
    );
}

fn paint_disclosure(
    world: &mut World,
    panel: &Panel,
    disclosure: &EvaDisclosure,
    geometry: DisclosureGeometry,
    theme: &Theme,
    output: &mut Vec<DrawItem>,
) {
    let DisclosureGeometry { rect, clip, z } = geometry;
    let palette = disclosure.theme.palette;
    let scale = disclosure.theme.density;
    let fui = disclosure.theme.preset != EvaPreset::Original;
    let accent = disclosure.visuals.accent.unwrap_or(palette.live);
    let ink = disclosure.visuals.foreground.unwrap_or(palette.text);
    let background = disclosure.visuals.background.unwrap_or(palette.surface);
    let border = disclosure.visuals.border.unwrap_or(palette.border);
    let header_height = rect.height.min(disclosure.header_height());
    let painted_rect = Rect {
        height: header_height + (rect.height - header_height).max(0.0) * panel.state.progress,
        ..rect
    };
    output.push(item(
        clip,
        z,
        Primitive::RoundedRect {
            rect: ClipRect::from(painted_rect),
            radius: disclosure.theme.corner_radius,
            color: background,
        },
    ));
    match &disclosure.kind {
        DisclosureKind::Accordion {
            number,
            japanese,
            last,
        } => {
            let compact = rect.width < 300.0 * scale;
            let (title_width, japanese_x, japanese_width, measured_japanese_width) =
                accordion_text_columns(
                    world,
                    rect,
                    scale,
                    disclosure.theme.font_scale,
                    japanese,
                    disclosure.theme.typography.face(EvaFontRole::Mincho),
                );
            if panel.state.target_expanded && !fui {
                output.push(item(
                    clip,
                    z + 1,
                    Primitive::RoundedRect {
                        rect: ClipRect::from(Rect {
                            height: header_height,
                            ..rect
                        }),
                        radius: 0.0,
                        color: palette.raised,
                    },
                ));
            }
            if panel.state.target_expanded && fui {
                output.push(item(
                    clip,
                    z + 2,
                    Primitive::RoundedRect {
                        rect: ClipRect {
                            x: rect.x,
                            y: rect.y,
                            width: 2.0 * scale,
                            height: header_height,
                        },
                        radius: 0.0,
                        color: accent,
                    },
                ));
            }
            let title_color = if panel.state.target_expanded {
                accent
            } else {
                ink
            };
            paint_fitted_text(
                world,
                clip,
                z + 2,
                FittedText {
                    text: number,
                    origin: [
                        rect.x + 14.0 * scale,
                        rect.y + if compact { 5.0 } else { 15.0 } * scale,
                    ],
                    width: 28.0 * scale,
                    size: 12.0 * disclosure.theme.font_scale,
                    color: accent,
                    face: disclosure.theme.typography.face(EvaFontRole::Mono),
                    centered: false,
                    scale_x: 1.0,
                    spacing: 0.0,
                    outline: 0.0,
                    wrap: false,
                },
                theme,
                output,
            );
            let compact_title_width = (rect.width - 28.0 * scale).max(0.0);
            if title_width > 0.0 || compact_title_width > 0.0 {
                paint_fitted_text(
                    world,
                    clip,
                    z + 2,
                    FittedText {
                        text: &panel.title,
                        origin: [
                            rect.x + if compact { 14.0 } else { 52.0 } * scale,
                            rect.y + if compact { 22.0 } else { 12.0 } * scale,
                        ],
                        width: if compact {
                            compact_title_width
                        } else {
                            title_width
                        },
                        size: 16.0 * disclosure.theme.font_scale,
                        color: title_color,
                        face: disclosure.theme.typography.face(EvaFontRole::Action),
                        centered: false,
                        scale_x: 1.0,
                        spacing: 0.8,
                        outline: 0.0,
                        wrap: false,
                    },
                    theme,
                    output,
                );
            }
            if !japanese.is_empty() && japanese_width > 0.0 {
                paint_fitted_text_with_measured_width(
                    world,
                    clip,
                    z + 2,
                    FittedText {
                        text: japanese,
                        origin: [
                            if compact {
                                rect.x + 50.0 * scale
                            } else {
                                japanese_x
                            },
                            rect.y + if compact { 5.0 } else { 13.0 } * scale,
                        ],
                        width: japanese_width,
                        size: 15.0 * disclosure.theme.font_scale,
                        color: accent,
                        face: disclosure.theme.typography.face(EvaFontRole::Mincho),
                        centered: true,
                        scale_x: 0.78,
                        spacing: 0.0,
                        outline: 0.0,
                        wrap: false,
                    },
                    measured_japanese_width,
                    theme,
                    output,
                );
            }
            paint_fitted_text(
                world,
                clip,
                z + 2,
                FittedText {
                    text: if panel.state.target_expanded {
                        "▾"
                    } else {
                        "▸"
                    },
                    origin: [
                        rect.x + rect.width - 29.0 * scale,
                        rect.y + if compact { 5.0 } else { 13.0 } * scale,
                    ],
                    width: 16.0 * scale,
                    size: 13.0 * disclosure.theme.font_scale,
                    color: accent,
                    face: disclosure.theme.typography.face(EvaFontRole::Action),
                    centered: true,
                    scale_x: 1.0,
                    spacing: 0.0,
                    outline: 0.0,
                    wrap: false,
                },
                theme,
                output,
            );
            if !*last {
                output.push(item(
                    clip,
                    z + 2,
                    Primitive::Line {
                        from: [rect.x, painted_rect.y + painted_rect.height - 0.5],
                        to: [
                            rect.x + rect.width,
                            painted_rect.y + painted_rect.height - 0.5,
                        ],
                        width: 1.0,
                        color: border.mix(background, 0.55),
                    },
                ));
            }
        }
        DisclosureKind::Collapsible {
            japanese,
            reveal_label,
            conceal_label,
        } => {
            let compact = rect.width < 300.0 * scale;
            let heading_width = (rect.width - 132.0 * scale).max(0.0);
            if disclosure.visuals.gradient.len() >= 2 {
                output.push(item(
                    clip,
                    z + 1,
                    Primitive::GradientBorder {
                        rect: ClipRect::from(painted_rect),
                        radius: disclosure.theme.corner_radius,
                        width: 2.0 * scale,
                        colors: disclosure.visuals.gradient.clone(),
                        phase: 0.0,
                    },
                ));
            } else {
                push_rect_outline_with_width(
                    painted_rect,
                    border,
                    clip,
                    z + 1,
                    if fui { 1.0 } else { 2.0 } * scale,
                    output,
                );
            }
            if !japanese.is_empty() && heading_width > 0.0 {
                paint_fitted_text(
                    world,
                    clip,
                    z + 2,
                    FittedText {
                        text: japanese,
                        origin: [rect.x + 14.0 * scale, rect.y + 12.0 * scale],
                        width: heading_width,
                        size: 12.0 * disclosure.theme.font_scale,
                        color: accent,
                        face: disclosure.theme.typography.face(EvaFontRole::Mincho),
                        centered: false,
                        scale_x: 1.0,
                        spacing: 0.0,
                        outline: 0.0,
                        wrap: false,
                    },
                    theme,
                    output,
                );
            }
            if heading_width > 0.0 {
                paint_fitted_text(
                    world,
                    clip,
                    z + 2,
                    FittedText {
                        text: &panel.title,
                        origin: [rect.x + 14.0 * scale, rect.y + 29.0 * scale],
                        width: heading_width,
                        size: if compact { 14.0 } else { 17.0 } * disclosure.theme.font_scale,
                        color: ink,
                        face: disclosure.theme.typography.face(EvaFontRole::Action),
                        centered: false,
                        scale_x: 1.0,
                        spacing: 1.0,
                        outline: 0.0,
                        wrap: compact,
                    },
                    theme,
                    output,
                );
            }
            let action = Rect {
                x: rect.x + rect.width - 106.0 * scale,
                y: rect.y + 17.0 * scale,
                width: 92.0 * scale,
                height: 30.0 * scale,
            };
            output.push(item(
                clip,
                z + 2,
                Primitive::RoundedBorder {
                    rect: ClipRect::from(action),
                    radius: 0.0,
                    width: if fui { 1.0 } else { 1.5 } * scale,
                    color: accent,
                },
            ));
            paint_fitted_text(
                world,
                clip,
                z + 3,
                FittedText {
                    text: if panel.state.target_expanded {
                        conceal_label
                    } else {
                        reveal_label
                    },
                    origin: [action.x + 4.0 * scale, action.y + 8.0 * scale],
                    width: action.width - 8.0 * scale,
                    size: 12.0 * disclosure.theme.font_scale,
                    color: accent,
                    face: disclosure.theme.typography.face(EvaFontRole::Action),
                    centered: true,
                    scale_x: 1.0,
                    spacing: 0.6,
                    outline: 0.0,
                    wrap: false,
                },
                theme,
                output,
            );
        }
    }
    if panel.state.progress > 0.0 {
        output.push(item(
            clip,
            z + 2,
            Primitive::Line {
                from: [rect.x, rect.y + header_height],
                to: [rect.x + rect.width, rect.y + header_height],
                width: 1.0,
                color: border.mix(background, 0.55),
            },
        ));
    }
}

fn push_rect_outline_with_width(
    rect: Rect,
    color: Rgba,
    clip: ClipRect,
    z: i32,
    width: f32,
    output: &mut Vec<DrawItem>,
) {
    let inset = width * 0.5;
    let left = rect.x + inset;
    let top = rect.y + inset;
    let right = rect.x + rect.width - inset;
    let bottom = rect.y + rect.height - inset;
    for (from, to) in [
        ([left, top], [right, top]),
        ([right, top], [right, bottom]),
        ([left, bottom], [left, top]),
    ] {
        output.push(item(
            clip,
            z,
            Primitive::Line {
                from,
                to,
                width,
                color,
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accordion_grid_sizes_japanese_by_glyphs_and_leaves_title_space() {
        let mut world = World::new();
        let theme = crate::EvaTheme::default();
        let face = theme.typography.face(EvaFontRole::Mincho);
        let wide = Rect {
            x: 20.0,
            y: 0.0,
            width: 540.0,
            height: 42.0,
        };
        let (title, jp_x, jp_width, _) =
            accordion_text_columns(&mut world, wide, 1.0, 1.0, "起動制御", face);
        assert!(title > 300.0);
        assert!(jp_width > 0.0);
        assert!((wide.x + 52.0 + title + 10.0 - jp_x).abs() < 0.01);
        assert!((jp_x + jp_width - (wide.x + wide.width - 40.0)).abs() < 0.01);

        let narrow = Rect {
            width: 220.0,
            ..wide
        };
        let (narrow_title, narrow_jp_x, narrow_jp_width, _) =
            accordion_text_columns(&mut world, narrow, 1.0, 1.0, "起動制御", face);
        assert!(narrow_title < title);
        assert!(narrow_title >= 0.0);
        assert!(narrow_jp_width <= jp_width);
        assert!((narrow.x + 52.0 + narrow_title + 10.0 - narrow_jp_x).abs() < 0.01);

        let (plain_title, _, plain_jp_width, _) =
            accordion_text_columns(&mut world, narrow, 1.0, 1.0, "", face);
        assert_eq!(plain_jp_width, 0.0);
        assert_eq!(plain_title, 118.0);
    }
}
