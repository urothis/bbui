use super::*;

const NUMERIC_SCRUB_LOCK_DISTANCE: f64 = 3.0;

pub(super) fn numeric_target(field: &NumericField) -> NumericTarget {
    NumericTarget {
        start: field.value_projection(),
        min: field.min_projection().unwrap_or(-f64::MAX),
        max: field.max_projection().unwrap_or(f64::MAX),
        step: field.step_projection(),
    }
}

pub(super) fn exact_scrub_value(
    start: NumericValue,
    step: u64,
    motion: f64,
    modifiers: NumericModifiers,
    bounds: (Option<NumericValue>, Option<NumericValue>),
) -> NumericValue {
    let steps = motion.round() as i128;
    let delta = steps.saturating_mul(i128::from(step));
    let (start, min, max, unsigned) = match start {
        NumericValue::Integer(value) => (
            i128::from(value),
            bounds
                .0
                .and_then(|value| match value {
                    NumericValue::Integer(value) => Some(i128::from(value)),
                    _ => None,
                })
                .unwrap_or(i128::from(i64::MIN)),
            bounds
                .1
                .and_then(|value| match value {
                    NumericValue::Integer(value) => Some(i128::from(value)),
                    _ => None,
                })
                .unwrap_or(i128::from(i64::MAX)),
            false,
        ),
        NumericValue::Unsigned(value) => (
            i128::from(value),
            bounds
                .0
                .and_then(|value| match value {
                    NumericValue::Unsigned(value) => Some(i128::from(value)),
                    _ => None,
                })
                .unwrap_or(0),
            bounds
                .1
                .and_then(|value| match value {
                    NumericValue::Unsigned(value) => Some(i128::from(value)),
                    _ => None,
                })
                .unwrap_or(i128::from(u64::MAX)),
            true,
        ),
        NumericValue::Float(value) => return NumericValue::Float(value),
    };
    let mut value = start.saturating_add(delta);
    // BUI snaps integer drags to tens, or hundreds with Shift. Integer
    // division truncates toward zero, matching BUI for negative values.
    if modifiers.snap && value != min && value != max {
        let multiple = if modifiers.precision { 100 } else { 10 };
        value = (value / multiple) * multiple;
    }
    let value = value.clamp(min, max);
    if unsigned {
        NumericValue::Unsigned(value as u64)
    } else {
        NumericValue::Integer(value as i64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SliderTrackLayout {
    Native,
    SourceScalar,
    SourceRange,
}

impl SliderTrackLayout {
    pub(super) fn compact(self, width: f32) -> bool {
        match self {
            Self::Native => false,
            // Source row: 72px label + 120px track + 40px value + two 12px gaps.
            Self::SourceScalar => width < 256.0,
            // Two-thumb extension reserves a wider value readout.
            Self::SourceRange => width < 292.0,
        }
    }
}

pub(super) fn slider_track_x(rect: Rect, theme: &Theme, layout: SliderTrackLayout) -> (f32, f32) {
    let (left, right) = if layout.compact(rect.width) {
        (rect.x + 10.0, rect.x + rect.width - 10.0)
    } else if layout != SliderTrackLayout::Native {
        let value_width = if layout == SliderTrackLayout::SourceRange {
            76.0
        } else {
            40.0
        };
        (rect.x + 84.0, rect.x + rect.width - value_width - 12.0)
    } else {
        let padding = theme.spacing.control.padding_x.max(0.0);
        let handle_radius = theme.spacing.editor.handle_radius;
        let handle_radius = if handle_radius.is_finite() {
            handle_radius.clamp(3.0, 9.0)
        } else {
            6.0
        };
        (
            rect.x + padding + handle_radius,
            rect.x + rect.width - padding - handle_radius,
        )
    };
    if left <= right {
        (left, right)
    } else {
        let center = rect.x + rect.width * 0.5;
        (center, center)
    }
}

pub(super) fn slider_value_at_x(x: f32, left: f32, right: f32) -> f64 {
    if right <= left {
        0.5
    } else {
        f64::from(((x - left) / (right - left)).clamp(0.0, 1.0))
    }
}

pub(super) fn begin_range_slider_drag(
    world: &mut World,
    window: Entity,
    target: Entity,
    position: [f32; 2],
    emitted: &mut Vec<WidgetEvent>,
) {
    let Some(range) = world.get::<RangeSlider>(target).cloned() else {
        return;
    };
    if !range.enabled || range.read_only {
        return;
    }
    let rect = world
        .get::<UiLayoutResult>(target)
        .map(|layout| layout.rect)
        .or_else(|| {
            world
                .get::<UiHitBox>(target)
                .map(|hit| Rect::new(hit.rect.x, hit.rect.y, hit.rect.width, hit.rect.height))
        });
    let Some(rect) = rect else {
        return;
    };
    let base_theme = world.get_resource::<Theme>().cloned().unwrap_or_default();
    let theme = styled_theme(world, target, &base_theme);
    let layout = if world.get::<ControlFrameTreatment>(target).is_some() {
        SliderTrackLayout::SourceRange
    } else {
        SliderTrackLayout::Native
    };
    let (track_left, track_right) = slider_track_x(rect, &theme, layout);
    let before = range.values();
    let bounds = range.bounds();
    let position = slider_value_at_x(position[0], track_left, track_right);
    let thumb = range.nearest_thumb(position);
    if let Some(mut range) = world.get_mut::<RangeSlider>(target)
        && range.set_thumb_normalized(thumb, position).unwrap_or(false)
    {
        emitted.push(WidgetEvent::RangeChanged {
            target,
            before,
            after: range.values(),
        });
    }
    world
        .resource_mut::<WidgetInteractionState>()
        .range_slider_drags
        .insert(
            window,
            RangeSliderDrag {
                target,
                before,
                bounds,
                thumb,
                track_left,
                track_right,
            },
        );
}

pub(super) fn update_range_slider_drag(
    world: &mut World,
    window: Entity,
    x: f32,
    emitted: &mut Vec<WidgetEvent>,
) {
    let Some(drag) = world
        .resource::<WidgetInteractionState>()
        .range_slider_drags
        .get(&window)
        .copied()
    else {
        return;
    };
    if let Some(mut range) = world.get_mut::<RangeSlider>(drag.target)
        && range.enabled
        && !range.read_only
        && range.bounds() == drag.bounds
    {
        let before = range.values();
        let position = slider_value_at_x(x, drag.track_left, drag.track_right);
        if range
            .set_thumb_normalized(drag.thumb, position)
            .unwrap_or(false)
        {
            emitted.push(WidgetEvent::RangeChanged {
                target: drag.target,
                before,
                after: range.values(),
            });
        }
    }
}

pub(super) fn finish_range_slider_drag(
    world: &mut World,
    drag: RangeSliderDrag,
    cancelled: bool,
    emitted: &mut Vec<WidgetEvent>,
) {
    let Some(mut range) = world.get_mut::<RangeSlider>(drag.target) else {
        return;
    };
    if cancelled {
        let _ = range.set_values(drag.before);
        emitted.push(WidgetEvent::RangeCancelled {
            target: drag.target,
            restored: range.values(),
        });
    } else {
        let after = range.values();
        if after != drag.before {
            emitted.push(WidgetEvent::RangeCommitted {
                target: drag.target,
                before: drag.before,
                after,
            });
        }
    }
}

pub(super) fn cancel_range_slider_drag(
    world: &mut World,
    window: Entity,
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    let drag = world
        .resource_mut::<WidgetInteractionState>()
        .range_slider_drags
        .remove(&window);
    if let Some(drag) = drag {
        finish_range_slider_drag(world, drag, true, emitted);
        true
    } else {
        false
    }
}

pub(super) fn begin_slider_drag(
    world: &mut World,
    window: Entity,
    target: Entity,
    position: [f32; 2],
    emitted: &mut Vec<WidgetEvent>,
) {
    let Some(slider) = world.get::<Slider>(target).cloned() else {
        return;
    };
    if !slider.enabled || slider.read_only {
        return;
    }
    let (Some(min), Some(max)) = (slider.min_projection(), slider.max_projection()) else {
        return;
    };
    if !min.is_finite() || !max.is_finite() || !(max - min).is_finite() {
        return;
    }
    let rect = world
        .get::<UiLayoutResult>(target)
        .map(|layout| layout.rect)
        .or_else(|| {
            world
                .get::<UiHitBox>(target)
                .map(|hit| Rect::new(hit.rect.x, hit.rect.y, hit.rect.width, hit.rect.height))
        });
    let Some(rect) = rect else {
        return;
    };
    let base_theme = world.get_resource::<Theme>().cloned().unwrap_or_default();
    let theme = styled_theme(world, target, &base_theme);
    let layout = if world.get::<ControlFrameTreatment>(target).is_some() {
        SliderTrackLayout::SourceScalar
    } else {
        SliderTrackLayout::Native
    };
    let (track_left, track_right) = world
        .get::<crate::navigation::ScrollThumb>(target)
        .map_or_else(
            || slider_track_x(rect, &theme, layout),
            |thumb| thumb.track(rect.x, rect.width),
        );
    let before = slider.typed_value();
    if let Some(mut slider) = world.get_mut::<Slider>(target) {
        let _ =
            slider.set_normalized_value(slider_value_at_x(position[0], track_left, track_right));
        let after = slider.typed_value();
        if after != before {
            emitted.push(WidgetEvent::NumericChanging {
                target,
                before,
                after,
            });
        }
    }
    world
        .resource_mut::<WidgetInteractionState>()
        .slider_drags
        .insert(
            window,
            SliderDrag {
                target,
                before,
                min: slider.typed_min(),
                max: slider.typed_max(),
                track_left,
                track_right,
            },
        );
}

pub(super) fn update_slider_drag(
    world: &mut World,
    window: Entity,
    x: f32,
    emitted: &mut Vec<WidgetEvent>,
) {
    let Some(drag) = world
        .resource::<WidgetInteractionState>()
        .slider_drags
        .get(&window)
        .copied()
    else {
        return;
    };
    if let Some(mut slider) = world.get_mut::<Slider>(drag.target)
        && slider.enabled
        && !slider.read_only
        && slider.typed_min() == drag.min
        && slider.typed_max() == drag.max
    {
        let before = slider.typed_value();
        let _ =
            slider.set_normalized_value(slider_value_at_x(x, drag.track_left, drag.track_right));
        let after = slider.typed_value();
        if after != before {
            emitted.push(WidgetEvent::NumericChanging {
                target: drag.target,
                before,
                after,
            });
        }
    }
}

pub(super) fn finish_slider_drag(
    world: &mut World,
    drag: SliderDrag,
    cancelled: bool,
    emitted: &mut Vec<WidgetEvent>,
) {
    let Some(mut slider) = world.get_mut::<Slider>(drag.target) else {
        return;
    };
    if cancelled {
        let _ = slider.field.restore_typed_value(drag.before);
        emitted.push(WidgetEvent::NumericCancelled {
            target: drag.target,
            restored: vec![drag.before],
        });
        return;
    }
    let after = slider.typed_value();
    if drag.before != after {
        emitted.push(WidgetEvent::NumericCommitted {
            target: drag.target,
            before: drag.before,
            after,
        });
    }
}

pub(super) fn cancel_slider_drag(
    world: &mut World,
    window: Entity,
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    let drag = world
        .resource_mut::<WidgetInteractionState>()
        .slider_drags
        .remove(&window);
    if let Some(drag) = drag {
        finish_slider_drag(world, drag, true, emitted);
        true
    } else {
        false
    }
}

pub(super) fn begin_numeric_scrub(
    world: &mut World,
    window: Entity,
    target: Entity,
    position: [f32; 2],
) {
    let Some(field) = world.get::<NumericField>(target).cloned() else {
        return;
    };
    if !field.enabled || field.read_only {
        return;
    }
    let engine = if field.kind() == NumericFieldKind::Float {
        let target_data = numeric_target(&field);
        let Ok(gesture) = NumericGesture::begin(vec![target_data]) else {
            return;
        };
        NumericScrubEngine::Float {
            target_specs: vec![target_data],
            gesture,
            pending_moves: Vec::new(),
        }
    } else {
        NumericScrubEngine::Exact { motion: 0.0 }
    };
    world
        .resource_mut::<WidgetInteractionState>()
        .numeric_scrubs
        .insert(
            window,
            NumericScrub {
                entity: target,
                targets: vec![target],
                starts: vec![field.typed_value()],
                engine,
                phase: NumericScrubPhase::Selecting,
                last_position: position,
                pending_x: 0.0,
                kind: field.kind(),
                unit: field.unit,
            },
        );
    world
        .resource_mut::<CursorCaptureRequestQueue>()
        .0
        .push_back(CursorCaptureRequest::Begin {
            window,
            target,
            hide_cursor: true,
            continuous: true,
        });
}

pub(super) fn numeric_targets_crossed(
    world: &mut World,
    window: Entity,
    from: [f32; 2],
    to: [f32; 2],
    kind: NumericFieldKind,
    unit: Option<&str>,
) -> Vec<(Entity, Option<NumericTarget>, NumericValue)> {
    let delta_y = to[1] - from[1];
    if delta_y.abs() < f32::EPSILON {
        return Vec::new();
    }
    let min_y = from[1].min(to[1]);
    let max_y = from[1].max(to[1]);
    let mut query = world.query::<(Entity, &NumericField, &UiHitBox)>();
    let mut crossed: Vec<_> = query
        .iter(world)
        .filter_map(|(entity, field, hit)| {
            if field.kind() != kind
                || field.unit.as_deref() != unit
                || !field.enabled
                || field.read_only
                || hit.window.is_some_and(|hit_window| hit_window != window)
                || !is_interactable(world, entity)
            {
                return None;
            }
            let center_y = hit.rect.y + hit.rect.height * 0.5;
            if center_y < min_y || center_y > max_y {
                return None;
            }
            let t = (center_y - from[1]) / delta_y;
            let x = from[0] + (to[0] - from[0]) * t;
            let point = [x, center_y];
            if !hit.contains(point)
                || hit
                    .clip
                    .is_some_and(|clip| !clip.contains(point[0], point[1]))
            {
                return None;
            }
            Some((
                t,
                hit.z_index,
                entity,
                (kind == NumericFieldKind::Float).then(|| numeric_target(field)),
                field.typed_value(),
            ))
        })
        .collect();
    crossed.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.index().cmp(&b.2.index()))
    });
    crossed
        .into_iter()
        .map(|(_, _, entity, target, exact)| (entity, target, exact))
        .collect()
}

pub(super) fn update_numeric_scrub(
    world: &mut World,
    window: Entity,
    position: [f32; 2],
    delta_x: f32,
    modifiers: UiModifiers,
) {
    let scrub_info = world
        .resource::<WidgetInteractionState>()
        .numeric_scrubs
        .get(&window)
        .map(|scrub| {
            (
                scrub.phase,
                scrub.last_position,
                scrub.kind,
                scrub.unit.clone(),
            )
        });
    let Some((phase, last_position, kind, unit)) = scrub_info else {
        return;
    };
    let additions = if phase == NumericScrubPhase::Selecting {
        numeric_targets_crossed(
            world,
            window,
            last_position,
            position,
            kind,
            unit.as_deref(),
        )
    } else {
        Vec::new()
    };
    let modifiers = NumericModifiers {
        precision: modifiers.shift,
        snap: modifiers.control,
    };
    let (updates, exact_motion) = {
        let mut state = world.resource_mut::<WidgetInteractionState>();
        let Some(scrub) = state.numeric_scrubs.get_mut(&window) else {
            return;
        };
        if scrub.phase == NumericScrubPhase::Selecting {
            for (entity, target, start) in additions {
                if scrub.targets.contains(&entity) {
                    continue;
                }
                if let NumericScrubEngine::Float {
                    target_specs,
                    gesture,
                    ..
                } = &mut scrub.engine
                {
                    let Some(target) = target else { continue };
                    let mut next_specs = target_specs.clone();
                    next_specs.push(target);
                    let Ok(next_gesture) = NumericGesture::begin(next_specs.clone()) else {
                        continue;
                    };
                    *target_specs = next_specs;
                    *gesture = next_gesture;
                }
                scrub.targets.push(entity);
                scrub.starts.push(start);
            }
        }
        scrub.last_position = position;
        match &mut scrub.engine {
            NumericScrubEngine::Exact { motion } => {
                let increment = f64::from(delta_x) * if modifiers.precision { 0.1 } else { 1.0 };
                let next = *motion + increment;
                if next.is_finite() {
                    *motion = next;
                }
            }
            NumericScrubEngine::Float { pending_moves, .. }
                if scrub.phase == NumericScrubPhase::Selecting =>
            {
                pending_moves.push((f64::from(delta_x), modifiers));
            }
            NumericScrubEngine::Float { .. } => {}
        }
        let was_selecting = scrub.phase == NumericScrubPhase::Selecting;
        if was_selecting {
            scrub.pending_x += f64::from(delta_x);
            if scrub.pending_x.abs() < NUMERIC_SCRUB_LOCK_DISTANCE {
                return;
            }
            scrub.phase = NumericScrubPhase::Scrubbing;
        }
        match &mut scrub.engine {
            NumericScrubEngine::Float {
                gesture,
                pending_moves,
                ..
            } => {
                let values = if was_selecting {
                    let mut values = Vec::new();
                    for (movement, segment_modifiers) in std::mem::take(pending_moves) {
                        values = gesture.update(movement, segment_modifiers).to_vec();
                    }
                    values
                } else {
                    gesture.update(f64::from(delta_x), modifiers).to_vec()
                };
                (
                    scrub
                        .targets
                        .iter()
                        .copied()
                        .zip(values.into_iter().map(NumericValue::Float))
                        .collect::<Vec<_>>(),
                    0.0,
                )
            }
            NumericScrubEngine::Exact { motion } => (
                scrub
                    .targets
                    .iter()
                    .copied()
                    .zip(scrub.starts.iter().copied())
                    .collect::<Vec<_>>(),
                *motion,
            ),
        }
    };
    for (entity, value) in updates {
        let Some(mut field) = world.get_mut::<NumericField>(entity) else {
            continue;
        };
        if !field.enabled || field.read_only {
            continue;
        }
        match value {
            NumericValue::Float(value) if field.kind() == NumericFieldKind::Float => {
                let _ = field.set_value(value);
            }
            start if field.kind() != NumericFieldKind::Float => {
                let next = exact_scrub_value(
                    start,
                    field.typed_step().unwrap_or(1),
                    exact_motion,
                    modifiers,
                    field.typed_bounds(),
                );
                let _ = field.set_typed_value(next);
            }
            _ => {}
        }
    }
}

pub(super) fn finish_numeric_scrub(
    world: &mut World,
    window: Entity,
    scrub: NumericScrub,
    cancelled: bool,
    emitted: &mut Vec<WidgetEvent>,
) {
    world
        .resource_mut::<CursorCaptureRequestQueue>()
        .0
        .push_back(CursorCaptureRequest::End {
            window,
            target: scrub.entity,
            restore_position: true,
        });
    if cancelled {
        for (entity, start) in scrub
            .targets
            .iter()
            .copied()
            .zip(scrub.starts.iter().copied())
        {
            if let Some(mut field) = world.get_mut::<NumericField>(entity) {
                let _ = field.restore_typed_value(start);
            }
        }
        emitted.push(WidgetEvent::NumericCancelled {
            target: scrub.entity,
            restored: scrub.starts,
        });
        return;
    }
    let changes: Vec<_> = scrub
        .targets
        .iter()
        .copied()
        .zip(scrub.starts.iter().copied())
        .filter_map(|(entity, before)| {
            let after = world.get::<NumericField>(entity)?.typed_value();
            (before != after).then_some((entity, before, after))
        })
        .collect();
    match changes.as_slice() {
        [] => {}
        [(target, before, after)] => emitted.push(WidgetEvent::NumericCommitted {
            target: *target,
            before: *before,
            after: *after,
        }),
        _ => emitted.push(WidgetEvent::NumericGroupCommitted { changes }),
    }
}

pub(super) fn cancel_numeric_scrub(
    world: &mut World,
    window: Entity,
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    let scrub = world
        .resource_mut::<WidgetInteractionState>()
        .numeric_scrubs
        .remove(&window);
    if let Some(scrub) = scrub {
        finish_numeric_scrub(world, window, scrub, true, emitted);
        true
    } else {
        false
    }
}

pub(super) fn apply_checkbox_paint_at(world: &mut World, window: Entity, position: [f32; 2]) {
    let mut query = world.query::<(Entity, &UiHitBox, &Checkbox)>();
    let hits: Vec<_> = query
        .iter(world)
        .filter(|(entity, hit, checkbox)| {
            checkbox.enabled
                && !checkbox.read_only
                && hit.window.is_none_or(|hit_window| hit_window == window)
                && is_interactable(world, *entity)
                && hit.contains(position)
        })
        .map(|(entity, hit, _)| (hit.z_index, entity))
        .collect();
    let Some((_, target)) = hits
        .into_iter()
        .max_by_key(|(z, entity)| (*z, entity.index()))
    else {
        return;
    };
    let target_value = {
        let state = world.resource::<WidgetInteractionState>();
        let Some(transaction) = state.checkbox_paints.get(&window) else {
            return;
        };
        transaction.target
    };
    let should_visit = {
        let mut state = world.resource_mut::<WidgetInteractionState>();
        let Some(transaction) = state.checkbox_paints.get_mut(&window) else {
            return;
        };
        transaction.visited.insert(target)
    };
    if !should_visit {
        return;
    }
    let change = {
        let Some(mut checkbox) = world.get_mut::<Checkbox>(target) else {
            return;
        };
        if !checkbox.enabled || checkbox.read_only {
            return;
        }
        let before = checkbox.value;
        let after = if target_value {
            CheckboxValue::On
        } else {
            CheckboxValue::Off
        };
        checkbox.value = after;
        (before != after).then_some(CheckboxPaintChange {
            entity: target,
            before,
            after,
        })
    };
    if let Some(change) = change
        && let Some(transaction) = world
            .resource_mut::<WidgetInteractionState>()
            .checkbox_paints
            .get_mut(&window)
    {
        transaction.changes.push(change);
    }
}

pub(super) fn restore_checkboxes(world: &mut World, changes: &[CheckboxPaintChange]) {
    for change in changes {
        if let Some(mut checkbox) = world.get_mut::<Checkbox>(change.entity) {
            checkbox.value = change.before;
        }
    }
}

pub(super) fn cancel_gestures(world: &mut World, window: Entity, emitted: &mut Vec<WidgetEvent>) {
    let paint = {
        world
            .resource_mut::<WidgetInteractionState>()
            .checkbox_paints
            .remove(&window)
    };
    if let Some(paint) = paint {
        restore_checkboxes(world, &paint.changes);
        emitted.push(WidgetEvent::CheckboxPaintCancelled {
            changes: paint.changes,
        });
    }
    if let Some(scrub) = world
        .resource_mut::<WidgetInteractionState>()
        .numeric_scrubs
        .remove(&window)
    {
        finish_numeric_scrub(world, window, scrub, true, emitted);
    }
    if let Some(drag) = world
        .resource_mut::<WidgetInteractionState>()
        .slider_drags
        .remove(&window)
    {
        finish_slider_drag(world, drag, true, emitted);
    }
    if let Some(drag) = world
        .resource_mut::<WidgetInteractionState>()
        .range_slider_drags
        .remove(&window)
    {
        finish_range_slider_drag(world, drag, true, emitted);
    }
    if let Some(drag) = world
        .resource_mut::<WidgetInteractionState>()
        .color_ramp_drags
        .remove(&window)
    {
        finish_color_ramp_drag(world, drag, true, emitted);
    }
    if let Some(drag) = world
        .resource_mut::<WidgetInteractionState>()
        .hsv_color_drags
        .remove(&window)
    {
        finish_hsv_color_drag(world, drag, true, emitted);
    }
    if let Some(drag) = world
        .resource_mut::<WidgetInteractionState>()
        .curve_editor_drags
        .remove(&window)
    {
        finish_curve_editor_drag(world, drag, true, emitted);
    }
    world
        .resource_mut::<WidgetInteractionState>()
        .collection_drags
        .remove(&window);
    if let Some(drag) = world
        .resource_mut::<WidgetInteractionState>()
        .data_table_resize_drags
        .remove(&window)
    {
        finish_data_table_resize(world, drag, true, emitted);
    }
    if let Some(gesture) = world
        .resource_mut::<WidgetInteractionState>()
        .panel_reorders
        .remove(&window)
    {
        finish_panel_reorder(world, gesture, true, emitted);
    }
}
