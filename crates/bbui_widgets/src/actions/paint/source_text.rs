use super::*;
use bbui_text::UI_SYMBOL_FONT_FAMILY;
use bevy_text::FontSource;

pub(super) struct SourceText<'a> {
    pub text: &'a str,
    pub origin: [f32; 2],
    pub width: f32,
    pub size: f32,
    pub color: Rgba,
    pub face: &'a UiFontFace,
    pub centered: bool,
    pub scale_x: f32,
    pub spacing: f32,
    pub outline: f32,
    pub wrap: bool,
}

/// Shape only on a dirty paint, then reuse the shared width cache for centering.
pub(super) fn paint_source_text(
    world: &mut World,
    clip: ClipRect,
    z: i32,
    text: SourceText<'_>,
    theme: &Theme,
    output: &mut Vec<DrawItem>,
) {
    let font = TextFont {
        font: FontSource::list([
            FontSource::Family(text.face.family.clone().into()),
            FontSource::Family(UI_SYMBOL_FONT_FAMILY.into()),
        ]),
        weight: bevy_text::FontWeight(text.face.weight),
        ..TextFont::from_font_size(text.size)
    };
    let letter_spacing = LetterSpacing::Px(text.spacing);
    let mut origin = text.origin;
    let measured = (!text.wrap).then(|| {
        measured_text_width_with_font(world, None, text.text, &font, letter_spacing, text.size)
    });
    let scale_x = measured.map_or(text.scale_x, |width| {
        if width > text.width && text.width > 0.0 {
            text.scale_x.min(text.width / width)
        } else {
            text.scale_x
        }
    });
    if text.centered {
        origin[0] += ((text.width - measured.unwrap_or_default() * scale_x) * 0.5).max(0.0);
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
        style.horizontal_scale = scale_x;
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
