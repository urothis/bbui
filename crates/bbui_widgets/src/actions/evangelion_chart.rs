use super::*;

/// Hover is quantized to a visible sample. Pointer motion inside one sample
/// leaves the retained chart fragment untouched.
pub(super) fn update_chart_hover(world: &mut World, target: Entity, position: [f32; 2]) {
    let Some(chart) = world.get::<EvangelionChart>(target) else {
        return;
    };
    let Some(layout) = world.get::<UiLayoutResult>(target) else {
        return;
    };
    let [x, y, width, height] = chart.plot_bounds(
        [layout.rect.x, layout.rect.y],
        [layout.rect.width, layout.rect.height],
    );
    let next = if position[0] >= x
        && position[0] <= x + width
        && position[1] >= y
        && position[1] <= y + height
    {
        let start = chart.visible_start();
        let count = chart.labels.len() - start;
        let relative = ((position[0] - x) / width * (count - 1) as f32).round() as usize;
        Some(start + relative.min(count - 1))
    } else {
        None
    };
    if chart.hovered_sample != next
        && let Some(mut chart) = world.get_mut::<EvangelionChart>(target)
    {
        let _ = chart.set_hovered_sample(next);
    }
}

pub(super) fn clear_chart_hover(world: &mut World, target: Entity) {
    if world
        .get::<EvangelionChart>(target)
        .is_some_and(|chart| chart.hovered_sample.is_some())
        && let Some(mut chart) = world.get_mut::<EvangelionChart>(target)
    {
        let _ = chart.set_hovered_sample(None);
    }
}

pub(super) fn select_chart_range(
    world: &mut World,
    target: Entity,
    position: [f32; 2],
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    let Some(chart) = world.get::<EvangelionChart>(target) else {
        return false;
    };
    let Some(layout) = world.get::<UiLayoutResult>(target) else {
        return false;
    };
    let choice = chart
        .range_options
        .iter()
        .enumerate()
        .find_map(|(index, option)| {
            let [x, y, width, height] = chart.range_button_bounds(
                [layout.rect.x, layout.rect.y],
                [layout.rect.width, layout.rect.height],
                index,
            );
            (position[0] >= x
                && position[0] <= x + width
                && position[1] >= y
                && position[1] <= y + height)
                .then_some(option.points)
        });
    let Some(after) = choice else {
        return false;
    };
    apply_chart_range(world, target, after, emitted);
    true
}

pub(super) fn select_chart_range_key(
    world: &mut World,
    target: Entity,
    key: UiKeyCode,
    emitted: &mut Vec<WidgetEvent>,
) -> bool {
    let Some(chart) = world.get::<EvangelionChart>(target) else {
        return false;
    };
    if chart.range_options.is_empty() {
        return false;
    }
    let selected = chart.range_points.unwrap_or(chart.labels.len());
    let current = chart
        .range_options
        .iter()
        .position(|option| option.points == selected)
        .unwrap_or(0);
    let next = match key {
        UiKeyCode::ArrowLeft => current.saturating_sub(1),
        UiKeyCode::ArrowRight => (current + 1).min(chart.range_options.len() - 1),
        UiKeyCode::Home => 0,
        UiKeyCode::End => chart.range_options.len() - 1,
        _ => return false,
    };
    let after = chart.range_options[next].points;
    apply_chart_range(world, target, after, emitted);
    true
}

fn apply_chart_range(
    world: &mut World,
    target: Entity,
    after: usize,
    emitted: &mut Vec<WidgetEvent>,
) {
    let Some(chart) = world.get::<EvangelionChart>(target) else {
        return;
    };
    let before = chart.range_points;
    if before.unwrap_or(chart.labels.len()) != after
        && let Some(mut chart) = world.get_mut::<EvangelionChart>(target)
        && chart.set_range_points(Some(after)).is_ok()
    {
        let name = chart.accessible_name();
        world.entity_mut(target).insert(UiAccessibleName(name));
        emitted.push(WidgetEvent::ChartRangeChanged {
            target,
            before,
            after,
        });
    }
}
