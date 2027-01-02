use super::*;
use bevy_text::{FontSource, FontWeight};

fn slider_value_text_font(
    world: &World,
    entity: Entity,
    face: Option<&UiFontFace>,
    theme: &Theme,
) -> Option<TextFont> {
    let face = face?;
    let size = world
        .get::<UiComputedStyle>(entity)
        .and_then(|style| style.scalar(UiStyleProperty::FontSize))
        .unwrap_or(theme.font_size);
    let mut font = world
        .get::<UiTextLayout>(entity)
        .and_then(|layout| layout.font.clone())
        .unwrap_or_else(|| ui_default_text_font(size));
    font.font = FontSource::list([
        FontSource::Family(face.family.clone().into()),
        FontSource::Family(bbui_text::UI_DEFAULT_FONT_FAMILY.into()),
        FontSource::Family(bbui_text::UI_SYMBOL_FONT_FAMILY.into()),
    ]);
    font.weight = FontWeight(face.weight);
    Some(font)
}

pub(in crate::actions) fn slider_value_text_width(
    world: &mut World,
    entity: Entity,
    slider: &Slider,
    text: &str,
    theme: &Theme,
) -> f32 {
    let Some(font) = slider_value_text_font(world, entity, slider.value_face.as_ref(), theme)
    else {
        return measured_text_width(world, entity, text, theme);
    };
    let size = world
        .get::<UiComputedStyle>(entity)
        .and_then(|style| style.scalar(UiStyleProperty::FontSize))
        .unwrap_or(theme.font_size);
    measured_text_width_with_font(
        world,
        Some(entity),
        text,
        &font,
        LetterSpacing::default(),
        size,
    )
}

pub(in crate::actions) fn range_value_text_width(
    world: &mut World,
    entity: Entity,
    range: &RangeSlider,
    text: &str,
    theme: &Theme,
) -> f32 {
    let Some(font) = slider_value_text_font(world, entity, range.value_face.as_ref(), theme) else {
        return measured_text_width(world, entity, text, theme);
    };
    let size = world
        .get::<UiComputedStyle>(entity)
        .and_then(|style| style.scalar(UiStyleProperty::FontSize))
        .unwrap_or(theme.font_size);
    measured_text_width_with_font(
        world,
        Some(entity),
        text,
        &font,
        LetterSpacing::default(),
        size,
    )
}

#[derive(Clone, Copy)]
struct SourceSliderGeometry {
    clip: ClipRect,
    z: i32,
    enabled: bool,
    fui: bool,
    left: f32,
    right: f32,
    center_y: f32,
}

impl SourceSliderGeometry {
    fn paint_track(
        self,
        output: &mut Vec<DrawItem>,
        theme: &Theme,
        fill_left: f32,
        fill_right: f32,
    ) {
        let Self {
            clip,
            z,
            enabled,
            fui,
            left,
            right,
            center_y,
        } = self;
        let track_height = if fui { 1.0 } else { 5.0 };
        let track = ClipRect {
            x: left,
            y: center_y - track_height * 0.5,
            width: (right - left).max(0.0),
            height: track_height,
        };
        output.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: track,
                radius: 0.0,
                color: if enabled {
                    theme.border.with_alpha(if fui { 0.45 } else { 0.35 })
                } else {
                    theme.disabled_border
                },
            },
        ));
        if fill_right > fill_left {
            output.push(item(
                clip,
                z.saturating_add(1),
                Primitive::RoundedRect {
                    rect: ClipRect {
                        x: fill_left,
                        y: center_y - if fui { 1.5 } else { 2.5 },
                        width: fill_right - fill_left,
                        height: if fui { 3.0 } else { 5.0 },
                    },
                    radius: 0.0,
                    color: if enabled {
                        theme.accent
                    } else {
                        theme.disabled
                    },
                },
            ));
        }
    }

    fn paint_thumb(self, output: &mut Vec<DrawItem>, theme: &Theme, x: f32, focused: bool) {
        let Self {
            clip,
            z,
            enabled,
            fui,
            center_y,
            ..
        } = self;
        let width = if fui { 6.0 } else { 11.0 };
        let thumb = ClipRect {
            x: x - width * 0.5,
            y: center_y - 9.0,
            width,
            height: 18.0,
        };
        let halo = ClipRect {
            x: thumb.x - 2.0,
            y: thumb.y - 2.0,
            width: thumb.width + 4.0,
            height: thumb.height + 4.0,
        };
        if focused && enabled {
            output.push(item(
                clip,
                z.saturating_add(2),
                Primitive::RoundedRect {
                    rect: halo,
                    radius: 0.0,
                    color: theme.focus,
                },
            ));
        }
        output.push(item(
            clip,
            z.saturating_add(3),
            Primitive::RoundedRect {
                rect: if fui { halo } else { thumb },
                radius: 0.0,
                color: if fui { theme.background } else { theme.accent },
            },
        ));
        output.push(item(
            clip,
            z.saturating_add(4),
            Primitive::RoundedRect {
                rect: if fui {
                    thumb
                } else {
                    ClipRect {
                        x: thumb.x + 2.0,
                        y: thumb.y + 2.0,
                        width: (thumb.width - 4.0).max(0.0),
                        height: (thumb.height - 4.0).max(0.0),
                    }
                },
                radius: 0.0,
                color: if fui { theme.accent } else { theme.text },
            },
        ));
    }
}

pub(in crate::actions) struct SliderPaint<'a> {
    pub(in crate::actions) world: &'a World,
    pub(in crate::actions) entity: Entity,
    pub(in crate::actions) slider: &'a Slider,
    pub(in crate::actions) label: &'a str,
    pub(in crate::actions) rect: Rect,
    pub(in crate::actions) clip: ClipRect,
    pub(in crate::actions) z: i32,
    pub(in crate::actions) enabled: bool,
    pub(in crate::actions) focused: bool,
    pub(in crate::actions) dragging: bool,
    pub(in crate::actions) filled: bool,
    pub(in crate::actions) source_fui: Option<bool>,
    pub(in crate::actions) value_width: Option<f32>,
    pub(in crate::actions) value_text: Option<&'a str>,
    pub(in crate::actions) theme: &'a Theme,
}

pub(in crate::actions) fn paint_slider(paint: SliderPaint<'_>, output: &mut Vec<DrawItem>) {
    let SliderPaint {
        world,
        entity,
        slider,
        label,
        rect,
        clip,
        z,
        enabled,
        focused,
        dragging,
        filled,
        source_fui,
        value_width,
        value_text,
        theme,
    } = paint;
    let position = world
        .get::<crate::sliders::ThumbPosition>(entity)
        .map_or_else(|| slider.normalized_value() as f32, |s| s.shown[0]);
    if let Some(thumb) = world.get::<crate::navigation::ScrollThumb>(entity) {
        let (left, right) = thumb.track(rect.x, rect.width);
        let width = (left - rect.x) * 2.;
        let x = rect.x + (right - left) * position;
        let track = ClipRect::from(rect);
        let radius = rect.height * 0.5;
        output.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: track,
                radius,
                color: theme.surface,
            },
        ));
        let color = if !enabled {
            theme.surface.mix(theme.text, 0.4)
        } else if focused || dragging {
            theme.text
        } else {
            theme.accent
        };
        output.push(item(
            clip,
            z.saturating_add(1),
            Primitive::RoundedRect {
                rect: ClipRect { x, width, ..track },
                radius,
                color,
            },
        ));
        return;
    }
    let paint_value = |origin, value, color| {
        let mut value_primitive = styled_text_primitive_for_entity(
            world,
            entity,
            clip,
            TextPlacement {
                origin,
                text: value,
            },
            color,
            theme,
            false,
        );
        if let Some(font) = slider_value_text_font(world, entity, slider.value_face.as_ref(), theme)
            && let Primitive::TextWrapped {
                style: Some(style), ..
            } = &mut value_primitive
        {
            style.font = Some(font);
            style.letter_spacing = LetterSpacing::default();
        }
        value_primitive
    };
    if let Some(fui) = source_fui {
        let layout = SliderTrackLayout::SourceScalar;
        let (left, right) = slider_track_x(rect, theme, layout);
        let compact = layout.compact(rect.width);
        let center_y = if compact {
            rect.y + rect.height - 10.0
        } else {
            rect.y + rect.height * 0.5
        };
        let text_y = if compact { rect.y } else { center_y - 6.0 };
        let handle_x = left + (right - left) * position;
        let geometry = SourceSliderGeometry {
            clip,
            z,
            enabled,
            fui,
            left,
            right,
            center_y,
        };
        geometry.paint_track(output, theme, left, handle_x);
        geometry.paint_thumb(output, theme, handle_x, false);
        let value = value_text.unwrap_or_default().to_owned();
        let value_width = value_width.unwrap_or(0.0);
        output.push(item(
            clip,
            z.saturating_add(2),
            styled_text_primitive_for_entity(
                world,
                entity,
                clip,
                TextPlacement {
                    origin: [rect.x, text_y],
                    text: label.to_owned(),
                },
                if enabled {
                    theme.accent
                } else {
                    theme.disabled
                },
                theme,
                false,
            ),
        ));
        let value_primitive = paint_value(
            [rect.x + rect.width - value_width, text_y],
            value,
            if enabled { theme.text } else { theme.disabled },
        );
        output.push(item(clip, z.saturating_add(2), value_primitive));
        return;
    }
    if filled {
        let track = ClipRect::from(rect);
        output.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: track,
                radius: 2.0,
                color: theme.surface.mix(theme.text, 0.12),
            },
        ));
        let fill_width = rect.width * position;
        if fill_width > 0.0 {
            output.push(item(
                clip,
                z.saturating_add(1),
                Primitive::RoundedRect {
                    rect: ClipRect {
                        width: fill_width,
                        ..track
                    },
                    radius: 2.0,
                    color: theme.accent,
                },
            ));
        }
        let value = value_text.unwrap_or_default().to_owned();
        let value_width = value_width.unwrap_or(0.0);
        let line_height = world
            .get::<UiTextLayout>(entity)
            .map_or(theme.font_size * theme.line_height, |layout| {
                text_line_height_pixels(layout, theme)
            });
        // Snap the inset, not the control position, so the baseline follows fractional scrolling.
        let value_text = paint_value(
            [
                rect.x + (rect.width - value_width).max(0.0) * 0.5,
                rect.y + ((rect.height - line_height) * 0.5).ceil(),
            ],
            value,
            theme.text,
        );
        output.push(item(clip, z.saturating_add(2), value_text));
        return;
    }
    let track_only = world
        .get::<UiRole>(entity)
        .is_some_and(|r| r.0 == "slider-track");
    let active = focused || dragging;
    let radius = theme.spacing.editor.handle_radius;
    let radius = if radius.is_finite() {
        radius.clamp(3.0, 9.0)
    } else {
        6.0
    };
    let (left, right) = slider_track_x(rect, theme, SliderTrackLayout::Native);
    let center_y = if track_only {
        rect.y + rect.height * 0.5
    } else {
        rect.y + rect.height - theme.spacing.control.padding_y.max(0.0) - radius
    };
    let handle_x = left + (right - left) * position;
    let track_height = theme.spacing.control.slider_track_height.max(2.0);
    let track_rect = ClipRect {
        x: left,
        y: center_y - track_height * 0.5,
        width: (right - left).max(0.0),
        height: track_height,
    };
    if !track_only {
        let background = if !enabled {
            theme.color(ThemeColorToken::ControlDisabledSurface)
        } else if active {
            theme.color(ThemeColorToken::EditorActiveFieldSurface)
        } else {
            theme.surface
        };
        output.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: ClipRect::from(rect),
                radius: theme.corner_radius,
                color: background,
            },
        ));
        let text = if label.is_empty() {
            slider.display()
        } else {
            format!("{label}: {}", slider.display())
        };
        output.push(item(
            clip,
            z.saturating_add(1),
            styled_text_primitive(
                clip,
                [
                    rect.x + theme.spacing.control.padding_x,
                    rect.y + theme.spacing.control.padding_y,
                ],
                text,
                if enabled {
                    theme.text
                } else {
                    theme.color(ThemeColorToken::ControlDisabledText)
                },
                theme,
                false,
            ),
        ));
    }
    // The focus color belongs to the thumb ring. Applying it to the
    // unfilled track makes a focused slider look like it is at maximum.
    let track_color = if enabled && (track_only || active && theme.border == theme.focus) {
        bbui_style::theme_override_for_entity(world, entity)
            .or_else(|| world.get_resource::<Theme>())
            .unwrap_or(theme)
            .border
    } else if enabled {
        theme.border
    } else {
        theme.color(ThemeColorToken::ControlDisabledMark)
    };
    output.push(item(
        clip,
        z.saturating_add(1),
        Primitive::RoundedRect {
            rect: track_rect,
            radius: track_height * 0.5,
            color: track_color,
        },
    ));
    let fill_width = (handle_x - left).max(0.0);
    if fill_width > 0.0 {
        output.push(item(
            clip,
            z.saturating_add(2),
            Primitive::RoundedRect {
                rect: ClipRect {
                    width: fill_width,
                    ..track_rect
                },
                radius: track_height * 0.5,
                color: if enabled {
                    theme.accent
                } else {
                    theme.color(ThemeColorToken::ControlDisabledMark)
                },
            },
        ));
    }
    if active && enabled {
        output.push(item(
            clip,
            z.saturating_add(3),
            Primitive::Ellipse {
                rect: ClipRect {
                    x: handle_x - radius - 2.0,
                    y: center_y - radius - 2.0,
                    width: (radius + 2.0) * 2.0,
                    height: (radius + 2.0) * 2.0,
                },
                color: theme.focus,
            },
        ));
    }
    output.push(item(
        clip,
        z.saturating_add(4),
        Primitive::Ellipse {
            rect: ClipRect {
                x: handle_x - radius,
                y: center_y - radius,
                width: radius * 2.0,
                height: radius * 2.0,
            },
            color: if track_only && enabled {
                theme.text
            } else if enabled {
                theme.accent
            } else {
                theme.color(ThemeColorToken::ControlDisabledMark)
            },
        },
    ));
}

pub(in crate::actions) struct RangeSliderPaint<'a> {
    pub world: &'a World,
    pub entity: Entity,
    pub range: &'a RangeSlider,
    pub value: &'a str,
    pub value_width: f32,
    pub rect: Rect,
    pub clip: ClipRect,
    pub z: i32,
    pub enabled: bool,
    pub focused: bool,
    pub theme: &'a Theme,
}

pub(in crate::actions) fn paint_range_slider(
    paint: RangeSliderPaint<'_>,
    output: &mut Vec<DrawItem>,
) {
    let RangeSliderPaint {
        world,
        entity,
        range,
        value,
        value_width,
        rect,
        clip,
        z,
        enabled,
        focused,
        theme,
    } = paint;
    let enabled = enabled && range.enabled;
    let layout = SliderTrackLayout::SourceRange;
    let (left, right) = slider_track_x(rect, theme, layout);
    let compact = layout.compact(rect.width);
    let center_y = if compact {
        rect.y + rect.height - 10.0
    } else {
        rect.y + rect.height * 0.5
    };
    let text_y = if compact { rect.y } else { center_y - 6.0 };
    let [low, high] = world
        .get::<crate::sliders::ThumbPosition>(entity)
        .map_or_else(|| range.normalized_values().map(|v| v as f32), |s| s.shown);
    let low_x = left + (right - left) * low;
    let high_x = left + (right - left) * high;
    let source_fui = world
        .get::<ControlFrameTreatment>(entity)
        .is_some_and(|treatment| *treatment == ControlFrameTreatment::Underlined);
    let geometry = SourceSliderGeometry {
        clip,
        z,
        enabled,
        fui: source_fui,
        left,
        right,
        center_y,
    };
    geometry.paint_track(output, theme, low_x, high_x);
    let label = if range.label.is_empty() {
        "RANGE"
    } else {
        range.label.as_str()
    };
    output.push(item(
        clip,
        z.saturating_add(2),
        styled_text_primitive_for_entity(
            world,
            entity,
            clip,
            TextPlacement {
                origin: [rect.x, text_y],
                text: label.to_owned(),
            },
            if enabled {
                theme.accent
            } else {
                theme.disabled
            },
            theme,
            false,
        ),
    ));
    let mut value_primitive = styled_text_primitive_for_entity(
        world,
        entity,
        clip,
        TextPlacement {
            origin: [rect.x + rect.width - value_width, text_y],
            text: value.to_owned(),
        },
        if enabled { theme.text } else { theme.disabled },
        theme,
        false,
    );
    if let Some(font) = slider_value_text_font(world, entity, range.value_face.as_ref(), theme)
        && let Primitive::TextWrapped {
            style: Some(style), ..
        } = &mut value_primitive
    {
        style.font = Some(font);
        style.letter_spacing = LetterSpacing::default();
    }
    output.push(item(clip, z.saturating_add(2), value_primitive));
    for (thumb, x) in [(RangeThumb::Lower, low_x), (RangeThumb::Upper, high_x)] {
        geometry.paint_thumb(output, theme, x, focused && range.active_thumb == thumb);
    }
}
