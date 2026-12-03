use super::*;

fn tone_color(tone: IndicatorTone, theme: &Theme) -> Rgba {
    match tone {
        IndicatorTone::Neutral => theme.text_muted,
        IndicatorTone::Accent => theme.accent,
        IndicatorTone::Success => theme.color(ThemeColorToken::Success),
        IndicatorTone::Warning => theme.color(ThemeColorToken::Warning),
        IndicatorTone::Error => theme.error,
    }
}

fn readable_badge_text(background: Rgba) -> Rgba {
    let luminance = 0.2126 * background.0 + 0.7152 * background.1 + 0.0722 * background.2;
    if luminance > 0.57 {
        Rgba(0.08, 0.09, 0.11, 1.0)
    } else {
        Rgba(1.0, 1.0, 1.0, 1.0)
    }
}

fn relative_luminance(color: Rgba) -> f32 {
    let linear = |channel: f32| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.0) + 0.7152 * linear(color.1) + 0.0722 * linear(color.2)
}

fn gradient_text_color(colors: &[Rgba]) -> Rgba {
    let dark = Rgba(0.08, 0.09, 0.11, 1.0);
    let light = Rgba(1.0, 1.0, 1.0, 1.0);
    let dark_luminance = relative_luminance(dark);
    let worst_dark = colors
        .iter()
        .map(|color| (relative_luminance(*color) + 0.05) / (dark_luminance + 0.05))
        .fold(f32::INFINITY, f32::min);
    let worst_light = colors
        .iter()
        .map(|color| 1.05 / (relative_luminance(*color) + 0.05))
        .fold(f32::INFINITY, f32::min);
    if worst_dark >= worst_light {
        dark
    } else {
        light
    }
}

fn gradient_blend(theme: &Theme) -> f32 {
    if theme.kind == bbui_style::ThemeKind::Dark {
        0.4
    } else {
        0.85
    }
}

fn paint_gradient_fill(
    paint: &mut PaintEntityContext<'_>,
    gradient: &IndicatorGradient,
    rect: ClipRect,
    radius: f32,
    base: Rgba,
    blend: f32,
    z: i32,
) -> Option<Rgba> {
    if gradient.colors.len() < 2
        || !gradient.phase.is_finite()
        || rect.width <= 0.0
        || rect.height <= 0.0
    {
        return None;
    }
    let colors: Vec<_> = gradient
        .colors
        .iter()
        .map(|color| color.resolve(paint.theme))
        .collect();
    if colors.iter().any(|color| !color.is_finite()) {
        return None;
    }
    let tinted: Vec<_> = colors
        .into_iter()
        .map(|color| base.mix(color, blend))
        .collect();
    let text_color = gradient_text_color(&tinted);
    let stops = progress::palette_stops(&tinted, 0.0, 1.0, gradient.phase);
    paint.output.push(item(
        paint.clip,
        z,
        Primitive::RoundedLinearGradient {
            rect,
            radius,
            stops,
        },
    ));
    Some(text_color)
}

fn centered_text(paint: &mut PaintEntityContext<'_>, text: String, color: Rgba) {
    let width = measured_text_width(paint.world, paint.entity, &text, paint.theme);
    let origin = [
        paint.rect.x + ((paint.rect.width - width) * 0.5).max(0.0),
        paint.rect.y
            + ((paint.rect.height - paint.theme.font_size * paint.theme.line_height) * 0.5)
                .max(0.0),
    ];
    paint.output.push(item(
        paint.clip,
        paint.z.saturating_add(1),
        styled_text_primitive_for_entity(
            paint.world,
            paint.entity,
            paint.clip,
            TextPlacement { origin, text },
            color,
            paint.theme,
            false,
        ),
    ));
}

pub(super) fn paint_indicators(paint: &mut PaintEntityContext<'_>) -> bool {
    if let Some(tag) = paint.world.get::<Tag>(paint.entity).cloned() {
        let tone = tag
            .color
            .unwrap_or_else(|| tone_color(tag.tone, paint.theme));
        let color = if paint.enabled {
            tone
        } else {
            paint.theme.disabled
        };
        let radius = paint.theme.corner_radius.min(paint.rect.height * 0.5);
        let surface = match tag.appearance {
            TagAppearance::Filled => paint.theme.surface.mix(color, 0.22),
            TagAppearance::Outline => paint.theme.border.mix(color, 0.75),
        };
        let rect = ClipRect::from(paint.rect);
        let base = paint.theme.surface;
        let blend = gradient_blend(paint.theme);
        let mut gradient_text = None;
        if tag.appearance == TagAppearance::Outline {
            paint.output.push(item(
                paint.clip,
                paint.z,
                Primitive::RoundedRect {
                    rect,
                    radius,
                    color: surface,
                },
            ));
            let inset = 1.0;
            let inner = ClipRect {
                x: paint.rect.x + inset,
                y: paint.rect.y + inset,
                width: (paint.rect.width - inset * 2.0).max(0.0),
                height: (paint.rect.height - inset * 2.0).max(0.0),
            };
            if paint.enabled
                && let Some(gradient) = &tag.fill_gradient
            {
                gradient_text = paint_gradient_fill(
                    paint,
                    gradient,
                    inner,
                    (radius - inset).max(0.0),
                    base,
                    blend,
                    paint.z.saturating_add(1),
                );
            }
            if gradient_text.is_none() {
                paint.output.push(item(
                    paint.clip,
                    paint.z.saturating_add(1),
                    Primitive::RoundedRect {
                        rect: inner,
                        radius: (radius - inset).max(0.0),
                        color: base,
                    },
                ));
            }
        } else {
            if paint.enabled
                && let Some(gradient) = &tag.fill_gradient
            {
                gradient_text =
                    paint_gradient_fill(paint, gradient, rect, radius, base, blend, paint.z);
            }
            if gradient_text.is_none() {
                paint.output.push(item(
                    paint.clip,
                    paint.z,
                    Primitive::RoundedRect {
                        rect,
                        radius,
                        color: surface,
                    },
                ));
            }
        }
        let text_color = gradient_text.unwrap_or(color);
        centered_text(paint, tag.text, text_color);
        return true;
    }
    if let Some(badge) = paint.world.get::<Badge>(paint.entity).cloned() {
        if matches!(badge.content, BadgeContent::Count(0)) {
            return true;
        }
        let color = if paint.enabled {
            badge
                .color
                .unwrap_or_else(|| tone_color(badge.tone, paint.theme))
        } else {
            paint.theme.disabled
        };
        let rect = ClipRect::from(paint.rect);
        let radius = paint.rect.height * 0.5;
        let base = paint.theme.surface;
        let z = paint.z;
        let gradient_text = if paint.enabled {
            badge.fill_gradient.as_ref().and_then(|gradient| {
                paint_gradient_fill(paint, gradient, rect, radius, base, 1.0, z)
            })
        } else {
            None
        };
        if gradient_text.is_none() {
            paint.output.push(item(
                paint.clip,
                paint.z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(paint.rect),
                    radius: paint.rect.height * 0.5,
                    color,
                },
            ));
        }
        if !matches!(badge.content, BadgeContent::Dot) {
            centered_text(
                paint,
                badge.label(),
                gradient_text.unwrap_or_else(|| readable_badge_text(color)),
            );
        }
        return true;
    }
    if let Some(hint) = paint.world.get::<KeyboardHint>(paint.entity).cloned() {
        let rect = ClipRect::from(paint.rect);
        let radius = paint.theme.corner_radius.min(paint.rect.height * 0.25);
        let base = paint.theme.surface;
        let blend = gradient_blend(paint.theme);
        let z = paint.z;
        let gradient_text = if paint.enabled {
            hint.fill_gradient.as_ref().and_then(|gradient| {
                paint_gradient_fill(paint, gradient, rect, radius, base, blend, z)
            })
        } else {
            None
        };
        if gradient_text.is_none() {
            paint.output.push(item(
                paint.clip,
                paint.z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(paint.rect),
                    radius: paint.theme.corner_radius.min(paint.rect.height * 0.25),
                    color: paint.theme.surface.mix(paint.theme.border, 0.45),
                },
            ));
        }
        centered_text(
            paint,
            hint.display(),
            if paint.enabled {
                gradient_text.unwrap_or(paint.theme.text_muted)
            } else {
                paint.theme.disabled
            },
        );
        return true;
    }
    false
}
