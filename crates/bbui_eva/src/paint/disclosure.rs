use super::*;
use crate::{
    EvaFontRole, EvaPreset,
    disclosures::{DisclosureKind, EvaDisclosure},
};
use bbui_style::Theme;
use bbui_widgets::{
    Panel,
    actions::{FittedText, paint_fitted_text, widget_paint_theme},
};

struct DisclosureGeometry {
    pub rect: Rect,
    pub clip: ClipRect,
    pub z: i32,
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
                    origin: [rect.x + 14.0 * scale, rect.y + 15.0 * scale],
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
            paint_fitted_text(
                world,
                clip,
                z + 2,
                FittedText {
                    text: &panel.title,
                    origin: [rect.x + 52.0 * scale, rect.y + 12.0 * scale],
                    width: (rect.width - 214.0 * scale).max(50.0),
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
            if !japanese.is_empty() {
                paint_fitted_text(
                    world,
                    clip,
                    z + 2,
                    FittedText {
                        text: japanese,
                        origin: [rect.x + rect.width - 156.0 * scale, rect.y + 13.0 * scale],
                        width: 112.0 * scale,
                        size: 15.0 * disclosure.theme.font_scale,
                        color: accent,
                        face: disclosure.theme.typography.face(EvaFontRole::Mincho),
                        centered: true,
                        scale_x: 0.78,
                        spacing: 0.0,
                        outline: 0.0,
                        wrap: false,
                    },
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
                    origin: [rect.x + rect.width - 29.0 * scale, rect.y + 13.0 * scale],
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
            if !japanese.is_empty() {
                paint_fitted_text(
                    world,
                    clip,
                    z + 2,
                    FittedText {
                        text: japanese,
                        origin: [rect.x + 14.0 * scale, rect.y + 12.0 * scale],
                        width: rect.width - 132.0 * scale,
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
            paint_fitted_text(
                world,
                clip,
                z + 2,
                FittedText {
                    text: &panel.title,
                    origin: [rect.x + 14.0 * scale, rect.y + 29.0 * scale],
                    width: rect.width - 160.0 * scale,
                    size: 17.0 * disclosure.theme.font_scale,
                    color: ink,
                    face: disclosure.theme.typography.face(EvaFontRole::Action),
                    centered: false,
                    scale_x: 1.0,
                    spacing: 1.0,
                    outline: 0.0,
                    wrap: false,
                },
                theme,
                output,
            );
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
