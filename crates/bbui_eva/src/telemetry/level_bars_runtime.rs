//! Bound entity handles for frequent Level Bars readings without rebuilding the view tree.

use super::*;
use bbui_core::{UiAccessibleName, UiChildren, UiKey};
use bbui_text::TextDocument;
use bevy_ecs::{entity::Entity, world::World};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelBarsUpdateError {
    InvalidConfiguration(LevelBarsError),
    InvalidIndex,
    InvalidValue,
    StaleMount,
}

#[derive(Debug, Clone)]
struct BoundColumn {
    key: String,
    entity: Entity,
    label: Option<(String, Entity)>,
    value: f32,
    max: f32,
    tone: Option<EvaTone>,
    color: Option<Rgba>,
}

/// A host-owned fast path for changing readings on a mounted Level Bars view.
/// Rebind after changing its columns, appearance, or options through reconciliation.
#[derive(Debug, Clone)]
pub struct LevelBarsHandle {
    cells: Entity,
    columns: Vec<BoundColumn>,
    resolution: LevelBarResolution,
    show_values: bool,
}

fn painted_cells(node: &WidgetNode) -> Option<LevelBarsPaint> {
    node.component::<LevelBarsPaint>()
        .cloned()
        .or_else(|| node.children.iter().find_map(painted_cells))
}

impl LevelBarsHandle {
    /// Resolve stable keyed entities once after mounting `level_bars_with` or `level_bars`.
    pub fn bind(
        world: &World,
        root: Entity,
        columns: &[LevelBarColumn],
        options: &LevelBarsOptions,
        theme: &EvaTheme,
        visuals: &EvaVisuals,
    ) -> Result<Self, LevelBarsUpdateError> {
        let expected = level_bars_with(theme, columns, options, visuals)
            .map_err(LevelBarsUpdateError::InvalidConfiguration)?;
        let expected_paint = painted_cells(&expected).ok_or(LevelBarsUpdateError::StaleMount)?;
        let mut keyed = HashMap::new();
        let mut pending = vec![root];
        while let Some(entity) = pending.pop() {
            if world.get_entity(entity).is_err() {
                return Err(LevelBarsUpdateError::StaleMount);
            }
            if let Some(key) = world.get::<UiKey>(entity) {
                keyed.insert(key.0.as_str(), entity);
            }
            if let Some(children) = world.get::<UiChildren>(entity) {
                pending.extend(children.0.iter().copied());
            }
        }
        let cells = keyed
            .get("level-cells")
            .copied()
            .ok_or(LevelBarsUpdateError::StaleMount)?;
        let paint = world
            .get::<LevelBarsPaint>(cells)
            .ok_or(LevelBarsUpdateError::StaleMount)?;
        if *paint != expected_paint {
            return Err(LevelBarsUpdateError::StaleMount);
        }
        let resolution = LevelBarResolution::new(theme, options, visuals);
        let show_labels = options.labels && columns.iter().any(|column| column.label.is_some());
        let mut bound = Vec::with_capacity(columns.len());
        for column in columns {
            let key = format!("{}:value", column.id);
            let entity = keyed
                .get(key.as_str())
                .copied()
                .ok_or(LevelBarsUpdateError::StaleMount)?;
            let max = column.max.unwrap_or(options.max);
            let name = column
                .label
                .as_ref()
                .and_then(EvaContent::as_text)
                .unwrap_or(&column.id);
            let resolved =
                resolve_level_bar(&resolution, column.value, column.tone, column.color, max);
            let label = if show_labels && !matches!(column.label, Some(EvaContent::Node(_))) {
                let label_key = format!("{}:label", column.id);
                let label_entity = keyed
                    .get(label_key.as_str())
                    .copied()
                    .ok_or(LevelBarsUpdateError::StaleMount)?;
                if world.get::<LabelPaintColor>(label_entity)
                    != Some(&LabelPaintColor(level_bar_label_color(
                        &resolution,
                        resolved,
                    )))
                {
                    return Err(LevelBarsUpdateError::StaleMount);
                }
                Some((label_key, label_entity))
            } else {
                None
            };
            let value_text = level_meter_text(column.value, max, resolved.below_threshold);
            if world
                .get::<MeterValue>(entity)
                .is_none_or(|meter| meter.max != max || meter.value != column.value.clamp(0.0, max))
                || world
                    .get::<UiAccessibleName>(entity)
                    .is_none_or(|current| current.0 != name)
                || world
                    .get::<MeterValueText>(entity)
                    .is_none_or(|current| current.0 != value_text)
                || (options.show_values
                    && (world
                        .get::<TextDocument>(entity)
                        .is_none_or(|label| label.text() != format!("{:.0}", column.value))
                        || world.get::<LabelPaintColor>(entity)
                            != Some(&LabelPaintColor(resolved.color))))
            {
                return Err(LevelBarsUpdateError::StaleMount);
            }
            bound.push(BoundColumn {
                key,
                entity,
                label,
                value: column.value,
                max,
                tone: column.tone,
                color: column.color,
            });
        }
        Ok(Self {
            cells,
            columns: bound,
            resolution,
            show_values: options.show_values,
        })
    }

    /// Update one column's paint, numeric label, and AccessKit meter reading.
    /// Returns whether the reading changed. The host supplies its own clock.
    pub fn set_value(
        &mut self,
        world: &mut World,
        index: usize,
        value: f32,
    ) -> Result<bool, LevelBarsUpdateError> {
        let count = self.columns.len();
        let column = self
            .columns
            .get_mut(index)
            .ok_or(LevelBarsUpdateError::InvalidIndex)?;
        if !value.is_finite() {
            return Err(LevelBarsUpdateError::InvalidValue);
        }
        if world
            .get::<UiKey>(self.cells)
            .is_none_or(|key| key.0 != "level-cells")
            || world.get::<LevelBarsPaint>(self.cells).is_none_or(|paint| {
                paint.count != count
                    || paint.segments != self.resolution.segments
                    || paint.active.len() != count
                    || paint.colors.len() != count
                    || paint.states.len() != count
            })
            || world
                .get::<UiKey>(column.entity)
                .is_none_or(|key| key.0 != column.key)
            || world
                .get::<MeterValue>(column.entity)
                .is_none_or(|meter| meter.max != column.max)
            || world.get::<UiAccessibleName>(column.entity).is_none()
            || world.get::<MeterValueText>(column.entity).is_none()
            || (self.show_values
                && (world.get::<TextDocument>(column.entity).is_none()
                    || world.get::<LabelPaintColor>(column.entity).is_none()))
            || column.label.as_ref().is_some_and(|(key, entity)| {
                world
                    .get::<UiKey>(*entity)
                    .is_none_or(|mounted| mounted.0 != *key)
                    || world.get::<LabelPaintColor>(*entity).is_none()
            })
        {
            return Err(LevelBarsUpdateError::StaleMount);
        }
        if column.value == value {
            return Ok(false);
        }
        let resolved = resolve_level_bar(
            &self.resolution,
            value,
            column.tone,
            column.color,
            column.max,
        );
        let paint_changed = world
            .get::<LevelBarsPaint>(self.cells)
            .is_some_and(|paint| {
                paint.active[index] != resolved.active
                    || paint.colors[index] != resolved.color
                    || paint.states[index]
                        != LevelBarCellState::new(
                            resolved.gradient_allowed,
                            resolved.bad,
                            resolved.custom_color,
                        )
            });
        if paint_changed && let Some(mut paint) = world.get_mut::<LevelBarsPaint>(self.cells) {
            paint.active[index] = resolved.active;
            paint.colors[index] = resolved.color;
            paint.states[index] = LevelBarCellState::new(
                resolved.gradient_allowed,
                resolved.bad,
                resolved.custom_color,
            );
        }
        let meter_value = value.clamp(0.0, column.max);
        if world
            .get::<MeterValue>(column.entity)
            .is_some_and(|meter| meter.value != meter_value)
            && let Some(mut meter) = world.get_mut::<MeterValue>(column.entity)
        {
            meter.value = meter_value;
        }
        let value_text = level_meter_text(value, column.max, resolved.below_threshold);
        if let Some(mut text) = world.get_mut::<MeterValueText>(column.entity)
            && text.0 != value_text
        {
            text.0 = value_text;
        }
        if self.show_values {
            let displayed = format!("{value:.0}");
            if let Some(label) = world.get::<TextDocument>(column.entity)
                && label.text() != displayed
            {
                label.set_text(displayed);
            }
            if let Some(mut paint_color) = world.get_mut::<LabelPaintColor>(column.entity)
                && paint_color.0 != resolved.color
            {
                paint_color.0 = resolved.color;
            }
        }
        if let Some((_, entity)) = column.label
            && let Some(mut paint_color) = world.get_mut::<LabelPaintColor>(entity)
        {
            let color = level_bar_label_color(&self.resolution, resolved);
            if paint_color.0 != color {
                paint_color.0 = color;
            }
        }
        column.value = value;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_widgets::WidgetTree;

    #[test]
    fn direct_reading_updates_paint_without_style_work_and_accessible_meter() {
        let theme = EvaTheme::default();
        let visuals = EvaVisuals::default();
        let options = LevelBarsOptions {
            threshold: Some(55.0),
            show_values: true,
            ..Default::default()
        };
        let mut columns = vec![
            LevelBarColumn {
                id: "a".into(),
                label: Some("ALPHA".into()),
                value: 34.0,
                max: None,
                tone: None,
                color: None,
            },
            LevelBarColumn {
                id: "b".into(),
                label: Some("BETA".into()),
                value: 86.0,
                max: Some(200.0),
                tone: None,
                color: None,
            },
        ];
        let mut world = World::new();
        let node = level_bars_with(&theme, &columns, &options, &visuals).expect("valid bars");
        let root = WidgetTree::new(node)
            .spawn(&mut world, None)
            .expect("mounted bars");
        let wrong_options = LevelBarsOptions {
            threshold: Some(45.0),
            ..options.clone()
        };
        assert!(matches!(
            LevelBarsHandle::bind(&world, root, &columns, &wrong_options, &theme, &visuals),
            Err(LevelBarsUpdateError::StaleMount)
        ));
        let mut wrong_columns = columns.clone();
        wrong_columns[0].value = 35.0;
        assert!(matches!(
            LevelBarsHandle::bind(&world, root, &wrong_columns, &options, &theme, &visuals),
            Err(LevelBarsUpdateError::StaleMount)
        ));
        let mut handle = LevelBarsHandle::bind(&world, root, &columns, &options, &theme, &visuals)
            .expect("bound bars");
        let first = handle.columns[0].entity;
        let second = handle.columns[1].entity;
        let second_before = world.get::<MeterValue>(second).copied();
        world.clear_trackers();
        assert_eq!(handle.set_value(&mut world, 0, 70.0), Ok(true));
        assert!(
            !bevy_ecs::change_detection::DetectChanges::is_changed(
                &world.entity(first).get_ref::<UiInlineStyle>().unwrap()
            ),
            "reading color must not invalidate style resolution"
        );
        assert_eq!(handle.set_value(&mut world, 0, 70.0), Ok(false));
        assert_eq!(
            world.get::<MeterValue>(first).map(|meter| meter.value),
            Some(70.0)
        );
        assert_eq!(world.get::<MeterValue>(second).copied(), second_before);
        assert_eq!(
            world
                .get::<TextDocument>(first)
                .map(TextDocument::text)
                .as_deref(),
            Some("70")
        );
        assert_eq!(
            world
                .get::<UiAccessibleName>(first)
                .map(|name| name.0.as_str()),
            Some("ALPHA")
        );
        assert_eq!(
            world
                .get::<MeterValueText>(first)
                .map(|text| text.0.as_str()),
            Some("70%")
        );
        assert_eq!(
            world.get::<LabelPaintColor>(first),
            Some(&LabelPaintColor(theme.palette.nominal))
        );
        columns[0].value = 70.0;
        let expected = level_bars_with(&theme, &columns, &options, &visuals).expect("valid bars");
        let expected_paint = expected
            .children
            .iter()
            .find_map(|child| child.component::<LevelBarsPaint>().cloned())
            .expect("painted cells");
        assert_eq!(
            world.get::<LevelBarsPaint>(handle.cells),
            Some(&expected_paint)
        );
        assert_eq!(
            handle.set_value(&mut world, 0, f32::NAN),
            Err(LevelBarsUpdateError::InvalidValue)
        );
        assert_eq!(
            handle.set_value(&mut world, 2, 30.0),
            Err(LevelBarsUpdateError::InvalidIndex)
        );
        assert_eq!(
            world.get::<MeterValue>(first).map(|meter| meter.value),
            Some(70.0)
        );
        world.despawn(handle.cells);
        assert_eq!(
            handle.set_value(&mut world, 0, 40.0),
            Err(LevelBarsUpdateError::StaleMount)
        );
        assert_eq!(
            world.get::<MeterValue>(first).map(|meter| meter.value),
            Some(70.0)
        );
    }

    #[test]
    fn bare_variant_updates_meter_and_custom_tone_without_value_label() {
        let theme = EvaTheme::default();
        let visuals = EvaVisuals {
            gradient: vec![theme.palette.live, theme.palette.secondary],
            ..Default::default()
        };
        let options = LevelBarsOptions::default();
        let mut columns = vec![LevelBarColumn {
            id: "signal".into(),
            label: None,
            value: 40.0,
            max: Some(200.0),
            tone: Some(EvaTone::Secondary),
            color: None,
        }];
        let mut world = World::new();
        let root = WidgetTree::new(
            level_bars_with(&theme, &columns, &options, &visuals).expect("valid bars"),
        )
        .spawn(&mut world, None)
        .expect("mounted bars");
        let mut handle = LevelBarsHandle::bind(&world, root, &columns, &options, &theme, &visuals)
            .expect("bound bars");
        let value_entity = handle.columns[0].entity;
        assert!(world.get::<TextDocument>(value_entity).is_none());
        assert_eq!(handle.set_value(&mut world, 0, 150.0), Ok(true));
        assert_eq!(
            world
                .get::<MeterValue>(value_entity)
                .map(|meter| meter.value),
            Some(150.0)
        );
        assert_eq!(
            world
                .get::<UiAccessibleName>(value_entity)
                .map(|name| name.0.as_str()),
            Some("signal")
        );
        assert_eq!(
            world
                .get::<MeterValueText>(value_entity)
                .map(|text| text.0.as_str()),
            Some("75%")
        );
        columns[0].value = 150.0;
        let expected = level_bars_with(&theme, &columns, &options, &visuals).expect("valid bars");
        assert_eq!(
            world.get::<LevelBarsPaint>(handle.cells),
            painted_cells(&expected).as_ref()
        );
    }

    #[test]
    fn modern_bound_reading_switches_source_alert_cells_at_threshold() {
        let theme = EvaTheme::new(
            super::super::super::EvaPreset::Modern,
            bbui_style::ThemeKind::Dark,
        );
        let visuals = EvaVisuals::default();
        let options = LevelBarsOptions {
            threshold: Some(55.0),
            ..Default::default()
        };
        let columns = vec![LevelBarColumn {
            id: "disk".into(),
            label: Some("DISK".into()),
            value: 20.0,
            max: None,
            tone: None,
            color: None,
        }];
        let mut world = World::new();
        let root = WidgetTree::new(level_bars_with(&theme, &columns, &options, &visuals).unwrap())
            .spawn(&mut world, None)
            .unwrap();
        let mut handle =
            LevelBarsHandle::bind(&world, root, &columns, &options, &theme, &visuals).unwrap();
        assert!(world.get::<LevelBarsPaint>(handle.cells).unwrap().states[0].bad());
        let label = handle.columns[0].label.as_ref().unwrap().1;
        let foreground = |world: &World| {
            world
                .get::<LabelPaintColor>(label)
                .map(|color| UiStyleValue::Color(color.0))
        };
        assert_eq!(
            foreground(&world),
            Some(UiStyleValue::Color(theme.palette.danger))
        );
        assert_eq!(handle.set_value(&mut world, 0, 80.0), Ok(true));
        let paint = world.get::<LevelBarsPaint>(handle.cells).unwrap();
        assert!(!paint.states[0].bad());
        assert_eq!(paint.colors[0], theme.palette.secondary);
        assert_eq!(
            foreground(&world),
            Some(UiStyleValue::Color(theme.palette.muted))
        );
        assert_eq!(
            world
                .get::<MeterValueText>(handle.columns[0].entity)
                .unwrap()
                .0,
            "80%"
        );
        assert_eq!(handle.set_value(&mut world, 0, 20.0), Ok(true));
        assert_eq!(
            foreground(&world),
            Some(UiStyleValue::Color(theme.palette.danger))
        );
        world.clear_trackers();
        assert_eq!(handle.set_value(&mut world, 0, 25.0), Ok(true));
        assert!(
            !bevy_ecs::change_detection::DetectChanges::is_changed(
                &world.entity(label).get_ref::<LabelPaintColor>().unwrap()
            ),
            "a same-tone reading must leave its label paint state unchanged"
        );
    }
}
