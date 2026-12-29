use super::*;

/// Shape text without a resolved rectangle and update `UiIntrinsicSize` before
/// the layout pass. Explicit pixel widths are used for wrapped text areas;
/// fill/percent widths use their last resolved width when available; auto
/// widths retain the unbounded preferred text width.
pub fn measure_text_intrinsics(world: &mut World) {
    let batch = take_text_work(world, UiDirtyDomain::TextMeasure);
    if batch.as_ref().is_some_and(UiDirtyBatch::is_empty) {
        return;
    }
    let base_theme = world.get_resource::<Theme>().cloned().unwrap_or_default();
    let subset = batch
        .as_ref()
        .filter(|batch| !batch.all)
        .map(|batch| &batch.entities);
    let entities = text_entities(world, false, subset);
    if entities.is_empty() {
        settle_text_cursor(world);
        return;
    }

    world.resource_scope(|world, mut pipeline: Mut<TextPipeline>| {
        world.resource_scope(|world, fonts: Mut<Assets<Font>>| {
            world.resource_scope(|world, mut font_cx: Mut<FontCx>| {
                world.resource_scope(|world, mut layout_cx: Mut<LayoutCx>| {
                    for target in entities {
                        let scoped_theme =
                            bbui_style::theme_override_for_entity(world, target.entity).cloned();
                        let theme = scoped_theme.as_ref().unwrap_or(&base_theme);
                        let Some(mut text_layout) =
                            world.get::<UiTextLayout>(target.entity).cloned()
                        else {
                            continue;
                        };
                        let caption = world.get::<UiCaption>(target.entity);
                        let previous_inset = text_layout.inset;
                        if let Some(caption) = caption {
                            let spacing = &theme.spacing.control;
                            text_layout.inset = caption
                                .inset
                                .unwrap_or([spacing.padding_x * 1.5, spacing.padding_y * 1.5]);
                        }
                        let visible_text = text_layout.visible_text(&target.buffer);
                        let display_text = visible_text.text;
                        // An inline run can outgrow its old rectangle after text or font changes.
                        // Only the parent constrains its natural preferred width.
                        let available =
                            if target.node.is_some_and(|n| n.size.width == UiLength::Auto)
                                && text_layout.wrap
                            {
                                world
                                    .get::<UiParent>(target.entity)
                                    .and_then(|p| world.get::<UiLayoutResult>(p.0))
                                    .copied()
                            } else {
                                target.result
                            };
                        let max_width = intrinsic_width(&text_layout, target.node, available);
                        let computed_style = world.get::<UiComputedStyle>(target.entity).cloned();
                        let (viewport, scale_factor) =
                            logical_viewport_metrics(world, target.entity, None);
                        let font = resolve_text_font(
                            world,
                            target.entity,
                            text_layout.font(theme, computed_style.as_ref()),
                        );
                        let mut key = text_layout.cache_key(
                            &display_text,
                            max_width,
                            ShapeContext {
                                font,
                                line_height: text_layout
                                    .line_height(theme, computed_style.as_ref()),
                                scale_factor,
                                viewport_size: viewport,
                            },
                        );
                        if let Some(runs) = world.get::<crate::UiTextRuns>(target.entity) {
                            key.runs = runs.clone();
                        }
                        let minimum = if caption.is_some_and(|c| c.inset.is_none()) {
                            theme.control_height
                        } else {
                            0.
                        };
                        let measured_size = |bounds| {
                            let mut size =
                                intrinsic_size(bounds, &text_layout, target.node, key.scale_factor);
                            size[1] = size[1].max(minimum);
                            UiIntrinsicSize(size)
                        };
                        if previous_inset == text_layout.inset
                            && text_layout.intrinsic_key.as_ref() == Some(&key)
                            && let Some(bounds) = text_layout.intrinsic_bounds
                        {
                            // Padding and minimum height can change independently of shaping.
                            let size = measured_size(bounds);
                            if world.get::<UiIntrinsicSize>(target.entity) != Some(&size) {
                                world.entity_mut(target.entity).insert(size);
                            }
                            sync_baseline(world, target.entity, &text_layout, scale_factor);
                            continue;
                        }
                        let shaped = TextLayout::shape_runs(
                            &display_text,
                            max_width,
                            UiTextLayout::config(&key),
                            &key.runs,
                            &mut pipeline,
                            &fonts,
                            &mut font_cx,
                            &mut layout_cx,
                        );
                        match shaped {
                            Ok(shaped) => {
                                let bounds = shaped.bounds();
                                let size = measured_size(bounds);
                                text_layout.intrinsic_key = Some(key);
                                text_layout.intrinsic_bounds = Some(bounds);
                                text_layout.intrinsic_baseline = shaped.first_baseline();
                                text_layout.last_error = None;
                                sync_baseline(world, target.entity, &text_layout, scale_factor);
                                world.entity_mut(target.entity).insert(text_layout);

                                if world.get::<UiIntrinsicSize>(target.entity) != Some(&size) {
                                    world.entity_mut(target.entity).insert(size);
                                }
                            }
                            Err(error) => {
                                text_layout.intrinsic_key = Some(key);
                                text_layout.intrinsic_bounds = None;
                                text_layout.intrinsic_baseline = None;
                                text_layout.last_error = Some(format!("{error:?}"));
                                world.entity_mut(target.entity).remove::<UiBaseline>();
                                world.entity_mut(target.entity).insert(text_layout);
                            }
                        }
                    }
                });
            });
        });
    });
    settle_text_cursor(world);
}

fn sync_baseline(world: &mut World, entity: Entity, layout: &UiTextLayout, scale_factor: f32) {
    let baseline_parent = world
        .get::<UiParent>(entity)
        .and_then(|parent| world.get::<UiLayoutNode>(parent.0))
        .is_some_and(|node| node.align_items == UiAlign::Baseline);
    if !baseline_parent {
        if world.get::<UiBaseline>(entity).is_some() {
            world.entity_mut(entity).remove::<UiBaseline>();
        }
        return;
    }
    let Some(shaped) = layout.intrinsic_baseline else {
        if world.get::<UiBaseline>(entity).is_some() {
            world.entity_mut(entity).remove::<UiBaseline>();
        }
        return;
    };
    let padding_top = world
        .get::<UiLayoutNode>(entity)
        .map_or(0.0, |node| node.padding.top);
    let value =
        UiBaseline(padding_top + layout.inset[1].max(0.0) + shaped / scale_factor.max(0.001));
    if world.get::<UiBaseline>(entity) != Some(&value) {
        world.entity_mut(entity).insert(value);
    }
}

#[cfg(test)]
mod baseline_tests {
    use super::*;

    #[test]
    fn baseline_component_tracks_parent_alignment() {
        let mut world = World::new();
        let parent = world
            .spawn(UiLayoutNode {
                align_items: UiAlign::Baseline,
                ..Default::default()
            })
            .id();
        let child = world.spawn(UiParent(parent)).id();
        let layout = UiTextLayout {
            intrinsic_baseline: Some(12.0),
            ..Default::default()
        };
        sync_baseline(&mut world, child, &layout, 1.0);
        assert!(world.get::<UiBaseline>(child).is_some());
        world.get_mut::<UiLayoutNode>(parent).unwrap().align_items = UiAlign::Start;
        sync_baseline(&mut world, child, &layout, 1.0);
        assert!(world.get::<UiBaseline>(child).is_none());
    }
}
