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
            let property_label = world
                .get::<UiRole>(entity)
                .is_some_and(|role| role.0 == "property-label");
            let centered_label = world.get::<UiRole>(entity).is_some_and(|role| {
                matches!(
                    role.0.as_str(),
                    "centered-label" | "centered-ellipsis-label"
                )
            });
            let settings_nav_role = world.get::<UiRole>(entity).map(|role| role.0.as_str());
            let settings_nav_selected = settings_nav_role == Some("settings-nav-selected");
            let settings_nav_label = matches!(
                settings_nav_role,
                Some("settings-nav-selected" | "settings-nav-item" | "settings-nav-heading")
            );
            if settings_nav_selected {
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
            let label_x = if property_label {
                rect.x + rect.width - measured_text_width(world, entity, &label_text, theme) - 2.0
            } else if centered_label {
                rect.x + (rect.width - measured_text_width(world, entity, &label_text, theme)) * 0.5
            } else if settings_nav_label {
                rect.x + 8.0
            } else {
                rect.x
            };
            camera_items.push(item(
                clip,
                z,
                styled_text_primitive_for_entity(
                    world,
                    entity,
                    clip,
                    TextPlacement {
                        origin: [
                            label_x,
                            rect.y
                                + if settings_nav_label {
                                    ((rect.height - theme.font_size * theme.line_height) * 0.5)
                                        .max(0.0)
                                } else if property_label || centered_label {
                                    2.0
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
                    } else {
                        theme.text
                    },
                    theme,
                    false,
                ),
            ));
            return true;
        }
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
        let value_width = filled.then(|| {
            let value = if slider.kind() == NumericFieldKind::Float {
                format!("{:.3}", slider.value_projection())
            } else {
                slider.value_text()
            };
            measured_text_width(world, entity, &value, theme)
        });
        paint_slider(
            SliderPaint {
                slider: &slider,
                label: &label,
                rect,
                clip,
                z,
                enabled: enabled && slider.enabled,
                focused,
                dragging,
                filled,
                value_width,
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
    if let Some(field) = world.get::<TextField>(entity) {
        let focused = world
            .get_resource::<UiFocus>()
            .and_then(|focus| focus.state(layout.window))
            .is_some_and(|state| state.focused == Some(entity));
        camera_items.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: ClipRect::from(rect),
                radius: theme.corner_radius,
                color: if focused {
                    theme.focus
                } else {
                    base_theme.text_muted.mix(base_theme.border, 0.5)
                },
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
                color: theme.background.mix(base_theme.background, 0.65),
            },
        ));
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
        return true;
    }
    if let Some(area) = world.get::<TextArea>(entity) {
        camera_items.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: ClipRect::from(rect),
                radius: theme.corner_radius,
                color: theme.surface,
            },
        ));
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
        return true;
    }
    false
}
