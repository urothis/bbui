use super::*;

pub(super) fn paint_text_controls(paint: &mut PaintEntityContext<'_>) -> bool {
    let world = &mut *paint.world;
    let entity = paint.entity;
    let layout = paint.layout;
    let rect = paint.rect;
    let clip = paint.clip;
    let z = paint.z;
    let theme = paint.theme;
    let base_theme = paint.base_theme;
    let enabled = paint.enabled;
    let camera_items = &mut *paint.output;

    if let Some(label) = world.get::<Label>(entity)
        && (world.get::<ListModel<String>>(entity).is_some()
            || world.get::<TreeModel<String>>(entity).is_some()
            || world.get::<PreviewGrid>(entity).is_some())
    {
        let count = world
            .get::<ListModel<String>>(entity)
            .map(|model| model.items.len())
            .or_else(|| {
                world
                    .get::<TreeModel<String>>(entity)
                    .map(|model| model.nodes.len())
            })
            .or_else(|| {
                world
                    .get::<PreviewGrid>(entity)
                    .map(|model| model.items.len())
            })
            .unwrap_or(0);
        camera_items.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: ClipRect::from(rect),
                radius: theme.corner_radius,
                color: theme.background,
            },
        ));
        camera_items.push(item(
            clip,
            z.saturating_add(1),
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: theme.spacing.collection.header_height.min(rect.height),
                },
                radius: theme.corner_radius,
                color: theme.surface,
            },
        ));
        camera_items.push(item(
            clip,
            z.saturating_add(2),
            styled_text_primitive_for_entity(
                world,
                entity,
                clip,
                TextPlacement {
                    origin: [
                        rect.x + theme.spacing.collection.padding,
                        rect.y + theme.spacing.editor.padding_y,
                    ],
                    text: format!("{}  ·  {count}", label.text),
                },
                theme.text,
                theme,
                false,
            ),
        ));
        camera_items.push(item(
            clip,
            z.saturating_add(2),
            Primitive::Line {
                from: [rect.x, rect.y + theme.spacing.collection.header_height],
                to: [
                    rect.x + rect.width,
                    rect.y + theme.spacing.collection.header_height,
                ],
                width: 1.0,
                color: theme.border,
            },
        ));
        return true;
    }
    if let Some(label) = world.get::<Label>(entity) {
        let composite = world.get::<NumericField>(entity).is_some()
            || world.get::<Slider>(entity).is_some()
            || world.get::<RangeSlider>(entity).is_some()
            || world.get::<TextField>(entity).is_some()
            || world.get::<TextArea>(entity).is_some()
            || world.get::<Dropdown>(entity).is_some();
        if !composite {
            let full_text = label.text.clone();
            let ellipsis = world.get::<UiRole>(entity).is_some_and(|role| {
                matches!(
                    role.0.as_str(),
                    "ellipsis-label" | "centered-ellipsis-label"
                )
            });
            let label_text = if ellipsis {
                fit_text_to_width(world, entity, &full_text, theme, rect.width.max(0.0))
            } else {
                full_text
            };
            let centered_fit = world.get::<CenteredTextFit>(entity).copied();
            let natural_fit_width =
                centered_fit.map(|_| measured_text_width(world, entity, &label_text, theme));
            let property_label = world
                .get::<UiRole>(entity)
                .is_some_and(|role| role.0 == "property-label");
            let centered_label = world.get::<UiRole>(entity).is_some_and(|role| {
                matches!(
                    role.0.as_str(),
                    "centered-label" | "centered-ellipsis-label"
                )
            });
            let label_horizontal_scale = world
                .get::<UiTextLayout>(entity)
                .map_or(1.0, |layout| layout.horizontal_scale);
            let wrapped_label = world
                .get::<UiTextLayout>(entity)
                .is_some_and(|layout| layout.multiline && layout.wrap);
            let sidebar_role = world.get::<UiRole>(entity).map(|role| role.0.as_str());
            let sidebar_selected = sidebar_role == Some("sidebar-selected");
            let sidebar_label = matches!(
                sidebar_role,
                Some("sidebar-selected" | "sidebar-item" | "sidebar-heading")
            );
            if sidebar_selected {
                camera_items.push(item(
                    clip,
                    z,
                    Primitive::RoundedRect {
                        rect: ClipRect::from(rect),
                        radius: theme.corner_radius,
                        color: base_theme.surface_hover,
                    },
                ));
            }
            let label_x = if wrapped_label {
                rect.x
            } else if property_label {
                rect.x + rect.width - measured_text_width(world, entity, &label_text, theme) - 2.0
            } else if centered_label {
                rect.x
                    + (rect.width
                        - measured_text_width(world, entity, &label_text, theme)
                            * label_horizontal_scale)
                        * 0.5
            } else if sidebar_label {
                rect.x + 8.0
            } else {
                rect.x
            };
            let mut primitive = styled_text_primitive_for_entity(
                world,
                entity,
                clip,
                TextPlacement {
                    origin: [
                        label_x,
                        rect.y
                            + if sidebar_label || property_label || centered_label {
                                ((rect.height - theme.font_size * theme.line_height) * 0.5).max(0.0)
                            } else {
                                0.0
                            },
                    ],
                    text: label_text,
                },
                if world.get::<UiRole>(entity).is_some_and(|role| {
                    matches!(
                        role.0.as_str(),
                        "settings-description" | "settings-section-title"
                    )
                }) {
                    theme.text_muted
                } else if enabled {
                    world
                        .get::<LabelPaintColor>(entity)
                        .map_or(theme.text, |color| color.0)
                } else {
                    theme.text
                },
                theme,
                wrapped_label,
            );
            if let Primitive::TextWrapped {
                origin,
                max_width,
                style: Some(style),
                ..
            } = &mut primitive
            {
                if let (Some(natural_width), Some(fit)) = (natural_fit_width, centered_fit) {
                    let source_width = (natural_width + 2.0).max(1.0);
                    *max_width = source_width;
                    style.horizontal_scale = (rect.width * fit.width_fraction.clamp(0.0, 1.0)
                        / source_width)
                        .clamp(0.1, 1.0);
                    origin[0] = rect.x + (rect.width - source_width * style.horizontal_scale) * 0.5;
                }
                if wrapped_label {
                    // Rounding an intrinsic inline run down to a device pixel can
                    // otherwise split its final glyph onto a second line.
                    *max_width = if world
                        .get::<bbui_layout::UiLayoutNode>(entity)
                        .is_some_and(|n| n.size.width == bbui_layout::UiLength::Auto)
                    {
                        rect.width.ceil().max(1.)
                    } else {
                        rect.width.max(1.)
                    };
                    if centered_label {
                        style.justify = bevy_text::Justify::Center;
                    }
                }
                if let Some(effect) = world
                    .get::<UiVisualEffects>(entity)
                    .and_then(|effects| effects.text.as_ref())
                {
                    style.effect = Some(TextEffectRender {
                        colors: effect.colors.map(|color| color.resolve(theme)),
                        fill: effect.fill,
                        outline_width: effect.outline_width,
                        glow_radius: effect.glow_radius,
                        glow_strength: effect.glow_strength,
                        cycle_seconds: effect.cycle_seconds,
                    });
                }
            }
            if world.get::<UiReadOnly>(entity).is_some()
                && let Some(layout) = world.get::<UiTextLayout>(entity)
                && let Some(buffer) = world.get::<TextBuffer>(entity)
                && (world
                    .get::<crate::document::SelectableText>(entity)
                    .is_some()
                    || world
                        .resource::<UiFocus>()
                        .state(paint.layout.window)
                        .is_some_and(|state| state.focused == Some(entity)))
            {
                for selection in layout.selection_rects(buffer.selection()) {
                    if let Some(bounds) =
                        Rect::new(selection.x, selection.y, selection.width, selection.height)
                            .intersection(rect)
                    {
                        camera_items.push(item(
                            clip,
                            z,
                            Primitive::RoundedRect {
                                rect: bounds.into(),
                                radius: 1.,
                                color: theme.color(ThemeColorToken::TextSelectionOverlay),
                            },
                        ));
                    }
                }
            }
            let primitive = apply_runs(world, entity, base_theme, primitive);
            camera_items.push(item(clip, z, primitive));
            return true;
        }
    }
    if let Some(range) = world.get::<RangeSlider>(entity).cloned() {
        let [low, high] = range.values();
        let value = format!("{low} – {high}");
        let value_width = range_value_text_width(world, entity, &range, &value, theme);
        let focused = world
            .get_resource::<UiFocus>()
            .and_then(|focus| focus.state(layout.window))
            .is_some_and(|state| state.focused == Some(entity));
        paint_range_slider(
            RangeSliderPaint {
                world,
                entity,
                range: &range,
                value: &value,
                value_width,
                rect,
                clip,
                z,
                enabled,
                focused,
                theme,
            },
            camera_items,
        );
        return true;
    }
    if let Some(slider) = world.get::<Slider>(entity).cloned() {
        let label = world
            .get::<Label>(entity)
            .map_or_else(String::new, |label| label.text.clone());
        let focused = world
            .get_resource::<UiFocus>()
            .and_then(|focus| focus.state(layout.window))
            .is_some_and(|state| state.focused == Some(entity));
        let dragging = world
            .get_resource::<WidgetInteractionState>()
            .and_then(|state| state.slider_drags.get(&layout.window))
            .is_some_and(|drag| drag.target == entity);
        let filled = world
            .get::<UiRole>(entity)
            .is_some_and(|role| role.0 == "filled-slider");
        let source_fui = world
            .get::<ControlFrameTreatment>(entity)
            .map(|treatment| *treatment == ControlFrameTreatment::Underlined);
        let value_text = (filled || source_fui.is_some()).then(|| {
            if slider.kind() == NumericFieldKind::Float && filled {
                format!("{:.3}", slider.value_projection())
            } else {
                slider.value_text()
            }
        });
        let value_width = value_text
            .as_ref()
            .map(|value| slider_value_text_width(world, entity, &slider, value, theme));
        paint_slider(
            SliderPaint {
                world,
                entity,
                slider: &slider,
                label: &label,
                rect,
                clip,
                z,
                enabled: enabled && slider.enabled,
                focused,
                dragging,
                filled,
                source_fui,
                value_width,
                value_text: value_text.as_deref(),
                theme,
            },
            camera_items,
        );
        return true;
    }
    if let Some(field) = world.get::<NumericField>(entity) {
        let scrub_selected = world
            .get_resource::<WidgetInteractionState>()
            .is_some_and(|state| {
                state
                    .numeric_scrubs
                    .values()
                    .any(|scrub| scrub.targets.contains(&entity))
            });
        let axis_suffix = world
            .get::<UiRole>(entity)
            .and_then(|role| match role.0.as_str() {
                "vector-axis-meters" => Some(" m"),
                "vector-axis-degrees" => Some("°"),
                _ => None,
            });
        let centered = world
            .get::<UiRole>(entity)
            .is_some_and(|role| role.0 == "centered-number");
        camera_items.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: ClipRect::from(rect),
                radius: if axis_suffix.is_some() {
                    1.0
                } else {
                    theme.corner_radius
                },
                color: if scrub_selected {
                    theme.color(ThemeColorToken::EditorActiveFieldSurface)
                } else if axis_suffix.is_some() || centered {
                    theme.surface.mix(theme.text, 0.12)
                } else {
                    theme.surface
                },
            },
        ));
        let label = world
            .get::<Label>(entity)
            .map_or_else(String::new, |label| label.text.clone());
        if let Some(suffix) = axis_suffix {
            camera_items.push(item(
                clip,
                z.saturating_add(1),
                styled_text_primitive_for_entity(
                    world,
                    entity,
                    clip,
                    TextPlacement {
                        origin: [rect.x + 14.0, rect.y + theme.spacing.control.padding_y],
                        text: label,
                    },
                    theme.text_muted,
                    theme,
                    false,
                ),
            ));
            let value = format!("{}{}", field.display(), suffix);
            let value_width = measured_text_width(world, entity, &value, theme);
            camera_items.push(item(
                clip,
                z.saturating_add(1),
                styled_text_primitive_for_entity(
                    world,
                    entity,
                    clip,
                    TextPlacement {
                        origin: [
                            rect.x + rect.width - value_width - 12.0,
                            rect.y + theme.spacing.control.padding_y,
                        ],
                        text: value,
                    },
                    theme.text,
                    theme,
                    false,
                ),
            ));
            return true;
        }
        if centered {
            let value = field.display();
            let value_width = measured_text_width(world, entity, &value, theme);
            camera_items.push(item(
                clip,
                z.saturating_add(1),
                styled_text_primitive_for_entity(
                    world,
                    entity,
                    clip,
                    TextPlacement {
                        origin: [
                            rect.x + (rect.width - value_width) * 0.5,
                            rect.y + theme.spacing.control.padding_y,
                        ],
                        text: value,
                    },
                    theme.text,
                    theme,
                    false,
                ),
            ));
            return true;
        }
        let content = if label.is_empty() {
            field.display()
        } else {
            format!("{label}: {}", field.display())
        };
        let content = if let Some(error) = &field.expression_error {
            format!("{content}  ({error})")
        } else {
            content
        };
        camera_items.push(item(
            clip,
            z.saturating_add(1),
            styled_text_primitive_for_entity(
                world,
                entity,
                clip,
                TextPlacement {
                    origin: [
                        rect.x + theme.spacing.control.padding_x,
                        rect.y + theme.spacing.control.padding_y,
                    ],
                    text: content,
                },
                if field.expression_error.is_some() {
                    theme.error
                } else {
                    theme.text
                },
                theme,
                false,
            ),
        ));
        if field.expression_error.is_some() {
            let width = theme.spacing.control.error_outline_width;
            if width.is_finite() && width > 0.0 {
                for (from, to) in [
                    ([rect.x, rect.y], [rect.x + rect.width, rect.y]),
                    (
                        [rect.x + rect.width, rect.y],
                        [rect.x + rect.width, rect.y + rect.height],
                    ),
                    (
                        [rect.x + rect.width, rect.y + rect.height],
                        [rect.x, rect.y + rect.height],
                    ),
                    ([rect.x, rect.y + rect.height], [rect.x, rect.y]),
                ] {
                    camera_items.push(item(
                        clip,
                        z.saturating_add(2),
                        Primitive::Line {
                            from,
                            to,
                            width,
                            color: theme.error,
                        },
                    ));
                }
            }
        }
        return true;
    }
    if world.get::<Combobox>(entity).is_none()
        && let Some(field) = world.get::<TextField>(entity)
    {
        let treatment = world.get::<ControlFrameTreatment>(entity).copied();
        let source_field = treatment.is_some();
        let fui = treatment == Some(ControlFrameTreatment::Underlined);
        let group = world.get::<InputGroup>(entity).cloned();
        let focused = world
            .get_resource::<UiFocus>()
            .and_then(|focus| focus.state(layout.window))
            .is_some_and(|state| state.focused == Some(entity));
        if source_field {
            camera_items.push(item(
                clip,
                z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(rect),
                    radius: theme.corner_radius,
                    color: theme.background,
                },
            ));
            let border_width = world
                .get::<UiComputedStyle>(entity)
                .and_then(|style| style.scalar(UiStyleProperty::BorderWidth))
                .unwrap_or(1.5)
                .clamp(0.0, 8.0);
            if border_width > 0.0 {
                if fui {
                    camera_items.push(item(
                        clip,
                        z.saturating_add(1),
                        Primitive::RoundedRect {
                            rect: ClipRect::from(Rect {
                                x: rect.x,
                                y: rect.y + rect.height - border_width,
                                width: rect.width,
                                height: border_width,
                            }),
                            radius: 0.0,
                            color: if focused { theme.focus } else { theme.border },
                        },
                    ));
                } else {
                    camera_items.push(item(
                        clip,
                        z.saturating_add(1),
                        Primitive::RoundedBorder {
                            rect: ClipRect::from(rect),
                            radius: theme.corner_radius,
                            width: border_width,
                            color: if focused { theme.focus } else { theme.border },
                        },
                    ));
                }
            }
        } else {
            camera_items.push(item(
                clip,
                z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(rect),
                    radius: theme.corner_radius,
                    color: if focused { theme.focus } else { theme.border },
                },
            ));
            camera_items.push(item(
                clip,
                z.saturating_add(1),
                Primitive::RoundedRect {
                    rect: ClipRect {
                        x: rect.x + 1.0,
                        y: rect.y + 1.0,
                        width: (rect.width - 2.0).max(0.0),
                        height: (rect.height - 2.0).max(0.0),
                    },
                    radius: (theme.corner_radius - 1.0).max(0.0),
                    color: theme.background,
                },
            ));
        }
        let live_text = world
            .get::<TextBuffer>(entity)
            .map_or(field.text.as_str(), TextBuffer::as_str);
        let content = if live_text.is_empty() {
            field.placeholder.clone()
        } else {
            live_text.to_owned()
        };
        let label = world
            .get::<Label>(entity)
            .map_or_else(String::new, |label| label.text.clone());
        let fallback = if label.is_empty() {
            content
        } else {
            format!("{label}: {content}")
        };
        paint_text_editor(
            world,
            entity,
            TextEditorPaint {
                clip,
                z: z.saturating_add(1),
                widget_rect: rect,
                fallback_text: fallback,
                theme,
            },
            camera_items,
        );
        if let Some(group) = group {
            let center_y = rect.y + (rect.height - theme.font_size * theme.line_height) * 0.5;
            if let Some(icon) = group.leading_icon {
                if icon == "search" {
                    let x = rect.x + 12.0;
                    let y = rect.y + (rect.height - 16.0) * 0.5;
                    camera_items.push(item(
                        clip,
                        z.saturating_add(4),
                        Primitive::Ellipse {
                            rect: ClipRect {
                                x,
                                y,
                                width: 11.0,
                                height: 11.0,
                            },
                            color: theme.text_muted,
                        },
                    ));
                    camera_items.push(item(
                        clip,
                        z.saturating_add(5),
                        Primitive::Ellipse {
                            rect: ClipRect {
                                x: x + 1.5,
                                y: y + 1.5,
                                width: 8.0,
                                height: 8.0,
                            },
                            color: theme.background,
                        },
                    ));
                    camera_items.push(item(
                        clip,
                        z.saturating_add(5),
                        Primitive::Line {
                            from: [x + 9.0, y + 9.0],
                            to: [x + 15.0, y + 15.0],
                            width: 1.5,
                            color: theme.text_muted,
                        },
                    ));
                } else {
                    camera_items.push(item(
                        clip,
                        z.saturating_add(4),
                        styled_text_primitive_for_entity(
                            world,
                            entity,
                            clip,
                            TextPlacement {
                                origin: [rect.x + 12.0, center_y],
                                text: icon,
                            },
                            theme.text_muted,
                            theme,
                            false,
                        ),
                    ));
                }
            }
            let mut right = rect.x + rect.width - 10.0;
            if let Some(hint) = group.shortcut_hint {
                let width = measured_text_width(world, entity, &hint, theme) + 16.0;
                right -= width;
                camera_items.push(item(
                    clip,
                    z.saturating_add(3),
                    Primitive::RoundedRect {
                        rect: ClipRect {
                            x: right,
                            y: rect.y + 7.0,
                            width,
                            height: rect.height - 14.0,
                        },
                        radius: (theme.corner_radius - 2.0).max(0.0),
                        color: theme.surface,
                    },
                ));
                camera_items.push(item(
                    clip,
                    z.saturating_add(4),
                    styled_text_primitive_for_entity(
                        world,
                        entity,
                        clip,
                        TextPlacement {
                            origin: [right + 8.0, center_y],
                            text: hint,
                        },
                        theme.text_muted,
                        theme,
                        false,
                    ),
                ));
            }
        }
        return true;
    }
    if let Some(area) = world.get::<TextArea>(entity) {
        let composer_input = world
            .get::<UiRole>(entity)
            .is_some_and(|role| role.0 == "assistant-composer-input");
        let treatment = world.get::<ControlFrameTreatment>(entity).copied();
        let source_field = treatment.is_some();
        let fui = treatment == Some(ControlFrameTreatment::Underlined);
        if !composer_input {
            camera_items.push(item(
                clip,
                z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(rect),
                    radius: theme.corner_radius,
                    color: if source_field {
                        theme.background
                    } else {
                        theme.surface
                    },
                },
            ));
            if source_field {
                let border_width = world
                    .get::<UiComputedStyle>(entity)
                    .and_then(|style| style.scalar(UiStyleProperty::BorderWidth))
                    .unwrap_or(1.5)
                    .clamp(0.0, 8.0);
                if border_width > 0.0 {
                    camera_items.push(item(
                        clip,
                        z.saturating_add(1),
                        if fui {
                            Primitive::RoundedRect {
                                rect: ClipRect::from(Rect {
                                    x: rect.x,
                                    y: rect.y + rect.height - border_width,
                                    width: rect.width,
                                    height: border_width,
                                }),
                                radius: 0.0,
                                color: theme.border,
                            }
                        } else {
                            Primitive::RoundedBorder {
                                rect: ClipRect::from(rect),
                                radius: theme.corner_radius,
                                width: border_width,
                                color: theme.border,
                            }
                        },
                    ));
                }
            }
        }
        let live_text = world
            .get::<TextBuffer>(entity)
            .map_or(area.field.text.as_str(), TextBuffer::as_str);
        let label = world
            .get::<Label>(entity)
            .map_or_else(String::new, |label| label.text.clone());
        let fallback = if label.is_empty() {
            live_text.to_owned()
        } else {
            format!("{label}: {live_text}")
        };
        paint_text_editor(
            world,
            entity,
            TextEditorPaint {
                clip,
                z: z.saturating_add(1),
                widget_rect: rect,
                fallback_text: fallback,
                theme,
            },
            camera_items,
        );
        if composer_input && live_text.is_empty() {
            let origin = world
                .get::<UiTextLayout>(entity)
                .and_then(UiTextLayout::text_origin)
                .unwrap_or([
                    rect.x + theme.spacing.editor.padding_x,
                    rect.y + theme.spacing.editor.padding_y,
                ]);
            camera_items.push(item(
                clip,
                z.saturating_add(3),
                styled_text_primitive_for_entity(
                    world,
                    entity,
                    clip,
                    TextPlacement {
                        origin,
                        text: "Ask anything…".into(),
                    },
                    theme.text_muted,
                    theme,
                    false,
                ),
            ));
        }
        return true;
    }
    false
}
