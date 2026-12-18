use super::*;
use crate::cards::{ChamberVote, EvaShowCard, ShowCardContent};
use crate::{EvaFontRole, EvaPreset};
use bbui_core::{UiEnabled, UiFocus, UiParent};
use bbui_layout::UiLayoutResult;
use bbui_style::{Theme, ThemeKind};
use bbui_widgets::actions::{FittedText, paint_fitted_text, widget_paint_theme};

struct CardText<'a> {
    text: &'a str,
    origin: [f32; 2],
    width: f32,
    size: f32,
    color: Rgba,
    role: EvaFontRole,
    centered: bool,
    scale_x: f32,
    spacing: f32,
    outline: f32,
    wrap: bool,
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
        ([left, bottom], [right, bottom]),
        ([left, top], [left, bottom]),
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

fn inherited_enabled(world: &World, entity: Entity) -> bool {
    let mut current = Some(entity);
    let mut remaining = world.entities().len();
    while let Some(at) = current {
        if remaining == 0 {
            return false;
        }
        remaining -= 1;
        if world.get::<UiEnabled>(at).is_some_and(|enabled| !enabled.0) {
            return false;
        }
        current = world.get::<UiParent>(at).map(|parent| parent.0);
    }
    true
}

pub(crate) fn paint_show_card(paint: &mut PaintEntityContext<'_>) {
    let Some(card) = paint.world.get::<EvaShowCard>(paint.entity).cloned() else {
        return;
    };
    let Some(layout) = paint.world.get::<UiLayoutResult>(paint.entity).copied() else {
        return;
    };
    let theme = widget_paint_theme(paint.world, paint.entity);
    let focused = paint
        .world
        .get_resource::<UiFocus>()
        .and_then(|focus| focus.state(layout.window))
        .is_some_and(|state| state.focused == Some(paint.entity));
    let enabled = inherited_enabled(paint.world, paint.entity);
    paint_eva_show_card(
        paint.world,
        &card,
        ShowCardPaintState {
            rect: paint.rect,
            clip: paint.clip,
            z: paint.z,
            enabled,
            focused,
        },
        &theme,
        paint.output,
    );
}

pub(super) struct ShowCardPaintState {
    pub(super) rect: Rect,
    pub(super) clip: ClipRect,
    pub(super) z: i32,
    pub(super) enabled: bool,
    pub(super) focused: bool,
}

fn framed_border(
    card: &EvaShowCard,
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
    card: &EvaShowCard,
    clip: ClipRect,
    z: i32,
    text: CardText<'_>,
    theme: &Theme,
    output: &mut Vec<DrawItem>,
) {
    paint_fitted_text(
        world,
        clip,
        z,
        FittedText {
            text: text.text,
            origin: text.origin,
            width: text.width,
            size: text.size * card.theme.font_scale,
            color: text.color,
            face: card.theme.typography.face(text.role),
            centered: text.centered,
            scale_x: text.scale_x,
            spacing: text.spacing * card.theme.font_scale,
            outline: text.outline,
            wrap: text.wrap,
        },
        theme,
        output,
    );
}

fn chamber_preset_colors(theme: &crate::EvaTheme, vote: ChamberVote) -> (Rgba, Rgba, Rgba) {
    let p = theme.palette;
    if theme.preset == EvaPreset::Original {
        let fill = match vote {
            ChamberVote::Approved => p.nominal,
            ChamberVote::Rejected => p.danger.mix(p.background, 0.18),
            ChamberVote::Deliberating => p.secondary.mix(p.text, 0.28),
        };
        let ink = if theme.kind == ThemeKind::Dark {
            match vote {
                ChamberVote::Approved => p.background,
                ChamberVote::Rejected => p.background.mix(p.danger, 0.17),
                ChamberVote::Deliberating => p.background.mix(p.secondary, 0.14),
            }
        } else {
            p.text
        };
        return (fill, ink, p.live);
    }

    let ink = match vote {
        ChamberVote::Approved => p.live,
        ChamberVote::Rejected => p.danger,
        ChamberVote::Deliberating => p.secondary.mix(p.text, 0.4),
    };
    if theme.kind == ThemeKind::Light {
        let fill = if vote == ChamberVote::Rejected {
            p.surface.mix(p.danger, 0.1)
        } else {
            p.surface
        };
        return (fill, ink, p.surface.mix(ink, 0.42));
    }

    let border = match vote {
        ChamberVote::Approved => p.background.mix(p.live, 0.34),
        ChamberVote::Rejected => p.background.mix(p.danger, 0.5),
        ChamberVote::Deliberating => p.background.mix(p.secondary, 0.5),
    };
    let fill = match theme.preset {
        EvaPreset::Modern if vote == ChamberVote::Rejected => {
            p.background.mix(Rgba(0.494, 0.122, 0.063, 1.0), 0.3)
        }
        EvaPreset::Modern => p.raised,
        EvaPreset::Mono => p.raised,
        EvaPreset::Original => p.background,
    };
    (fill, ink, border)
}

pub(crate) fn paint_eva_show_card(
    world: &mut World,
    card: &EvaShowCard,
    state: ShowCardPaintState,
    theme: &Theme,
    output: &mut Vec<DrawItem>,
) {
    let ShowCardPaintState {
        rect,
        clip,
        z,
        enabled,
        focused,
    } = state;
    let original = card.theme.preset == EvaPreset::Original;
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
                    role: EvaFontRole::Serif,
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
                    role: EvaFontRole::Mincho,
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
                    role: if original {
                        EvaFontRole::Action
                    } else {
                        EvaFontRole::Wide
                    },
                    centered: false,
                    scale_x: 1.0,
                    spacing: if original { 1.1 } else { 0.55 },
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
                    role: EvaFontRole::Mono,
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
                    role: EvaFontRole::Display,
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
                    role: EvaFontRole::Action,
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
            let opacity = if enabled { 1.0 } else { 0.36 };
            let dim = |color: Rgba| color.with_alpha(color.3 * opacity);
            let (default_fill, default_ink, default_border) =
                chamber_preset_colors(&card.theme, *vote);
            let fill = card.visuals.background.unwrap_or(default_fill);
            let ink = card.visuals.foreground.unwrap_or(default_ink);
            let border = card.visuals.border.unwrap_or(default_border);
            let gradient = (card.visuals.gradient.len() >= 2).then(|| {
                std::array::from_fn(|index| {
                    dim(card.visuals.gradient[index % card.visuals.gradient.len()])
                })
            });
            output.push(item(
                clip,
                z,
                crate::gpu_paint::primitive(crate::gpu_paint::EvaGpuPaint::ChamferedRect {
                    rect: ClipRect::from(rect),
                    fill: dim(fill),
                    border: dim(border),
                    border_width: if original { 2.5 } else { 1.5 } * scale,
                    cut_x: 0.16,
                    cut_y: 0.2,
                    gradient,
                    gradient_phase: card.gradient_phase,
                }),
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
                    color: ink.with_alpha(ink.3 * 0.78),
                    role: EvaFontRole::Mono,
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
                    role: EvaFontRole::Action,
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
                    role: EvaFontRole::Mono,
                    centered: true,
                    scale_x: 1.0,
                    spacing: 0.0,
                    outline: 0.0,
                    wrap: false,
                },
                theme,
                output,
            );
            if enabled && focused {
                output.push(item(
                    clip,
                    z + 3,
                    crate::gpu_paint::primitive(crate::gpu_paint::EvaGpuPaint::ChamferedRect {
                        rect: ClipRect::from(rect),
                        fill: Rgba::TRANSPARENT,
                        border: palette.text,
                        border_width: 2.0 * scale,
                        cut_x: 0.16,
                        cut_y: 0.2,
                        gradient: None,
                        gradient_phase: 0.0,
                    }),
                ));
            }
        }
    }
}
