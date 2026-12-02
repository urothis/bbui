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
        paint.output.push(item(
            paint.clip,
            paint.z,
            Primitive::RoundedRect {
                rect: ClipRect::from(paint.rect),
                radius,
                color: surface,
            },
        ));
        if tag.appearance == TagAppearance::Outline {
            let inset = 1.0;
            paint.output.push(item(
                paint.clip,
                paint.z.saturating_add(1),
                Primitive::RoundedRect {
                    rect: ClipRect {
                        x: paint.rect.x + inset,
                        y: paint.rect.y + inset,
                        width: (paint.rect.width - inset * 2.0).max(0.0),
                        height: (paint.rect.height - inset * 2.0).max(0.0),
                    },
                    radius: (radius - inset).max(0.0),
                    color: paint.theme.surface,
                },
            ));
        }
        centered_text(paint, tag.text, color);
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
        paint.output.push(item(
            paint.clip,
            paint.z,
            Primitive::RoundedRect {
                rect: ClipRect::from(paint.rect),
                radius: paint.rect.height * 0.5,
                color,
            },
        ));
        if !matches!(badge.content, BadgeContent::Dot) {
            centered_text(paint, badge.label(), readable_badge_text(color));
        }
        return true;
    }
    if let Some(hint) = paint.world.get::<KeyboardHint>(paint.entity).cloned() {
        paint.output.push(item(
            paint.clip,
            paint.z,
            Primitive::RoundedRect {
                rect: ClipRect::from(paint.rect),
                radius: paint.theme.corner_radius.min(paint.rect.height * 0.25),
                color: paint.theme.surface.mix(paint.theme.border, 0.45),
            },
        ));
        centered_text(
            paint,
            hint.display(),
            if paint.enabled {
                paint.theme.text_muted
            } else {
                paint.theme.disabled
            },
        );
        return true;
    }
    false
}
