//! Package-owned pointer and keyboard routing for retained charts.

use crate::charts::EvaChart;
use crate::paint::ChartHeaderMeasureCache;
use bbui_core::{
    UiAccessibleName, UiFocus, UiKeyCode, UiPointerButton, UiRoutedEvent, UiRoutedEvents,
};
use bbui_layout::UiLayoutResult;
use bevy::prelude::*;

/// A host-visible range selection from one chart.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartRangeChanged {
    pub target: Entity,
    pub before: Option<usize>,
    pub after: usize,
}

pub(crate) fn process_chart_input(
    routed: Res<UiRoutedEvents>,
    focus: Res<UiFocus>,
    mut charts: Query<(
        &mut EvaChart,
        &UiLayoutResult,
        Option<&ChartHeaderMeasureCache>,
    )>,
    mut changes: MessageWriter<ChartRangeChanged>,
    mut commands: Commands,
) {
    for event in &routed.events {
        match *event {
            UiRoutedEvent::PointerEnter { window, target } => {
                let Some(position) = focus.state(window).and_then(|state| state.pointer_position)
                else {
                    continue;
                };
                if let Ok((chart, layout, header)) = charts.get_mut(target) {
                    update_hover(chart, layout, header, position);
                }
            }
            UiRoutedEvent::PointerMoved {
                target, position, ..
            } => {
                if let Ok((chart, layout, header)) = charts.get_mut(target) {
                    update_hover(chart, layout, header, position);
                }
            }
            UiRoutedEvent::PointerLeave { target, .. }
            | UiRoutedEvent::PointerCancel { target, .. } => {
                if let Ok((mut chart, _, _)) = charts.get_mut(target)
                    && chart.hovered_sample.is_some()
                {
                    let _ = chart.set_hovered_sample(None);
                }
            }
            UiRoutedEvent::Click {
                target,
                button: UiPointerButton::Primary,
                position,
                ..
            } => {
                if let Ok((chart, layout, header)) = charts.get_mut(target) {
                    let measured_widths = header.and_then(|cache| cache.range_widths(&chart));
                    let choice =
                        chart
                            .range_options
                            .iter()
                            .enumerate()
                            .find_map(|(index, option)| {
                                let [x, y, width, height] = chart.range_button_bounds_with_widths(
                                    [layout.rect.x, layout.rect.y],
                                    [layout.rect.width, layout.rect.height],
                                    index,
                                    measured_widths,
                                );
                                (position[0] >= x
                                    && position[0] <= x + width
                                    && position[1] >= y
                                    && position[1] <= y + height)
                                    .then_some(option.points)
                            });
                    if let Some(after) = choice {
                        apply_range(chart, target, after, &mut changes, &mut commands);
                    }
                }
            }
            UiRoutedEvent::Key {
                target,
                key,
                pressed: true,
                ..
            } => {
                if let Ok((chart, _, _)) = charts.get_mut(target)
                    && !chart.range_options.is_empty()
                {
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
                        _ => continue,
                    };
                    let after = chart.range_options[next].points;
                    apply_range(chart, target, after, &mut changes, &mut commands);
                }
            }
            _ => {}
        }
    }
}

fn update_hover(
    mut chart: Mut<EvaChart>,
    layout: &UiLayoutResult,
    header: Option<&ChartHeaderMeasureCache>,
    position: [f32; 2],
) {
    let original_header = header
        .map(|cached| cached.original_header(&chart, layout.rect.width))
        .unwrap_or_else(|| chart.original_plate_header(layout.rect.width));
    let [x, y, width, height] = chart.plot_bounds_with_original_header(
        [layout.rect.x, layout.rect.y],
        [layout.rect.width, layout.rect.height],
        original_header,
    );
    let next = if position[0] >= x
        && position[0] <= x + width
        && position[1] >= y
        && position[1] <= y + height
        && width > 0.0
    {
        let start = chart.visible_start();
        let count = chart.labels.len().saturating_sub(start);
        (count > 1).then(|| {
            let relative = ((position[0] - x) / width * (count - 1) as f32).round() as usize;
            start + relative.min(count - 1)
        })
    } else {
        None
    };
    if chart.hovered_sample != next {
        let _ = chart.set_hovered_sample(next);
    }
}

fn apply_range(
    mut chart: Mut<EvaChart>,
    target: Entity,
    after: usize,
    changes: &mut MessageWriter<ChartRangeChanged>,
    commands: &mut Commands,
) {
    let before = chart.range_points;
    if before.unwrap_or(chart.labels.len()) != after && chart.set_range_points(Some(after)).is_ok()
    {
        commands
            .entity(target)
            .insert(UiAccessibleName(chart.accessible_name()));
        changes.write(ChartRangeChanged {
            target,
            before,
            after,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        EvaPlugin, EvaPreset, EvaTheme, EvaTone,
        charts::{ChartKind, ChartRangeOption, ChartSeries},
    };
    use bbui_core::{CorePlugin, UiModifiers, UiNode, UiRect};
    use bbui_layout::{LayoutPlugin, UiLayoutResult};
    use bbui_style::{StylePlugin, ThemeKind};
    use bbui_text::TextPlugin;
    use bbui_widgets::WidgetPlugin;

    fn chart() -> EvaChart {
        let mut chart = EvaChart::new(
            ChartKind::Line,
            EvaTheme::new(EvaPreset::Original, ThemeKind::Dark),
            (0..8).map(|index| index.to_string()).collect(),
            vec![ChartSeries::new("LINK", vec![50.0; 8], EvaTone::Live)],
        )
        .unwrap();
        chart.range_options = vec![
            ChartRangeOption::new("ALL", 8),
            ChartRangeOption::new("4", 4),
        ];
        chart
    }

    #[test]
    fn hover_changes_only_on_sample_edges() {
        let mut world = World::new();
        let entity = world.spawn(chart()).id();
        let rect = UiRect::new(0.0, 0.0, 360.0, 220.0);
        let layout = UiLayoutResult {
            window: Entity::PLACEHOLDER,
            rect,
            clip: None,
            z: 1,
            content_size: [360.0, 220.0],
            dpi_scale: 1.0,
        };
        update_hover(
            world.get_mut::<EvaChart>(entity).unwrap(),
            &layout,
            None,
            [43.0, 50.0],
        );
        assert_eq!(
            world.get::<EvaChart>(entity).unwrap().hovered_sample,
            Some(0)
        );
        world.clear_trackers();
        update_hover(
            world.get_mut::<EvaChart>(entity).unwrap(),
            &layout,
            None,
            [45.0, 51.0],
        );
        assert!(
            !world
                .entity(entity)
                .get_ref::<EvaChart>()
                .unwrap()
                .is_changed()
        );
        update_hover(
            world.get_mut::<EvaChart>(entity).unwrap(),
            &layout,
            None,
            [344.0, 51.0],
        );
        assert_eq!(
            world.get::<EvaChart>(entity).unwrap().hovered_sample,
            Some(7)
        );
    }

    #[test]
    fn range_controls_route_pointer_and_keyboard_as_package_messages() {
        let mut app = App::new();
        app.add_plugins((
            CorePlugin,
            StylePlugin,
            LayoutPlugin,
            TextPlugin,
            WidgetPlugin,
            EvaPlugin,
        ));
        let window = app.world_mut().spawn_empty().id();
        let target = app
            .world_mut()
            .spawn((
                UiNode,
                chart(),
                UiLayoutResult {
                    window,
                    rect: UiRect::new(0.0, 0.0, 360.0, 220.0),
                    clip: None,
                    z: 1,
                    content_size: [360.0, 220.0],
                    dpi_scale: 1.0,
                },
            ))
            .id();
        app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![
            UiRoutedEvent::PointerMoved {
                window,
                target,
                position: [43.0, 50.0],
                delta: [0.0, 0.0],
                dragging: false,
            },
            UiRoutedEvent::Click {
                window,
                target,
                button: UiPointerButton::Primary,
                click_count: 1,
                position: [320.0, 12.0],
            },
        ];
        app.world_mut()
            .run_system_cached(process_chart_input)
            .unwrap();
        assert_eq!(
            app.world().get::<EvaChart>(target).unwrap().range_points,
            Some(4)
        );
        assert!(
            app.world()
                .resource::<Messages<ChartRangeChanged>>()
                .iter_current_update_messages()
                .any(|change| change.target == target
                    && change.before.is_none()
                    && change.after == 4)
        );
        app.world_mut().resource_mut::<UiRoutedEvents>().events = vec![UiRoutedEvent::Key {
            window,
            target,
            key: UiKeyCode::Home,
            pressed: true,
            repeat: false,
            modifiers: UiModifiers::default(),
        }];
        app.world_mut()
            .run_system_cached(process_chart_input)
            .unwrap();
        assert_eq!(
            app.world().get::<EvaChart>(target).unwrap().range_points,
            Some(8)
        );
        assert!(
            app.world()
                .get::<UiAccessibleName>(target)
                .is_some_and(|name| name.0.contains("last 8 points"))
        );
    }
}
