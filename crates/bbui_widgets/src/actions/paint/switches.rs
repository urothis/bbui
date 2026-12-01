use super::*;

pub(super) struct SwitchPaintEffects<'a> {
    pub visuals: &'a SwitchVisuals,
    pub track: ClipRect,
    pub thumb: ClipRect,
    pub track_radius: f32,
    pub thumb_radius: f32,
    pub progress: f32,
    pub opacity: f32,
    pub parent_clip: Option<Rect>,
    pub z: i32,
    pub theme: &'a Theme,
}

pub(super) fn switch_gradient_fill(
    effects: &SwitchPaintEffects<'_>,
    gradient: &crate::SwitchGradient,
    off: Rgba,
    on: Rgba,
    rect: ClipRect,
    radius: f32,
) -> Option<Primitive> {
    let colors = gradient.resolve(
        effects.theme,
        effects.progress,
        effects.opacity,
        Some(off),
        Some(on),
    )?;
    Some(Primitive::RoundedLinearGradient {
        rect,
        radius,
        stops: super::progress::palette_stops(&colors, 0.0, 1.0, effects.visuals.gradient_phase),
    })
}

pub(super) fn paint_switch_glow(effects: &SwitchPaintEffects<'_>, output: &mut Vec<DrawItem>) {
    let Some(glow) = effects.visuals.track_glow.as_ref() else {
        return;
    };
    let glow = if let Some(gradient) = &glow.gradient {
        let Some(colors) =
            gradient.resolve(effects.theme, effects.progress, effects.opacity, None, None)
        else {
            return;
        };
        crate::UiEdgeGlow::gradient(colors, glow.blur, glow.spread)
            .with_strength(glow.strength)
            .with_phase(effects.visuals.gradient_phase)
    } else {
        let Some(color) = glow
            .colors
            .resolve(effects.theme, effects.progress, effects.opacity)
        else {
            return;
        };
        crate::UiEdgeGlow::solid(color, glow.blur, glow.spread).with_strength(glow.strength)
    };
    push_effect_glow(
        output,
        effects.parent_clip.map(ClipRect::from),
        effects.z.saturating_sub(1),
        effects.track,
        effects.track_radius,
        &glow,
        effects.theme,
    );
}

pub(super) fn paint_switch_outlines(effects: &SwitchPaintEffects<'_>, output: &mut Vec<DrawItem>) {
    for (outline, rect, radius, z) in [
        (
            effects.visuals.track_outline.as_ref(),
            effects.track,
            effects.track_radius,
            effects.z.saturating_add(1),
        ),
        (
            effects.visuals.thumb_outline.as_ref(),
            effects.thumb,
            effects.thumb_radius,
            effects.z.saturating_add(3),
        ),
    ] {
        let Some(outline) = outline else {
            continue;
        };
        let border = if let Some(gradient) = &outline.gradient {
            let Some(colors) =
                gradient.resolve(effects.theme, effects.progress, effects.opacity, None, None)
            else {
                continue;
            };
            crate::UiBorderEffect::gradient(colors, outline.width, radius)
                .with_phase(effects.visuals.gradient_phase)
        } else {
            let Some(color) =
                outline
                    .colors
                    .resolve(effects.theme, effects.progress, effects.opacity)
            else {
                continue;
            };
            crate::UiBorderEffect::solid(color, outline.width, radius)
        };
        let spread = outline.width.max(0.0) + 1.0;
        let clip = effects.parent_clip.map(ClipRect::from).unwrap_or(ClipRect {
            x: rect.x - spread,
            y: rect.y - spread,
            width: rect.width + spread * 2.0,
            height: rect.height + spread * 2.0,
        });
        push_effect_border(output, clip, z, rect, &border, effects.theme);
    }
}
