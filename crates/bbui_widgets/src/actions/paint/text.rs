use super::*;

pub(in crate::actions) fn styled_text_primitive(
    clip: ClipRect,
    origin: [f32; 2],
    text: String,
    color: Rgba,
    theme: &Theme,
    wrap: bool,
) -> Primitive {
    Primitive::TextWrapped {
        origin,
        text,
        color,
        max_width: (clip.width - (origin[0] - clip.x)).max(1.0),
        wrap,
        style: Some(TextRenderStyle {
            font: Some(ui_default_text_font(theme.font_size)),
            line_height: Some(LineHeight::RelativeToFont(theme.line_height)),
            letter_spacing: bevy_text::LetterSpacing::default(),
            justify: bevy_text::Justify::default(),
            line_break: if wrap {
                LineBreak::WordBoundary
            } else {
                LineBreak::NoWrap
            },
            effect: None,
            horizontal_scale: 1.0,
            transform: None,
        }),
    }
}

pub(in crate::actions) struct TextPlacement {
    pub(in crate::actions) origin: [f32; 2],
    pub(in crate::actions) text: String,
}

pub(in crate::actions) fn styled_text_primitive_for_entity(
    world: &World,
    entity: Entity,
    clip: ClipRect,
    placement: TextPlacement,
    color: Rgba,
    theme: &Theme,
    wrap: bool,
) -> Primitive {
    let mut primitive =
        styled_text_primitive(clip, placement.origin, placement.text, color, theme, wrap);
    if let Primitive::TextWrapped {
        style: Some(style), ..
    } = &mut primitive
    {
        let computed = world.get::<UiComputedStyle>(entity);
        let text_layout = world.get::<UiTextLayout>(entity);
        let font_size = computed
            .and_then(|style| style.scalar(UiStyleProperty::FontSize))
            .unwrap_or(theme.font_size);
        let font = text_layout
            .and_then(|layout| layout.font.clone())
            .unwrap_or_else(|| ui_default_text_font(font_size));
        style.font = Some(resolve_text_font(world, entity, font));
        style.line_height = text_layout
            .and_then(|layout| layout.line_height)
            .or_else(|| {
                computed
                    .and_then(|style| style.scalar(UiStyleProperty::LineHeight))
                    .map(LineHeight::RelativeToFont)
            })
            .or(Some(LineHeight::RelativeToFont(theme.line_height)));
        if let Some(layout) = text_layout {
            style.letter_spacing = layout.letter_spacing;
            style.horizontal_scale = layout.horizontal_scale;
            style.justify = layout.justify;
            style.line_break = layout
                .line_break
                .unwrap_or(if layout.multiline && layout.wrap {
                    LineBreak::WordBoundary
                } else {
                    LineBreak::NoWrap
                });
        }
    }
    primitive
}

pub(in crate::actions) fn measured_text_width(
    world: &mut World,
    entity: Entity,
    text: &str,
    theme: &Theme,
) -> f32 {
    let font_size = world
        .get::<UiComputedStyle>(entity)
        .and_then(|style| style.scalar(UiStyleProperty::FontSize))
        .unwrap_or(theme.font_size);
    let font = resolve_text_font(world, entity, ui_default_text_font(font_size));
    let letter_spacing = world
        .get::<UiTextLayout>(entity)
        .map(|layout| layout.letter_spacing)
        .unwrap_or_default();
    measured_text_width_with_font(world, Some(entity), text, &font, letter_spacing, font_size)
}

pub(in crate::actions) fn measured_text_width_with_font(
    world: &mut World,
    entity: Option<Entity>,
    text: &str,
    font: &TextFont,
    letter_spacing: LetterSpacing,
    font_size: f32,
) -> f32 {
    let signature = format!(
        "{font:?};size={:08x};spacing={letter_spacing:?};{text}",
        font_size.to_bits()
    );
    if let Some((cached_signature, width)) = entity.and_then(|entity| {
        world
            .get_resource::<WidgetPaintCache>()?
            .text_measurements
            .get(&entity)
    }) && *cached_signature == signature
    {
        return *width;
    }
    if let Some(width) = world
        .get_resource::<WidgetPaintCache>()
        .and_then(|cache| cache.shared_text_measurements.get(&signature))
        .copied()
    {
        if let Some(mut cache) = world.get_resource_mut::<WidgetPaintCache>()
            && let Some(entity) = entity
        {
            cache.text_measurements.insert(entity, (signature, width));
        }
        return width;
    }
    let available = world.contains_resource::<TextPipeline>()
        && world.contains_resource::<Assets<Font>>()
        && world.contains_resource::<FontCx>()
        && world.contains_resource::<LayoutCx>();
    let width = if available {
        world.resource_scope(|world, mut pipeline: Mut<TextPipeline>| {
            world.resource_scope(|world, fonts: Mut<Assets<Font>>| {
                world.resource_scope(|world, mut font_cx: Mut<FontCx>| {
                    world.resource_scope(|_, mut layout_cx: Mut<LayoutCx>| {
                        TextLayout::shape_with_bevy_config(
                            text,
                            f32::INFINITY,
                            BevyTextLayoutConfig {
                                letter_spacing,
                                ..BevyTextLayoutConfig::default_for(font)
                            },
                            &mut pipeline,
                            &fonts,
                            &mut font_cx,
                            &mut layout_cx,
                        )
                        .ok()
                        .map(|layout| layout.bounds().width.max(0.0))
                    })
                })
            })
        })
    } else {
        None
    }
    .unwrap_or_else(|| {
        let count = text.chars().count();
        let tracking = match letter_spacing {
            LetterSpacing::Px(px) => px,
            LetterSpacing::Rem(rem) => rem * bevy_text::RemSize::default().0,
        };
        (count as f32 * font_size * 0.55 + count.saturating_sub(1) as f32 * tracking).max(0.0)
    });
    if let Some(mut cache) = world.get_resource_mut::<WidgetPaintCache>() {
        const MAX_SHARED_TEXT_MEASUREMENTS: usize = 512;
        if cache.shared_text_measurement_order.len() >= MAX_SHARED_TEXT_MEASUREMENTS
            && let Some(oldest) = cache.shared_text_measurement_order.pop_front()
        {
            cache.shared_text_measurements.remove(&oldest);
        }
        cache
            .shared_text_measurements
            .insert(signature.clone(), width);
        cache
            .shared_text_measurement_order
            .push_back(signature.clone());
        if let Some(entity) = entity {
            cache.text_measurements.insert(entity, (signature, width));
        }
    }
    width
}

pub(in crate::actions) fn fit_text_to_width(
    world: &mut World,
    entity: Entity,
    text: &str,
    theme: &Theme,
    available: f32,
) -> String {
    if measured_text_width(world, entity, text, theme) <= available {
        return text.to_owned();
    }
    if measured_text_width(world, entity, "…", theme) > available {
        return String::new();
    }
    let boundaries: Vec<_> = text
        .char_indices()
        .map(|(index, _)| index)
        .chain(std::iter::once(text.len()))
        .collect();
    let mut low = 0;
    let mut high = boundaries.len() - 1;
    while low < high {
        let mid = (low + high).div_ceil(2);
        if measured_text_width(
            world,
            entity,
            &format!("{}…", &text[..boundaries[mid]]),
            theme,
        ) <= available
        {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    format!("{}…", &text[..boundaries[low]])
}

pub(in crate::actions) fn is_visible(world: &World, entity: Entity) -> bool {
    let mut current = Some(entity);
    let mut remaining_entities = world.entities().len();
    while let Some(at) = current {
        if remaining_entities == 0 || world.get::<bbui_core::UiNode>(at).is_none() {
            return false;
        }
        remaining_entities -= 1;
        if world.get::<UiVisible>(at).is_some_and(|visible| !visible.0) {
            return false;
        }
        current = world.get::<UiParent>(at).map(|parent| parent.0);
    }
    true
}
