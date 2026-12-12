use super::*;
use crate::evangelion::{
    EvangelionFontRole, EvangelionPreset,
    cards::{ChamberVote, ShowCardContent},
};
use bbui_style::ThemeKind;
use bbui_text::UI_SYMBOL_FONT_FAMILY;
use bevy_text::{FontSource, FontWeight};

struct CardText<'a> {
    text: &'a str,
    origin: [f32; 2],
    width: f32,
    size: f32,
    color: Rgba,
    role: EvangelionFontRole,
    centered: bool,
    scale_x: f32,
    spacing: f32,
    outline: f32,
    wrap: bool,
}

fn framed_border(
    card: &EvangelionShowCard,
    rect: Rect,
    clip: ClipRect,
    z: i32,
    color: Rgba,
    width: f32,
    output: &mut Vec<DrawItem>,
) {
    if card.visuals.gradient.len() >= 2 {
        output.push(item(
            clip,
            z,
            Primitive::GradientBorder {
                rect: ClipRect::from(rect),
                radius: 0.0,
                width,
                colors: card.visuals.gradient.clone(),
                phase: card.gradient_phase,
            },
        ));
    } else {
        push_rect_outline_with_width(rect, color, clip, z, width, output);
    }
}

fn card_text(
    world: &mut World,
    card: &EvangelionShowCard,
    clip: ClipRect,
    z: i32,
    text: CardText<'_>,
    theme: &Theme,
    output: &mut Vec<DrawItem>,
) {
    let face = card.theme.typography.face(text.role);
    let font_size = text.size * card.theme.font_scale;
    let font = TextFont {
        font: FontSource::list([
            FontSource::Family(face.family.clone().into()),
            FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
        ]),
        weight: FontWeight(face.weight),
        ..TextFont::from_font_size(font_size)
    };
    let letter_spacing = LetterSpacing::Px(text.spacing * card.theme.font_scale);
    let mut origin = text.origin;
    if text.centered {
        let measured =
            measured_text_width_with_font(world, None, text.text, &font, letter_spacing, font_size)
                * text.scale_x;
        origin[0] += ((text.width - measured) * 0.5).max(0.0);
    }
    let mut primitive = styled_text_primitive(
        clip,
        origin,
        text.text.to_owned(),
        text.color,
        theme,
        text.wrap,
    );
    if let Primitive::TextWrapped {
        max_width,
        style: Some(style),
        ..
    } = &mut primitive
    {
        *max_width = text.width.max(1.0);
        style.font = Some(font);
        style.line_height = Some(LineHeight::RelativeToFont(1.0));
        style.justify = bevy_text::Justify::Left;
        style.horizontal_scale = text.scale_x;
        style.letter_spacing = letter_spacing;
        if text.outline > 0.0 {
            style.effect = Some(TextEffectRender {
                colors: [text.color; 4],
                fill: false,
                outline_width: text.outline,
                glow_radius: 0.0,
                glow_strength: 0.0,
                cycle_seconds: 0.0,
            });
        }
    }
    output.push(item(clip, z, primitive));
}

pub(in crate::actions) fn paint_evangelion_show_card(
    world: &mut World,
    card: &EvangelionShowCard,
    rect: Rect,
    clip: ClipRect,
    z: i32,
    theme: &Theme,
    output: &mut Vec<DrawItem>,
) {
    let original = card.theme.preset == EvangelionPreset::Original;
    let dark = card.theme.kind == ThemeKind::Dark;
    let scale = card.theme.density;
    let inset = 18.0 * scale;
    let palette = card.theme.palette;
    match &card.content {
        ShowCardContent::Episode {
            kicker,
            japanese,
            subtitle,
        } => {
            let fill = card.visuals.background.unwrap_or(if dark {
                Rgba(0.02, 0.02, 0.02, 1.0)
            } else {
                palette.surface
            });
            let ink = card.visuals.foreground.unwrap_or(if dark {
                Rgba(0.957, 0.945, 0.918, 1.0)
            } else {
                palette.text
            });
            let border = card
                .visuals
                .border
                .unwrap_or(if original { ink } else { palette.border });
            output.push(item(
                clip,
                z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(rect),
                    radius: 0.0,
                    color: fill,
                },
            ));
            framed_border(
                card,
                rect,
                clip,
                z + 1,
                border,
                if original { 2.0 } else { 1.0 } * scale,
                output,
            );
            card_text(
                world,
                card,
                clip,
                z + 2,
                CardText {
                    text: kicker,
                    origin: [rect.x + inset, rect.y + 20.0 * scale],
                    width: rect.width - 2.0 * inset,
                    size: 16.0,
                    color: ink,
                    role: EvangelionFontRole::Serif,
                    centered: false,
                    scale_x: 0.84,
                    spacing: 0.0,
                    outline: 0.0,
                    wrap: false,
                },
                theme,
                output,
            );
            card_text(
                world,
                card,
                clip,
                z + 2,
                CardText {
                    text: japanese,
                    origin: [rect.x + inset, rect.y + 65.0 * scale],
                    width: (rect.width - 2.0 * inset) / 0.76,
                    size: 40.0,
                    color: ink,
                    role: EvangelionFontRole::Mincho,
                    centered: false,
                    scale_x: 0.76,
                    spacing: 0.0,
                    outline: 0.0,
                    wrap: false,
                },
                theme,
                output,
            );
            let divider_y = rect.y + rect.height - 38.0 * scale;
            output.push(item(
                clip,
                z + 2,
                Primitive::Line {
                    from: [rect.x + inset, divider_y],
                    to: [rect.x + rect.width - inset, divider_y],
                    width: 1.0,
                    color: ink.with_alpha(0.35),
                },
            ));
            card_text(
                world,
                card,
                clip,
                z + 2,
                CardText {
                    text: subtitle,
                    origin: [rect.x + inset, divider_y + 8.0 * scale],
                    width: rect.width - 2.0 * inset,
                    size: 11.0,
                    color: ink.with_alpha(if dark { 0.7 } else { 0.9 }),
                    role: EvangelionFontRole::Action,
                    centered: false,
                    scale_x: 1.0,
                    spacing: 1.1,
                    outline: 0.0,
                    wrap: true,
                },
                theme,
                output,
            );
        }
        ShowCardContent::Monolith {
            council,
            number,
            label,
        } => {
            let fill = card.visuals.background.unwrap_or(if dark {
                Rgba(0.024, 0.024, 0.031, 1.0)
            } else {
                palette.surface
            });
            let ink = card.visuals.foreground.unwrap_or(if dark {
                Rgba(0.957, 0.945, 0.918, 1.0)
            } else {
                palette.text
            });
            let border = card.visuals.border.unwrap_or(ink.with_alpha(0.55));
            output.push(item(
                clip,
                z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(rect),
                    radius: 0.0,
                    color: fill,
                },
            ));
            framed_border(
                card,
                rect,
                clip,
                z + 1,
                border,
                if original { 2.0 } else { 1.0 } * scale,
                output,
            );
            card_text(
                world,
                card,
                clip,
                z + 2,
                CardText {
                    text: council,
                    origin: [rect.x + inset, rect.y + 20.0 * scale],
                    width: rect.width - 2.0 * inset,
                    size: 11.0,
                    color: ink.with_alpha(if dark { 0.6 } else { 0.9 }),
                    role: EvangelionFontRole::Mono,
                    centered: true,
                    scale_x: 1.0,
                    spacing: 1.3,
                    outline: 0.0,
                    wrap: false,
                },
                theme,
                output,
            );
            card_text(
                world,
                card,
                clip,
                z + 2,
                CardText {
                    text: number,
                    origin: [rect.x + inset, rect.y + 54.0 * scale],
                    width: rect.width - 2.0 * inset,
                    size: 84.0,
                    color: ink,
                    role: EvangelionFontRole::Display,
                    centered: true,
                    scale_x: 1.0,
                    spacing: 3.3,
                    outline: 2.0 * scale,
                    wrap: false,
                },
                theme,
                output,
            );
            let divider_y = rect.y + rect.height - 43.0 * scale;
            output.push(item(
                clip,
                z + 2,
                Primitive::Line {
                    from: [rect.x + inset, divider_y],
                    to: [rect.x + rect.width - inset, divider_y],
                    width: if original { 1.5 } else { 1.0 },
                    color: palette.danger,
                },
            ));
            card_text(
                world,
                card,
                clip,
                z + 2,
                CardText {
                    text: label,
                    origin: [rect.x + inset, divider_y + 9.0 * scale],
                    width: rect.width - 2.0 * inset,
                    size: 17.0,
                    color: ink,
                    role: EvangelionFontRole::Action,
                    centered: true,
                    scale_x: 1.0,
                    spacing: 3.1,
                    outline: 0.0,
                    wrap: false,
                },
                theme,
                output,
            );
        }
        ShowCardContent::Chamber { code, name, vote } => {
            let fill = card.visuals.background.unwrap_or(match vote {
                ChamberVote::Approved => palette.nominal,
                ChamberVote::Rejected => palette.danger,
                ChamberVote::Deliberating => palette.secondary,
            });
            let ink = card.visuals.foreground.unwrap_or(if dark {
                Rgba(0.024, 0.039, 0.031, 1.0)
            } else {
                palette.background
            });
            let border = card.visuals.border.unwrap_or(palette.live);
            let gradient = (card.visuals.gradient.len() >= 2).then(|| {
                std::array::from_fn(|index| {
                    card.visuals.gradient[index % card.visuals.gradient.len()]
                })
            });
            output.push(item(
                clip,
                z,
                Primitive::ChamferedRect {
                    rect: ClipRect::from(rect),
                    fill,
                    border,
                    border_width: 2.5 * scale,
                    cut_x: 0.16,
                    cut_y: 0.2,
                    gradient,
                    gradient_phase: card.gradient_phase,
                },
            ));
            card_text(
                world,
                card,
                clip,
                z + 2,
                CardText {
                    text: code,
                    origin: [rect.x + inset, rect.y + 18.0 * scale],
                    width: rect.width - 2.0 * inset,
                    size: 11.0,
                    color: ink.with_alpha(0.78),
                    role: EvangelionFontRole::Mono,
                    centered: false,
                    scale_x: 1.0,
                    spacing: 0.0,
                    outline: 0.0,
                    wrap: false,
                },
                theme,
                output,
            );
            card_text(
                world,
                card,
                clip,
                z + 2,
                CardText {
                    text: name,
                    origin: [rect.x + inset, rect.y + rect.height * 0.44],
                    width: rect.width - 2.0 * inset,
                    size: 32.0,
                    color: ink,
                    role: EvangelionFontRole::Action,
                    centered: true,
                    scale_x: 1.0,
                    spacing: 1.3,
                    outline: 0.0,
                    wrap: false,
                },
                theme,
                output,
            );
            card_text(
                world,
                card,
                clip,
                z + 2,
                CardText {
                    text: vote.label(),
                    origin: [rect.x + inset, rect.y + rect.height - 48.0 * scale],
                    width: rect.width - 2.0 * inset,
                    size: 13.0,
                    color: ink,
                    role: EvangelionFontRole::Mono,
                    centered: true,
                    scale_x: 1.0,
                    spacing: 0.0,
                    outline: 0.0,
                    wrap: false,
                },
                theme,
                output,
            );
        }
    }
}
