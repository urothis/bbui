use super::*;

pub(super) fn same_hsv_wheel_geometry(first: &DrawItem, second: &DrawItem) -> bool {
    if first.clip != second.clip || first.z != second.z {
        return false;
    }
    matches!(
        (&first.primitive, &second.primitive),
        (
            Primitive::HsvWheel { rect: first, .. },
            Primitive::HsvWheel { rect: second, .. }
        ) if first == second
    )
}

pub(super) fn uses_theme_font_size(primitive: &Primitive) -> bool {
    match primitive {
        Primitive::Text { .. } => true,
        Primitive::TextWrapped { style, .. } => style
            .as_ref()
            .and_then(|style| style.font.as_ref())
            .is_none(),
        Primitive::TextShared { style, .. } => style.font.is_none(),
        _ => false,
    }
}

pub(super) fn uses_theme_line_height(primitive: &Primitive) -> bool {
    match primitive {
        Primitive::Text { .. } => true,
        Primitive::TextWrapped { style, .. } => {
            style.as_ref().and_then(|style| style.line_height).is_none()
        }
        Primitive::TextShared { style, .. } => style.line_height.is_none(),
        _ => false,
    }
}

pub(super) fn spawn_item_node(
    parent: &mut ChildSpawnerCommands<'_>,
    bundle: impl bevy::ecs::bundle::Bundle,
    z: i32,
    local_z: i32,
    mark_item: bool,
) -> Entity {
    if mark_item {
        parent
            .spawn((bundle, GlobalZIndex(z), ZIndex(local_z), RenderedItem))
            .id()
    } else {
        parent
            .spawn((bundle, GlobalZIndex(z), ZIndex(local_z)))
            .id()
    }
}

pub(super) fn spawn_primitive(
    parent: &mut ChildSpawnerCommands<'_>,
    item: &DrawItem,
    images: &ImageRegistry,
    context: PrimitiveRenderContext<'_>,
    output: &mut RenderedNodes,
) {
    match &item.primitive {
        Primitive::CustomMaterial { rect, material } if valid_clip(*rect) => {
            output.push(material.spawn(
                parent,
                positioned_node(*rect, item.clip),
                item.z,
                context.local_z,
            ));
        }
        Primitive::RoundedRect {
            rect,
            radius,
            color,
        } if valid_clip(*rect) => {
            let mut node = positioned_node(*rect, item.clip);
            node.border_radius = BorderRadius::all(Val::Px(radius.max(0.0)));
            output.push(spawn_item_node(
                parent,
                (node, BackgroundColor(color_to_bevy(*color))),
                item.z,
                context.local_z,
                true,
            ));
        }
        Primitive::LinearGradient { rect, stops }
        | Primitive::RoundedLinearGradient { rect, stops, .. }
            if valid_clip(*rect)
                && stops.len() >= 2
                && stops.iter().all(|(position, color)| {
                    position.is_finite()
                        && [color.0, color.1, color.2, color.3]
                            .iter()
                            .all(|value| value.is_finite())
                }) =>
        {
            let gradient = LinearGradient::to_right(
                stops
                    .iter()
                    .map(|(position, color)| {
                        ColorStop::percent(color_to_bevy(*color), position.clamp(0.0, 1.0) * 100.0)
                    })
                    .collect(),
            )
            .in_color_space(InterpolationColorSpace::Srgba);
            let mut node = positioned_node(*rect, item.clip);
            if let Primitive::RoundedLinearGradient { radius, .. } = &item.primitive {
                node.border_radius = BorderRadius::all(Val::Px(radius.max(0.0)));
            }
            output.push(spawn_item_node(
                parent,
                (node, BackgroundGradient::from(gradient)),
                item.z,
                context.local_z,
                true,
            ));
        }
        Primitive::RoundedBorder {
            rect,
            radius,
            width,
            color,
        } if valid_clip(*rect) && radius.is_finite() && width.is_finite() && *width > 0.0 => {
            let mut node = positioned_node(*rect, item.clip);
            node.border_radius = BorderRadius::all(Val::Px(radius.max(0.0)));
            node.border = UiRect::all(Val::Px(*width));
            output.push(spawn_item_node(
                parent,
                (node, BorderColor::all(color_to_bevy(*color))),
                item.z,
                context.local_z,
                true,
            ));
        }
        Primitive::GradientBorder {
            rect,
            radius,
            width,
            colors,
            phase,
        } if valid_clip(*rect)
            && radius.is_finite()
            && width.is_finite()
            && *width > 0.0
            && phase.is_finite()
            && colors.len() >= 2
            && colors.iter().all(|color| color.is_finite()) =>
        {
            let mut node = positioned_node(*rect, item.clip);
            node.border_radius = BorderRadius::all(Val::Px(radius.max(0.0)));
            node.border = UiRect::all(Val::Px(*width));
            let stops = colors
                .iter()
                .chain(colors.first())
                .enumerate()
                .map(|(index, color)| {
                    AngularColorStop::new(
                        color_to_bevy(*color),
                        std::f32::consts::TAU * index as f32 / colors.len() as f32,
                    )
                })
                .collect();
            let gradient = ConicGradient::new(UiPosition::CENTER, stops)
                .with_start(phase.rem_euclid(1.0) * std::f32::consts::TAU)
                .in_color_space(InterpolationColorSpace::Srgba);
            output.push(spawn_item_node(
                parent,
                (node, BorderGradient::from(gradient)),
                item.z,
                context.local_z,
                true,
            ));
        }
        Primitive::Ellipse { rect, color } if valid_clip(*rect) => {
            let mut node = positioned_node(*rect, item.clip);
            node.border_radius = BorderRadius::all(Val::Percent(50.0));
            output.push(spawn_item_node(
                parent,
                (node, BackgroundColor(color_to_bevy(*color))),
                item.z,
                context.local_z,
                true,
            ));
        }
        Primitive::Line {
            from,
            to,
            width,
            color,
        } if from.iter().chain(to).all(|value| value.is_finite())
            && width.is_finite()
            && *width > 0.0 =>
        {
            if let Some(entity) = spawn_line(
                parent,
                item.clip,
                *from,
                *to,
                *width,
                *color,
                RenderNodeOrder {
                    global_z: item.z,
                    local_z: context.local_z,
                    mark_item: true,
                },
            ) {
                output.push(entity);
            }
        }
        Primitive::Text {
            origin,
            text,
            color,
        } if origin.iter().all(|value| value.is_finite()) && !text.is_empty() => {
            output.push(spawn_item_node(
                parent,
                (
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(origin[0] - item.clip.x),
                        top: Val::Px(origin[1] - item.clip.y),
                        width: Val::Px((item.clip.width - (origin[0] - item.clip.x)).max(0.0)),
                        ..Default::default()
                    },
                    Text::new(text.clone()),
                    context.default_text_font.clone(),
                    LineHeight::RelativeToFont(context.text_line_height),
                    TextColor(color_to_bevy(*color)),
                ),
                item.z,
                context.local_z,
                true,
            ));
        }
        Primitive::TextWrapped { .. } | Primitive::TextShared { .. } => {
            let (origin, text, color, max_width, wrap, style) = match &item.primitive {
                Primitive::TextWrapped {
                    origin,
                    text,
                    color,
                    max_width,
                    wrap,
                    style,
                } => (origin, text, color, max_width, wrap, style.as_ref()),
                Primitive::TextShared {
                    origin,
                    text,
                    color,
                    max_width,
                    wrap,
                    style,
                } => (origin, text, color, max_width, wrap, Some(style.as_ref())),
                _ => return,
            };
            if !origin.iter().all(|value| value.is_finite())
                || !max_width.is_finite()
                || *max_width <= 0.0
                || text.is_empty()
            {
                return;
            }
            let runs = match &item.primitive {
                Primitive::TextShared { style, .. } => {
                    style.1.as_deref().filter(|r| r.valid_for(text))
                }
                _ => None,
            };
            let bundle = (
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(origin[0] - item.clip.x),
                    top: Val::Px(origin[1] - item.clip.y),
                    width: Val::Px(*max_width),
                    ..Default::default()
                },
                Text::new(if runs.is_some() {
                    String::new()
                } else {
                    text.clone()
                }),
                style
                    .as_ref()
                    .and_then(|style| style.font.clone())
                    .unwrap_or_else(|| context.default_text_font.clone()),
                style
                    .as_ref()
                    .and_then(|style| style.line_height)
                    .unwrap_or(LineHeight::RelativeToFont(context.text_line_height)),
                style
                    .as_ref()
                    .map_or(LetterSpacing::default(), |style| style.letter_spacing),
                TextColor(color_to_bevy(*color)),
                TextBounds::new_horizontal(*max_width),
                TextLayout::new(
                    style
                        .as_ref()
                        .map_or(Justify::default(), |style| style.justify),
                    style.as_ref().map_or(
                        if *wrap {
                            LineBreak::WordBoundary
                        } else {
                            LineBreak::NoWrap
                        },
                        |style| style.line_break,
                    ),
                ),
            );
            let entity =
                if let Some(effect) = style.as_ref().and_then(|style| style.effect.as_ref()) {
                    let source = spawn_item_node(parent, bundle, item.z, context.local_z, true);
                    let sibling = spawn_item_node(
                        parent,
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(origin[0] - item.clip.x),
                            top: Val::Px(origin[1] - item.clip.y),
                            width: Val::Px(0.0),
                            height: Val::Px(0.0),
                            ..Default::default()
                        },
                        item.z,
                        context.local_z,
                        true,
                    );
                    parent.commands().entity(source).insert(EffectTextSource {
                        effect: effect.clone(),
                        node: sibling,
                        left: origin[0] - item.clip.x,
                        top: origin[1] - item.clip.y,
                        original_color: color_to_bevy(*color),
                    });
                    output.push(sibling);
                    source
                } else {
                    spawn_item_node(parent, bundle, item.z, context.local_z, true)
                };
            if let Some(runs) = runs {
                let mut from = 0;
                parent.commands().entity(entity).with_children(|children| {
                    for run in &runs.0 {
                        let mut child = children.spawn((
                            bevy::text::TextSpan::new(text[from..run.end].to_owned()),
                            run.font.clone(),
                            TextColor(color_to_bevy(run.color.unwrap_or(*color))),
                            style
                                .and_then(|s| s.line_height)
                                .unwrap_or(LineHeight::RelativeToFont(context.text_line_height)),
                            style.map(|s| s.letter_spacing).unwrap_or_default(),
                        ));
                        if run.strike {
                            child.insert(bevy::text::Strikethrough);
                        }
                        from = run.end;
                    }
                });
            }
            if let Some(transform) = style.as_ref().and_then(|style| style.transform) {
                parent.commands().entity(entity).insert(transform);
            } else if let Some(scale) = style
                .as_ref()
                .map(|style| style.horizontal_scale)
                .filter(|scale| scale.is_finite() && *scale > 0.0 && *scale != 1.0)
            {
                // Bevy scales UI nodes around their center. Text horizontal
                // scaling follows the text origin so callers can position and
                // center scaled glyphs using their measured advance.
                let transform = UiTransform {
                    translation: bevy::ui::Val2::new(
                        Val::Px(-0.5 * (1.0 - scale) * *max_width),
                        Val::Px(0.0),
                    ),
                    ..UiTransform::from_scale(Vec2::new(scale, 1.0))
                };
                parent.commands().entity(entity).insert(transform);
            }
            output.push(entity);
        }
        Primitive::Image { rect, asset_id } if valid_clip(*rect) => {
            if let Some(image) = images.get(*asset_id) {
                output.push(spawn_item_node(
                    parent,
                    (
                        positioned_node(*rect, item.clip),
                        ImageNode::new(image.clone()),
                    ),
                    item.z,
                    context.local_z,
                    true,
                ));
            }
        }
        Primitive::Viewport { rect, camera } if valid_clip(*rect) => {
            output.push(spawn_item_node(
                parent,
                (
                    positioned_node(*rect, item.clip),
                    ViewportNode::new(*camera),
                ),
                item.z,
                context.local_z,
                true,
            ));
        }
        Primitive::Shadow {
            rect,
            radius,
            color,
            shadow,
            offset,
            blur,
            spread,
        } if valid_clip(*rect)
            && radius.is_finite()
            && offset.iter().all(|value| value.is_finite())
            && blur.is_finite()
            && *blur >= 0.0
            && spread.is_finite() =>
        {
            let mut node = positioned_node(*rect, item.clip);
            node.border_radius = BorderRadius::all(Val::Px(radius.max(0.0)));
            output.push(spawn_item_node(
                parent,
                (
                    node,
                    BackgroundColor(color_to_bevy(*color)),
                    BoxShadow::new(
                        color_to_bevy(*shadow),
                        Val::Px(offset[0]),
                        Val::Px(offset[1]),
                        Val::Px(*spread),
                        Val::Px(*blur),
                    ),
                ),
                item.z,
                context.local_z,
                true,
            ));
        }
        Primitive::Icon {
            rect,
            asset_id,
            tint,
        } if valid_clip(*rect) => {
            if let Some(image) = images.get(*asset_id) {
                output.push(spawn_item_node(
                    parent,
                    (
                        positioned_node(*rect, item.clip),
                        ImageNode::new(image.clone()).with_color(color_to_bevy(*tint)),
                    ),
                    item.z,
                    context.local_z,
                    true,
                ));
            }
        }
        Primitive::Bezier { .. }
        | Primitive::BezierGradient { .. }
        | Primitive::SlantedBar { .. }
        | Primitive::PolygonBar { .. }
        | Primitive::BezierArea { .. } => {
            if let (Some(values), Some(material)) =
                (bezier_material_values(item), context.bezier_material)
            {
                output.push(spawn_item_node(
                    parent,
                    (
                        positioned_node(values.rect, item.clip),
                        MaterialNode(material.clone()),
                    ),
                    item.z,
                    context.local_z,
                    true,
                ));
            }
        }
        Primitive::HsvWheel { rect, .. } if valid_clip(*rect) => {
            if let Some(material) = context.hsv_material {
                output.push(spawn_item_node(
                    parent,
                    (
                        positioned_node(*rect, item.clip),
                        MaterialNode(material.clone()),
                    ),
                    item.z,
                    context.local_z,
                    true,
                ));
            }
        }
        _ => {}
    }
}

pub(super) fn spawn_line(
    parent: &mut ChildSpawnerCommands<'_>,
    clip: ClipRect,
    from: [f32; 2],
    to: [f32; 2],
    width: f32,
    color: Rgba,
    order: RenderNodeOrder,
) -> Option<Entity> {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let length = dx.hypot(dy);
    if length <= f32::EPSILON {
        return None;
    }
    let color = BackgroundColor(color_to_bevy(color));
    if dx.abs() <= f32::EPSILON {
        let rect = ClipRect {
            x: (from[0] - width * 0.5).round(),
            y: from[1].min(to[1]),
            width,
            height: length,
        };
        Some(spawn_item_node(
            parent,
            (positioned_node(rect, clip), color),
            order.global_z,
            order.local_z,
            order.mark_item,
        ))
    } else if dy.abs() <= f32::EPSILON {
        let rect = ClipRect {
            x: from[0].min(to[0]),
            y: (from[1] - width * 0.5).round(),
            width: length,
            height: width,
        };
        Some(spawn_item_node(
            parent,
            (positioned_node(rect, clip), color),
            order.global_z,
            order.local_z,
            order.mark_item,
        ))
    } else {
        let rect = ClipRect {
            x: (from[0] + to[0]) * 0.5 - length * 0.5,
            y: (from[1] + to[1]) * 0.5 - width * 0.5,
            width: length,
            height: width,
        };
        Some(spawn_item_node(
            parent,
            (
                positioned_node(rect, clip),
                UiTransform::from_rotation(Rot2::radians(dy.atan2(dx))),
                color,
            ),
            order.global_z,
            order.local_z,
            order.mark_item,
        ))
    }
}

pub(super) fn clip_node(clip: ClipRect) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(clip.x),
        top: Val::Px(clip.y),
        width: Val::Px(clip.width),
        height: Val::Px(clip.height),
        overflow: Overflow::clip(),
        ..Default::default()
    }
}

pub(super) fn positioned_node(rect: ClipRect, clip: ClipRect) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(rect.x - clip.x),
        top: Val::Px(rect.y - clip.y),
        width: Val::Px(rect.width),
        height: Val::Px(rect.height),
        ..Default::default()
    }
}

pub(super) fn valid_clip(rect: ClipRect) -> bool {
    [rect.x, rect.y, rect.width, rect.height]
        .iter()
        .all(|value| value.is_finite())
        && rect.width > 0.0
        && rect.height > 0.0
}

pub(super) fn color_to_bevy(color: Rgba) -> Color {
    Color::srgba(color.0, color.1, color.2, color.3)
}
