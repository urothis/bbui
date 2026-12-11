//! Retained, host-fed Evangelion chart models. A chart is one ECS widget and one
//! display-list fragment; its geometry is rebuilt only when its snapshot or
//! layout changes.

use super::{EvangelionTheme, EvangelionTone};
use crate::{WidgetNode, WidgetSpec};
use bbui_style::Rgba;
use bevy_ecs::prelude::Component;

pub const MAX_CHART_POINTS: usize = 256;
pub const MAX_CHART_SERIES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartKind {
    Line,
    Bar,
    Area,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartCurve {
    #[default]
    Natural,
    Linear,
    Step,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartSeries {
    pub label: String,
    pub values: Vec<f32>,
    pub tone: EvangelionTone,
    pub color: Option<Rgba>,
    pub gradient: Option<[Rgba; 2]>,
}

impl ChartSeries {
    pub fn new(label: impl Into<String>, values: Vec<f32>, tone: EvangelionTone) -> Self {
        Self {
            label: label.into(),
            values,
            tone,
            color: None,
            gradient: None,
        }
    }

    pub fn with_color(mut self, color: Rgba) -> Self {
        self.color = Some(color);
        self
    }

    pub fn with_gradient(mut self, colors: [Rgba; 2]) -> Self {
        self.gradient = Some(colors);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartError {
    Empty,
    TooManyPoints,
    TooManySeries,
    LengthMismatch,
    NonFiniteValue,
    NegativeSeriesValue,
    InvalidMaximum,
    InvalidExpansion,
}

/// Chart data and appearance stay with the host. Replacing one component
/// invalidates only that chart's retained fragment.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvangelionChart {
    pub kind: ChartKind,
    pub theme: EvangelionTheme,
    pub labels: Vec<String>,
    pub series: Vec<ChartSeries>,
    pub curve: ChartCurve,
    pub stacked: bool,
    pub expanded: bool,
    pub axes: bool,
    pub legend: bool,
    pub max: Option<f32>,
    pub limit: Option<f32>,
    pub warn: Option<f32>,
    pub alert: Option<f32>,
    pub highlight: Vec<usize>,
    pub range_points: Option<usize>,
}

impl EvangelionChart {
    pub fn new(
        kind: ChartKind,
        theme: EvangelionTheme,
        labels: Vec<String>,
        series: Vec<ChartSeries>,
    ) -> Result<Self, ChartError> {
        validate(kind, &labels, &series)?;
        Ok(Self {
            kind,
            theme,
            labels,
            series,
            curve: ChartCurve::Natural,
            stacked: false,
            expanded: false,
            axes: true,
            legend: true,
            max: None,
            limit: None,
            warn: None,
            alert: None,
            highlight: Vec::new(),
            range_points: None,
        })
    }

    pub fn set_values(&mut self, series_index: usize, values: Vec<f32>) -> Result<(), ChartError> {
        let Some(series) = self.series.get(series_index) else {
            return Err(ChartError::LengthMismatch);
        };
        if values.len() != self.labels.len() {
            return Err(ChartError::LengthMismatch);
        }
        if values.iter().any(|value| !value.is_finite()) {
            return Err(ChartError::NonFiniteValue);
        }
        if matches!(self.kind, ChartKind::Bar | ChartKind::Area)
            && values.iter().any(|value| *value < 0.0)
        {
            return Err(ChartError::NegativeSeriesValue);
        }
        if series.values != values {
            self.series[series_index].values = values;
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), ChartError> {
        validate(self.kind, &self.labels, &self.series)?;
        if self
            .max
            .is_some_and(|value| !value.is_finite() || value <= 0.0)
        {
            return Err(ChartError::InvalidMaximum);
        }
        if self.expanded && (self.kind != ChartKind::Area || !self.stacked) {
            return Err(ChartError::InvalidExpansion);
        }
        Ok(())
    }

    pub fn view(self) -> WidgetNode {
        let kind = match self.kind {
            ChartKind::Line => "Line",
            ChartKind::Bar => "Bar",
            ChartKind::Area => "Area",
        };
        let names = self
            .series
            .iter()
            .map(|series| series.label.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        WidgetNode::new(WidgetSpec::EvangelionChart { chart: self })
            .with_role("img")
            .with_accessible_name(format!("{kind} chart: {names}"))
    }

    pub(crate) fn visible_start(&self) -> usize {
        self.labels
            .len()
            .saturating_sub(self.range_points.unwrap_or(self.labels.len()).max(2))
    }

    pub(crate) fn y_max(&self, start: usize) -> f32 {
        if self.expanded {
            return 100.0;
        }
        if let Some(max) = self.max.filter(|max| max.is_finite() && *max > 0.0) {
            return max;
        }
        let observed = if matches!(self.kind, ChartKind::Bar | ChartKind::Area) && self.stacked {
            (start..self.labels.len())
                .map(|index| {
                    self.series
                        .iter()
                        .map(|series| series.values[index])
                        .sum::<f32>()
                })
                .fold(0.0_f32, f32::max)
        } else {
            self.series
                .iter()
                .flat_map(|series| series.values[start..].iter().copied())
                .fold(0.0_f32, f32::max)
        };
        let threshold = self
            .limit
            .unwrap_or(0.0)
            .max(self.warn.unwrap_or(0.0))
            .max(self.alert.unwrap_or(0.0));
        (observed.max(threshold) * 1.1).max(1.0)
    }
}

fn validate(kind: ChartKind, labels: &[String], series: &[ChartSeries]) -> Result<(), ChartError> {
    if labels.len() < 2 || series.is_empty() {
        return Err(ChartError::Empty);
    }
    if labels.len() > MAX_CHART_POINTS {
        return Err(ChartError::TooManyPoints);
    }
    if series.len() > MAX_CHART_SERIES {
        return Err(ChartError::TooManySeries);
    }
    for item in series {
        if item.values.len() != labels.len() {
            return Err(ChartError::LengthMismatch);
        }
        if item.values.iter().any(|value| !value.is_finite()) {
            return Err(ChartError::NonFiniteValue);
        }
        if matches!(kind, ChartKind::Bar | ChartKind::Area)
            && item.values.iter().any(|value| *value < 0.0)
        {
            return Err(ChartError::NegativeSeriesValue);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_style::ThemeKind;

    #[test]
    fn chart_rejects_unbounded_or_invalid_snapshots() {
        let theme = EvangelionTheme::new(super::super::EvangelionPreset::Original, ThemeKind::Dark);
        let labels = vec!["0".into(), "1".into()];
        assert_eq!(
            EvangelionChart::new(
                ChartKind::Bar,
                theme.clone(),
                labels.clone(),
                vec![ChartSeries::new("A", vec![1.0, -1.0], EvangelionTone::Live)]
            )
            .unwrap_err(),
            ChartError::NegativeSeriesValue
        );
        assert_eq!(
            EvangelionChart::new(
                ChartKind::Line,
                theme,
                vec![String::new(); MAX_CHART_POINTS + 1],
                vec![ChartSeries::new(
                    "A",
                    vec![0.0; MAX_CHART_POINTS + 1],
                    EvangelionTone::Live
                )]
            )
            .unwrap_err(),
            ChartError::TooManyPoints
        );
    }

    #[test]
    fn area_expansion_requires_stacking_and_uses_percent_axis() {
        let theme = EvangelionTheme::new(super::super::EvangelionPreset::Original, ThemeKind::Dark);
        let labels = vec!["A".into(), "B".into()];
        let series = vec![
            ChartSeries::new("EXTERNAL", vec![20.0, 40.0], EvangelionTone::Secondary),
            ChartSeries::new("INTERNAL", vec![30.0, 10.0], EvangelionTone::Live),
        ];
        let mut chart =
            EvangelionChart::new(ChartKind::Area, theme, labels, series).expect("valid area chart");
        chart.expanded = true;
        assert_eq!(chart.validate(), Err(ChartError::InvalidExpansion));
        chart.stacked = true;
        assert_eq!(chart.validate(), Ok(()));
        assert_eq!(chart.y_max(0), 100.0);
        assert_eq!(
            chart.set_values(0, vec![20.0, -1.0]),
            Err(ChartError::NegativeSeriesValue)
        );
        assert_eq!(chart.series[0].values, vec![20.0, 40.0]);
    }
}
