use super::*;

pub(super) fn paint_misc_controls(paint: &mut PaintEntityContext<'_>) -> bool {
    if paint
        .world
        .get::<ConnectorWiringPaint>(paint.entity)
        .is_some()
    {
        paint_evangelion_connector_wiring(paint);
        return true;
    }
    if paint.world.get::<LevelBarsPaint>(paint.entity).is_some() {
        paint_evangelion_level_bars(paint);
        return true;
    }
    if paint
        .world
        .get::<SevenSegmentReadout>(paint.entity)
        .is_some()
    {
        paint_evangelion_seven_segment(paint);
        return true;
    }
    if paint
        .world
        .get::<EvangelionSystemMap>(paint.entity)
        .is_some()
    {
        paint_evangelion_system_map(paint);
        return true;
    }
    if paint
        .world
        .get::<EvangelionLogicFlow>(paint.entity)
        .is_some()
    {
        paint_evangelion_logic_flow(paint);
        return true;
    }
    if paint
        .world
        .get::<EvangelionConnectors>(paint.entity)
        .is_some()
    {
        paint_evangelion_connectors(paint);
        return true;
    }
    if paint
        .world
        .get::<EvangelionHexField>(paint.entity)
        .is_some()
    {
        paint_evangelion_hex_field(paint);
        return true;
    }
    if paint
        .world
        .get::<EvangelionWaveform>(paint.entity)
        .is_some()
    {
        paint_evangelion_waveform(paint);
        return true;
    }
    if paint
        .world
        .get::<EvangelionSyncView>(paint.entity)
        .is_some()
    {
        paint_evangelion_sync_view(paint);
        return true;
    }
    if paint.world.get::<EvangelionChart>(paint.entity).is_some() {
        paint_evangelion_chart(paint);
        return true;
    }
    if let Some(image) = paint
        .world
        .get::<crate::declarative::WidgetImage>(paint.entity)
    {
        paint.output.push(item(
            paint.clip,
            paint.z,
            Primitive::Image {
                rect: ClipRect::from(paint.rect),
                asset_id: image.asset_id,
            },
        ));
        return true;
    }
    if paint.world.get::<Progress>(paint.entity).is_some() {
        paint_progress(paint);
        return true;
    }
    let world = &mut *paint.world;
    let entity = paint.entity;
    let layout = paint.layout;
    let rect = paint.rect;
    let clip = paint.clip;
    let z = paint.z;
    let theme = paint.theme;
    let base_theme = paint.base_theme;
    let camera_items = &mut *paint.output;

    if let Some(tabs) = world.get::<ChoiceTabs>(entity).cloned() {
        if tabs.options.is_empty() {
            return true;
        }
        if world
            .get::<UiRole>(entity)
            .is_some_and(|role| role.0 == "evangelion-countdown-tempo")
        {
            let scale = (rect.height / 43.0).max(0.0);
            let inset = 5.0 * scale;
            let gap = 4.0 * scale;
            let count = tabs.options.len();
            let cell_width =
                ((rect.width - 2.0 * inset - gap * (count - 1) as f32) / count as f32).max(0.0);
            for (index, label) in tabs.options.iter().enumerate() {
                let x = rect.x + inset + index as f32 * (cell_width + gap);
                let cell = ClipRect {
                    x,
                    y: rect.y + inset,
                    width: cell_width,
                    height: (rect.height - 2.0 * inset).max(0.0),
                };
                camera_items.push(item(
                    clip,
                    z,
                    Primitive::RoundedRect {
                        rect: cell,
                        radius: 0.0,
                        color: theme.surface,
                    },
                ));
                let selected = index == tabs.selected;
                let ink = if selected {
                    theme.accent
                } else {
                    theme.accent.mix(theme.surface, 0.55)
                };
                let label_width = measured_text_width(world, entity, label, theme);
                camera_items.push(item(
                    clip,
                    z.saturating_add(1),
                    styled_text_primitive_for_entity(
                        world,
                        entity,
                        clip,
                        TextPlacement {
                            origin: [x + (cell_width - label_width) * 0.5, rect.y + 8.0 * scale],
                            text: label.clone(),
                        },
                        ink,
                        theme,
                        false,
                    ),
                ));
                camera_items.push(item(
                    clip,
                    z.saturating_add(1),
                    Primitive::RoundedRect {
                        rect: ClipRect {
                            x: x + 2.0 * scale,
                            y: rect.y + rect.height - 13.0 * scale,
                            width: (cell_width - 4.0 * scale).max(0.0),
                            height: 6.0 * scale,
                        },
                        radius: 0.0,
                        color: if selected {
                            theme.accent
                        } else {
                            theme.surface.mix(theme.accent, 0.1)
                        },
                    },
                ));
            }
            return true;
        }
        let count = tabs.options.len() as f32;
        let cell = rect.width / count;
        let radius = if tabs.corners == ChoiceTabsCorners::Rounded {
            theme.corner_radius
        } else {
            0.0
        };
        let source_segmented = world
            .get::<UiRole>(entity)
            .and_then(|role| match role.0.as_str() {
                "evangelion-segmented" => Some(false),
                "evangelion-segmented-fui" => Some(true),
                _ => None,
            });
        if let Some(fui) = source_segmented {
            let geometry = world
                .get::<ChoiceTabGeometry>(entity)
                .cloned()
                .or_else(|| source_segmented_geometry(world, entity, &tabs, rect, theme));
            let Some(geometry) = geometry else {
                return true;
            };
            let frame = geometry.frame;
            camera_items.push(item(
                clip,
                z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(frame),
                    radius,
                    color: if fui { theme.surface } else { theme.background },
                },
            ));
            let selected_cell = geometry.visual_cell(tabs.visual_index).unwrap_or(frame);
            let selected = ClipRect {
                x: selected_cell.x + if fui { 3.0 } else { 0.0 },
                y: selected_cell.y + if fui { 3.0 } else { 0.0 },
                width: (selected_cell.width - if fui { 6.0 } else { 0.0 }).max(0.0),
                height: (selected_cell.height - if fui { 6.0 } else { 0.0 }).max(0.0),
            };
            let tone_color = tabs
                .selected_colors
                .get(tabs.selected)
                .and_then(|color| *color);
            let selected_color = tone_color.unwrap_or(theme.accent);
            camera_items.push(item(
                clip,
                z.saturating_add(1),
                Primitive::RoundedRect {
                    rect: selected,
                    radius: (radius - 2.0).max(0.0),
                    color: if fui {
                        selected_color.with_alpha(if tone_color.is_some() { 0.12 } else { 0.045 })
                    } else {
                        selected_color
                    },
                },
            ));
            if fui {
                camera_items.push(item(
                    clip,
                    z.saturating_add(2),
                    Primitive::RoundedBorder {
                        rect: selected,
                        radius: (radius - 2.0).max(0.0),
                        width: 1.0,
                        color: theme.border,
                    },
                ));
            } else {
                for index in 1..tabs.options.len() {
                    let x = geometry.cells[index].x;
                    camera_items.push(item(
                        clip,
                        z.saturating_add(2),
                        Primitive::Line {
                            from: [x, frame.y],
                            to: [x, frame.y + frame.height],
                            width: 1.0,
                            color: theme.border.with_alpha(0.45),
                        },
                    ));
                }
                camera_items.push(item(
                    clip,
                    z.saturating_add(2),
                    Primitive::RoundedBorder {
                        rect: ClipRect::from(frame),
                        radius,
                        width: 1.5,
                        color: theme.accent,
                    },
                ));
            }
            for (index, label) in tabs.options.iter().enumerate() {
                let cell = geometry.cells[index];
                let available = (cell.width - 12.0).max(0.0);
                let measured = measured_text_width(world, entity, label, theme);
                let visible = if measured > available {
                    fit_text_to_width(world, entity, label, theme, available)
                } else {
                    label.clone()
                };
                let width = if visible == *label {
                    measured
                } else {
                    measured_text_width(world, entity, &visible, theme)
                };
                camera_items.push(item(
                    clip,
                    z.saturating_add(3),
                    styled_text_primitive_for_entity(
                        world,
                        entity,
                        clip,
                        TextPlacement {
                            origin: [
                                cell.x + (cell.width - width) * 0.5,
                                cell.y + (cell.height - theme.font_size * theme.line_height) * 0.5,
                            ],
                            text: visible,
                        },
                        if !tabs.enabled {
                            theme.disabled
                        } else if index == tabs.selected {
                            if fui {
                                selected_color
                            } else {
                                tabs.selected_foregrounds
                                    .get(index)
                                    .and_then(|color| *color)
                                    .unwrap_or(theme.background)
                            }
                        } else if fui {
                            theme.text_muted
                        } else {
                            theme.accent
                        },
                        theme,
                        false,
                    ),
                ));
            }
            let focused = world
                .get_resource::<UiFocus>()
                .and_then(|focus| focus.state(layout.window))
                .is_some_and(|state| state.focused == Some(entity));
            if focused {
                push_rounded_outline(
                    frame,
                    radius,
                    theme.focus,
                    clip,
                    z.saturating_add(4),
                    camera_items,
                );
            }
            return true;
        }
        let source_tab_role = world.get::<UiRole>(entity).map(|role| role.0.as_str());
        if matches!(
            source_tab_role,
            Some("evangelion-tabs" | "evangelion-tabs-fui")
        ) {
            let fui = source_tab_role == Some("evangelion-tabs-fui");
            camera_items.push(item(
                clip,
                z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(rect),
                    radius: 0.0,
                    color: theme.surface,
                },
            ));
            let selected = ClipRect {
                x: rect.x + cell * tabs.visual_index,
                y: rect.y,
                width: cell,
                height: rect.height,
            };
            camera_items.push(item(
                clip,
                z.saturating_add(1),
                Primitive::RoundedRect {
                    rect: selected,
                    radius: 0.0,
                    color: if fui {
                        theme.text.with_alpha(0.045)
                    } else {
                        theme.accent
                    },
                },
            ));
            if fui {
                camera_items.push(item(
                    clip,
                    z.saturating_add(2),
                    Primitive::RoundedBorder {
                        rect: selected,
                        radius: 0.0,
                        width: 1.0,
                        color: theme.border,
                    },
                ));
            } else {
                for index in 1..tabs.options.len() {
                    let x = rect.x + cell * index as f32;
                    camera_items.push(item(
                        clip,
                        z.saturating_add(2),
                        Primitive::Line {
                            from: [x, rect.y + 4.0],
                            to: [x, rect.y + rect.height - 4.0],
                            width: 1.0,
                            color: theme.border.with_alpha(0.4),
                        },
                    ));
                }
            }
            camera_items.push(item(
                clip,
                z.saturating_add(2),
                Primitive::Line {
                    from: [rect.x, rect.y + rect.height - 1.0],
                    to: [rect.x + rect.width, rect.y + rect.height - 1.0],
                    width: 1.0,
                    color: theme.border,
                },
            ));
            for (index, label) in tabs.options.iter().enumerate() {
                let width = measured_text_width(world, entity, label, theme);
                camera_items.push(item(
                    clip,
                    z.saturating_add(3),
                    styled_text_primitive_for_entity(
                        world,
                        entity,
                        clip,
                        TextPlacement {
                            origin: [
                                rect.x + cell * (index as f32 + 0.5) - width * 0.5,
                                rect.y + (rect.height - theme.font_size * theme.line_height) * 0.5,
                            ],
                            text: label.clone(),
                        },
                        if !tabs.enabled {
                            theme.disabled
                        } else if index == tabs.selected {
                            if fui { theme.text } else { theme.background }
                        } else {
                            theme.text_muted
                        },
                        theme,
                        false,
                    ),
                ));
            }
            return true;
        }
        if tabs.variant != ChoiceTabsVariant::Underline {
            camera_items.push(item(
                clip,
                z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(rect),
                    radius,
                    color: if tabs.variant == ChoiceTabsVariant::Pill {
                        theme.surface
                    } else {
                        theme.border
                    },
                },
            ));
            if tabs.variant == ChoiceTabsVariant::Outline {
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
                        radius: (radius - 1.0).max(0.0),
                        color: theme.background,
                    },
                ));
            }
        }
        let x = rect.x + cell * tabs.visual_index;
        let selected_color = tabs
            .selected_colors
            .get(tabs.selected)
            .and_then(|color| *color)
            .unwrap_or(theme.accent);
        match tabs.variant {
            ChoiceTabsVariant::Pill | ChoiceTabsVariant::Outline => {
                let selected = ClipRect {
                    x: x + 3.0,
                    y: rect.y + 3.0,
                    width: (cell - 6.0).max(0.0),
                    height: (rect.height - 6.0).max(0.0),
                };
                camera_items.push(item(
                    clip,
                    z.saturating_add(2),
                    Primitive::RoundedRect {
                        rect: selected,
                        radius: (radius - 2.0).max(0.0),
                        color: if tabs.variant == ChoiceTabsVariant::Pill
                            || !tabs.selected_colors.is_empty()
                        {
                            selected_color
                        } else {
                            selected_color.mix(theme.surface, 0.72)
                        },
                    },
                ));
                if tabs.variant == ChoiceTabsVariant::Outline {
                    push_rounded_outline(
                        Rect {
                            x: selected.x,
                            y: selected.y,
                            width: selected.width,
                            height: selected.height,
                        },
                        (radius - 2.0).max(0.0),
                        selected_color,
                        clip,
                        z.saturating_add(3),
                        camera_items,
                    );
                }
            }
            ChoiceTabsVariant::Underline => {
                camera_items.push(item(
                    clip,
                    z.saturating_add(2),
                    Primitive::RoundedRect {
                        rect: ClipRect {
                            x: x + 8.0,
                            y: rect.y + rect.height - 3.0,
                            width: (cell - 16.0).max(0.0),
                            height: 3.0,
                        },
                        radius: 1.5,
                        color: selected_color,
                    },
                ));
            }
        }
        for (index, label) in tabs.options.iter().enumerate() {
            let width = measured_text_width(world, entity, label, theme);
            let color = if !tabs.enabled {
                theme.disabled
            } else if index == tabs.selected
                && (tabs.variant == ChoiceTabsVariant::Pill || !tabs.selected_colors.is_empty())
            {
                theme.background
            } else {
                theme.text
            };
            camera_items.push(item(
                clip,
                z.saturating_add(3),
                styled_text_primitive_for_entity(
                    world,
                    entity,
                    clip,
                    TextPlacement {
                        origin: [
                            rect.x + cell * (index as f32 + 0.5) - width * 0.5,
                            rect.y + (rect.height - theme.font_size * theme.line_height) * 0.5,
                        ],
                        text: label.clone(),
                    },
                    color,
                    theme,
                    false,
                ),
            ));
        }
        let focused = world
            .get_resource::<UiFocus>()
            .and_then(|focus| focus.state(layout.window))
            .is_some_and(|state| state.focused == Some(entity));
        if focused {
            push_rounded_outline(
                rect,
                radius,
                theme.focus,
                clip,
                z.saturating_add(4),
                camera_items,
            );
        }
        return true;
    }

    if world
        .get::<UiRole>(entity)
        .is_some_and(|role| role.0 == "settings-row")
    {
        camera_items.push(item(
            clip,
            z,
            Primitive::Line {
                from: [rect.x, rect.y + rect.height - 1.0],
                to: [rect.x + rect.width, rect.y + rect.height - 1.0],
                width: 1.0,
                color: base_theme.border.with_alpha(0.65),
            },
        ));
        return true;
    }

    if let Some(role) = world.get::<UiRole>(entity).map(|role| role.0.as_str())
        && matches!(
            role,
            "workspace-tab-bar" | "workspace-tab-pair" | "workspace-tab-group"
        )
    {
        let pair = role == "workspace-tab-pair";
        let selected = pair
            && world
                .get::<bbui_core::UiTab>(entity)
                .is_some_and(|tab| tab.selected);
        camera_items.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: ClipRect::from(rect),
                radius: if selected { theme.corner_radius } else { 0.0 },
                color: if role != "workspace-tab-group" {
                    theme.surface
                } else {
                    theme.background
                },
            },
        ));
        if selected {
            camera_items.push(item(
                clip,
                z.saturating_add(1),
                Primitive::RoundedRect {
                    rect: ClipRect {
                        x: rect.x,
                        y: rect.y + rect.height - theme.corner_radius.min(rect.height),
                        width: rect.width,
                        height: theme.corner_radius.min(rect.height),
                    },
                    radius: 0.0,
                    color: theme.surface,
                },
            ));
            camera_items.push(item(
                clip,
                z.saturating_add(2),
                Primitive::RoundedRect {
                    rect: ClipRect {
                        x: rect.x + 2.0,
                        y: rect.y,
                        width: (rect.width - 4.0).max(0.0),
                        height: 2.0,
                    },
                    radius: 1.0,
                    color: base_theme.accent,
                },
            ));
        }
        return true;
    }

    if world
        .get::<UiRole>(entity)
        .is_some_and(|role| matches!(role.0.as_str(), EditorRole::MENU_BAR | EditorRole::TAB_RAIL))
    {
        let rail_color = base_theme.color(ThemeColorToken::EditorChromeSurface);
        camera_items.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: ClipRect::from(rect),
                radius: 0.0,
                color: rail_color,
            },
        ));
        return true;
    }

    if let Some(option) = world.get::<DropdownOptionControl>(entity) {
        let select_role = world
            .get::<UiRole>(option.owner)
            .map(|role| role.0.as_str());
        if matches!(
            select_role,
            Some("evangelion-select" | "evangelion-select-fui")
        ) {
            let fui = select_role == Some("evangelion-select-fui");
            let owner_theme = styled_theme(world, option.owner, base_theme);
            let color = if !option.enabled {
                owner_theme.disabled_surface
            } else if option.highlighted {
                if fui {
                    owner_theme.accent.with_alpha(0.10)
                } else {
                    owner_theme.accent
                }
            } else if option.selected {
                if fui {
                    owner_theme.surface.with_alpha(0.0)
                } else {
                    owner_theme.selection
                }
            } else {
                if fui {
                    owner_theme.surface.with_alpha(0.0)
                } else {
                    owner_theme.surface
                }
            };
            camera_items.push(item(
                clip,
                z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(rect),
                    radius: owner_theme.corner_radius,
                    color,
                },
            ));
            let label_y =
                rect.y + (rect.height - owner_theme.font_size * owner_theme.line_height) * 0.5;
            if option.selected {
                camera_items.push(item(
                    clip,
                    z.saturating_add(1),
                    styled_text_primitive_for_entity(
                        world,
                        option.owner,
                        clip,
                        TextPlacement {
                            origin: [rect.x + 10.0, label_y],
                            text: "✓".into(),
                        },
                        if option.highlighted && !fui {
                            owner_theme.background
                        } else {
                            owner_theme.accent
                        },
                        &owner_theme,
                        false,
                    ),
                ));
            }
            camera_items.push(item(
                clip,
                z.saturating_add(1),
                styled_text_primitive_for_entity(
                    world,
                    option.owner,
                    clip,
                    TextPlacement {
                        origin: [rect.x + 32.0, label_y],
                        text: option.label.clone(),
                    },
                    if option.highlighted && !fui {
                        owner_theme.background
                    } else if option.highlighted && fui {
                        owner_theme.accent
                    } else if option.enabled {
                        if option.selected {
                            owner_theme.accent
                        } else {
                            owner_theme.text
                        }
                    } else {
                        owner_theme.disabled
                    },
                    &owner_theme,
                    false,
                ),
            ));
            return true;
        }
        let empty_result = world
            .get::<Combobox>(option.owner)
            .is_some_and(|combo| combo.filtered_indices.is_empty());
        let color = if empty_result {
            theme.surface
        } else if !option.enabled {
            theme.color(ThemeColorToken::MenuDisabledSurface)
        } else if option.selected || option.highlighted {
            theme.color(ThemeColorToken::MenuSelectedSurface)
        } else {
            theme.surface
        };
        camera_items.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: ClipRect::from(rect),
                radius: theme.corner_radius,
                color,
            },
        ));
        camera_items.push(item(
            clip,
            z.saturating_add(1),
            styled_text_primitive_for_entity(
                world,
                entity,
                clip,
                TextPlacement {
                    origin: [
                        rect.x + theme.spacing.menu.padding_x,
                        rect.y + theme.spacing.menu.padding_y,
                    ],
                    text: option.label.clone(),
                },
                if empty_result {
                    theme.text_muted
                } else if option.enabled {
                    theme.text
                } else {
                    theme.color(ThemeColorToken::MenuDisabledText)
                },
                theme,
                false,
            ),
        ));
        return true;
    }
    if let Some(combo) = world.get::<Combobox>(entity).cloned()
        && let Some(dropdown) = world.get::<Dropdown>(entity).cloned()
    {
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
                color: if focused || dropdown.open {
                    theme.focus
                } else {
                    theme.border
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
                color: theme.surface,
            },
        ));
        if dropdown.open
            && let Some(popup_state) = world.get::<DropdownPopupState>(entity)
            && !popup_state.popup.bounds.is_empty()
        {
            let popup = popup_state.popup.bounds;
            let popup_clip = ClipRect::from(popup_state.viewport);
            let shadow_clip =
                popup_viewport_clip(world, layout.window, layout.clip, popup_state.viewport);
            push_popup_surface(
                popup,
                popup_clip,
                shadow_clip,
                z.saturating_add(80),
                theme,
                base_theme,
                camera_items,
            );
        }
        if dropdown.open {
            paint_text_editor(
                world,
                entity,
                TextEditorPaint {
                    clip,
                    z: z.saturating_add(2),
                    widget_rect: rect,
                    fallback_text: if combo.query.is_empty() {
                        combo.placeholder.clone()
                    } else {
                        combo.query.clone()
                    },
                    theme,
                },
                camera_items,
            );
        } else {
            let label = fit_text_to_width(
                world,
                entity,
                &combo.selection_label(),
                theme,
                (rect.width - 46.0).max(0.0),
            );
            camera_items.push(item(
                clip,
                z.saturating_add(2),
                styled_text_primitive_for_entity(
                    world,
                    entity,
                    clip,
                    TextPlacement {
                        origin: [
                            rect.x + 12.0,
                            rect.y + (rect.height - theme.font_size * theme.line_height) * 0.5,
                        ],
                        text: label,
                    },
                    if combo.selected.is_empty() {
                        theme.text_muted
                    } else {
                        theme.text
                    },
                    theme,
                    false,
                ),
            ));
        }
        camera_items.push(item(
            clip,
            z.saturating_add(3),
            Primitive::RoundedRect {
                rect: ClipRect {
                    x: rect.x + rect.width - 30.0,
                    y: rect.y + 2.0,
                    width: 28.0,
                    height: (rect.height - 4.0).max(0.0),
                },
                radius: 0.0,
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
                    origin: [
                        rect.x + rect.width - 22.0,
                        rect.y + (rect.height - theme.font_size * theme.line_height) * 0.5,
                    ],
                    text: if dropdown.open {
                        "⌃".into()
                    } else {
                        "⌄".into()
                    },
                },
                theme.text_muted,
                theme,
                false,
            ),
        ));
        return true;
    }
    if let Some(dropdown) = world.get::<Dropdown>(entity) {
        let dropdown_role = world.get::<UiRole>(entity).map(|role| role.0.as_str());
        if matches!(
            dropdown_role,
            Some("evangelion-select" | "evangelion-select-fui")
        ) {
            let fui = dropdown_role == Some("evangelion-select-fui");
            camera_items.push(item(
                clip,
                z,
                Primitive::RoundedRect {
                    rect: ClipRect::from(rect),
                    radius: theme.corner_radius,
                    color: theme.surface,
                },
            ));
            let border_width = world
                .get::<UiComputedStyle>(entity)
                .and_then(|style| style.scalar(UiStyleProperty::BorderWidth))
                .unwrap_or(1.5)
                .clamp(0.0, 8.0);
            if border_width > 0.0 && !fui {
                camera_items.push(item(
                    clip,
                    z.saturating_add(1),
                    Primitive::RoundedBorder {
                        rect: ClipRect::from(rect),
                        radius: theme.corner_radius,
                        width: border_width,
                        color: theme.border,
                    },
                ));
            }
            if border_width > 0.0 && fui {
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
                        color: theme.border,
                    },
                ));
            }
            if dropdown.open
                && let Some(popup_state) = world.get::<DropdownPopupState>(entity)
                && !popup_state.popup.bounds.is_empty()
            {
                let popup = popup_state.popup.bounds;
                let popup_clip = ClipRect::from(popup_state.viewport);
                let popup_z = z.saturating_add(80);
                camera_items.push(item(
                    popup_clip,
                    popup_z,
                    Primitive::RoundedRect {
                        rect: ClipRect::from(popup),
                        radius: theme.corner_radius,
                        color: if fui { theme.selection } else { theme.surface },
                    },
                ));
                camera_items.push(item(
                    popup_clip,
                    popup_z.saturating_add(12),
                    Primitive::RoundedBorder {
                        rect: ClipRect::from(popup),
                        radius: theme.corner_radius,
                        width: if fui {
                            border_width.max(1.0)
                        } else {
                            (2.0 * border_width).max(1.0)
                        },
                        color: if fui { theme.border } else { theme.accent },
                    },
                ));
            }
            let choice = dropdown
                .selected
                .and_then(|index| dropdown.options.get(index))
                .map_or_else(
                    || {
                        world
                            .get::<Label>(entity)
                            .map_or(String::new(), |label| label.text.clone())
                    },
                    Clone::clone,
                );
            let y = rect.y + (rect.height - theme.font_size * theme.line_height) * 0.5;
            let visible =
                fit_text_to_width(world, entity, &choice, theme, (rect.width - 40.0).max(0.0));
            camera_items.push(item(
                clip,
                z.saturating_add(2),
                styled_text_primitive_for_entity(
                    world,
                    entity,
                    clip,
                    TextPlacement {
                        origin: [rect.x + 12.0, y],
                        text: visible,
                    },
                    theme.text,
                    theme,
                    false,
                ),
            ));
            camera_items.push(item(
                clip,
                z.saturating_add(2),
                styled_text_primitive_for_entity(
                    world,
                    entity,
                    clip,
                    TextPlacement {
                        origin: [rect.x + rect.width - 22.0, y],
                        text: "▾".into(),
                    },
                    theme.accent,
                    theme,
                    false,
                ),
            ));
            return true;
        }
        let compact = dropdown_role == Some("compact-dropdown");
        let icon_only = dropdown_role == Some("icon-dropdown");
        camera_items.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: ClipRect::from(rect),
                radius: theme.corner_radius,
                color: if compact || icon_only {
                    base_theme.background.mix(base_theme.surface, 0.35)
                } else {
                    theme.surface
                },
            },
        ));
        let label = world
            .get::<Label>(entity)
            .map_or_else(String::new, |label| label.text.clone());
        let choice = dropdown
            .selected
            .and_then(|index| dropdown.options.get(index))
            .cloned()
            .unwrap_or_default();
        if compact || icon_only {
            push_rounded_outline(
                Rect {
                    x: rect.x + 0.5,
                    y: rect.y + 0.5,
                    width: (rect.width - 1.0).max(0.0),
                    height: (rect.height - 1.0).max(0.0),
                },
                theme.corner_radius,
                base_theme.surface.mix(base_theme.text, 0.25),
                clip,
                z.saturating_add(1),
                camera_items,
            );
        }
        if dropdown.open
            && let Some(popup_state) = world.get::<DropdownPopupState>(entity)
            && !popup_state.popup.bounds.is_empty()
        {
            let popup = popup_state.popup.bounds;
            let popup_clip = ClipRect::from(popup_state.viewport);
            let popup_z = z.saturating_add(80);
            let shadow_clip =
                popup_viewport_clip(world, layout.window, layout.clip, popup_state.viewport);
            push_popup_surface(
                popup,
                popup_clip,
                shadow_clip,
                popup_z,
                theme,
                base_theme,
                camera_items,
            );
        }
        if compact || icon_only {
            let text_y = rect.y + (rect.height - theme.font_size * theme.line_height) * 0.5;
            for (x, text, color) in [
                (
                    rect.x + 5.0,
                    "▣".to_owned(),
                    if icon_only {
                        Rgba(0.91, 0.52, 0.23, 1.0)
                    } else {
                        theme.text
                    },
                ),
                (
                    rect.x + 21.0,
                    if compact { choice } else { String::new() },
                    theme.text,
                ),
                (rect.x + rect.width - 14.0, "⌄".to_owned(), theme.text),
            ] {
                if !text.is_empty() {
                    camera_items.push(item(
                        clip,
                        z.saturating_add(2),
                        styled_text_primitive_for_entity(
                            world,
                            entity,
                            clip,
                            TextPlacement {
                                origin: [x, text_y],
                                text,
                            },
                            color,
                            theme,
                            false,
                        ),
                    ));
                }
            }
        } else {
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
                        text: if label.is_empty() {
                            choice
                        } else {
                            format!("{label}: {choice} ▾")
                        },
                    },
                    theme.text,
                    theme,
                    false,
                ),
            ));
        }
        return true;
    }
    if let Some(panel) = world.get::<Panel>(entity) {
        if let Some(disclosure) = world.get::<EvangelionDisclosure>(entity).cloned() {
            let panel = panel.clone();
            paint_evangelion_disclosure(
                world,
                &panel,
                &disclosure,
                DisclosureGeometry { rect, clip, z },
                theme,
                camera_items,
            );
            return true;
        }
        let panel_hovered = world
            .get_resource::<UiFocus>()
            .and_then(|focus| focus.state(layout.window))
            .is_some_and(|state| state.hovered == Some(entity));
        let object_panel = world
            .get::<UiRole>(entity)
            .is_some_and(|role| role.0 == EditorRole::PRIMARY_PANEL);
        let sub_panel = world
            .get::<UiRole>(entity)
            .is_some_and(|role| role.0 == EditorRole::SUB_PANEL);
        let header_height = rect.height.min(panel_header_height(world, entity, theme));
        let panel_rect = Rect {
            height: header_height + (rect.height - header_height).max(0.0) * panel.state.progress,
            ..rect
        };
        camera_items.push(item(
            clip,
            z,
            Primitive::RoundedRect {
                rect: ClipRect::from(panel_rect),
                radius: theme.corner_radius,
                color: if sub_panel {
                    base_theme.color(ThemeColorToken::EditorSubpanelSurface)
                } else {
                    if panel_hovered {
                        base_theme.surface
                    } else {
                        theme.surface
                    }
                },
            },
        ));
        if sub_panel {
            camera_items.push(item(
                clip,
                z.saturating_add(1),
                Primitive::RoundedRect {
                    rect: ClipRect::from(Rect {
                        height: header_height,
                        ..rect
                    }),
                    radius: 0.0,
                    color: base_theme.surface,
                },
            ));
        }
        let arrow = if panel.state.target_expanded {
            "▾"
        } else {
            "▸"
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
                        rect.x
                            + if sub_panel {
                                20.0
                            } else {
                                theme.spacing.panel.content_padding
                            },
                        rect.y + theme.spacing.panel.content_padding,
                    ],
                    text: if object_panel {
                        arrow.into()
                    } else {
                        format!("{arrow} {}", panel.title)
                    },
                },
                theme.text,
                theme,
                false,
            ),
        ));
        if object_panel {
            camera_items.push(item(
                clip,
                z.saturating_add(2),
                styled_text_primitive_for_entity(
                    world,
                    entity,
                    clip,
                    TextPlacement {
                        origin: [rect.x + 39.0, rect.y + theme.spacing.panel.content_padding],
                        text: panel.title.clone(),
                    },
                    theme.text,
                    theme,
                    false,
                ),
            ));
            camera_items.push(item(
                clip,
                z.saturating_add(2),
                styled_text_primitive_for_entity(
                    world,
                    entity,
                    clip,
                    TextPlacement {
                        origin: [rect.x + 20.0, rect.y + theme.spacing.panel.content_padding],
                        text: "▣".into(),
                    },
                    base_theme.color(ThemeColorToken::EditorObjectAccent),
                    theme,
                    false,
                ),
            ));
        }
        let reorderable = !sub_panel
            && world
                .get::<UiParent>(entity)
                .and_then(|parent| world.get::<PanelGroup>(parent.0))
                .is_some_and(|group| group.reorderable);
        if reorderable {
            let dot_color = theme.text_muted.mix(theme.surface, 0.45);
            for row in 0..3 {
                for column in 0..4 {
                    camera_items.push(item(
                        clip,
                        z.saturating_add(2),
                        Primitive::Ellipse {
                            rect: ClipRect {
                                x: rect.x + rect.width - 20.0 + column as f32 * 3.0,
                                y: rect.y + header_height * 0.5 - 3.5 + row as f32 * 3.0,
                                width: 1.5,
                                height: 1.5,
                            },
                            color: dot_color,
                        },
                    ));
                }
            }
        }
        return true;
    }
    false
}
