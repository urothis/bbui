//! Retained, host-fed Evangelion chart models. A chart is one ECS widget and one
//! display-list fragment; its geometry is rebuilt only when its snapshot or
//! layout changes.

use super::{EvangelionTheme, EvangelionTone};
use crate::{WidgetNode, WidgetSpec};
use bbui_style::Rgba;
use bevy_ecs::prelude::Component;

pub const MAX_CHART_POINTS: usize = 256;
pub const MAX_CHART_SERIES: usize = 4;
pub const MAX_CHART_RANGES: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartRangeOption {
    pub label: String,
    pub points: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartStatusLine {
    pub label: String,
    pub value: String,
    pub tone: EvangelionTone,
}

impl ChartStatusLine {
    pub fn new(label: impl Into<String>, value: impl Into<String>, tone: EvangelionTone) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            tone,
        }
    }
}

impl ChartRangeOption {
    pub fn new(label: impl Into<String>, points: usize) -> Self {
        Self {
            label: label.into(),
            points,
        }
    }
}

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
    InvalidHover,
    InvalidRange,
    InvalidAnnotations,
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
    pub range_options: Vec<ChartRangeOption>,
    pub dots: bool,
    pub alarm_labels: Vec<String>,
    pub status: Vec<ChartStatusLine>,
    /// Absolute sample index under the pointer, or a host-selected sample.
    pub hovered_sample: Option<usize>,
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
            range_options: Vec::new(),
            dots: false,
            alarm_labels: if kind == ChartKind::Line {
                vec!["NEAR LIMIT".into(), "DANGER".into()]
            } else {
                Vec::new()
            },
            status: Vec::new(),
            hovered_sample: None,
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
        if self
            .hovered_sample
            .is_some_and(|index| index >= self.labels.len())
        {
            return Err(ChartError::InvalidHover);
        }
        if self.range_options.len() > MAX_CHART_RANGES
            || self.range_options.iter().any(|option| {
                option.points < 2
                    || option.points > self.labels.len()
                    || option.label.is_empty()
                    || option.label.chars().count() > 8
            })
            || self
                .range_points
                .is_some_and(|points| points < 2 || points > self.labels.len())
        {
            return Err(ChartError::InvalidRange);
        }
        if self.alarm_labels.len() > 2
            || self
                .alarm_labels
                .iter()
                .any(|label| label.is_empty() || label.chars().count() > 16)
            || self.status.len() > 2
            || self.status.iter().any(|line| {
                line.label.is_empty()
                    || line.label.chars().count() > 12
                    || line.value.is_empty()
                    || line.value.chars().count() > 18
            })
        {
            return Err(ChartError::InvalidAnnotations);
        }
        Ok(())
    }

    pub fn set_range_points(&mut self, points: Option<usize>) -> Result<(), ChartError> {
        if points.is_some_and(|value| value < 2 || value > self.labels.len()) {
            return Err(ChartError::InvalidRange);
        }
        self.range_points = points;
        if self
            .hovered_sample
            .is_some_and(|sample| sample < self.visible_start())
        {
            self.hovered_sample = None;
        }
        Ok(())
    }

    pub(crate) fn range_button_bounds(
        &self,
        origin: [f32; 2],
        size: [f32; 2],
        index: usize,
    ) -> [f32; 4] {
        let gap = 3.0;
        let count = self.range_options.len().max(1) as f32;
        let desired_width = self
            .range_options
            .iter()
            .map(|option| option.label.chars().count() as f32 * 8.0 + 10.0)
            .fold(43.0_f32, f32::max);
        let available_width = ((size[0] - 16.0 - gap * (count - 1.0)) / count).max(12.0);
        let width = desired_width.min(available_width);
        let all_width = self.range_options.len() as f32 * (width + gap) - gap;
        [
            origin[0] + size[0] - all_width - 8.0 + index as f32 * (width + gap),
            origin[1] + 5.0,
            width,
            17.0,
        ]
    }

    pub fn set_hovered_sample(&mut self, sample: Option<usize>) -> Result<(), ChartError> {
        if sample.is_some_and(|index| index >= self.labels.len()) {
            return Err(ChartError::InvalidHover);
        }
        self.hovered_sample = sample;
        Ok(())
    }

    pub(crate) fn plot_bounds(&self, origin: [f32; 2], size: [f32; 2]) -> [f32; 4] {
        let header_height = if self.range_options.is_empty() {
            16.0
        } else {
            29.0
        } + self.status.len() as f32 * 15.0;
        [
            origin[0] + if self.axes { 42.0 } else { 14.0 },
            origin[1] + header_height,
            (size[0] - if self.axes { 56.0 } else { 28.0 }).max(1.0),
            (size[1] - if self.legend { 68.0 } else { 46.0 } - (header_height - 16.0)).max(1.0),
        ]
    }

    pub fn accessible_name(&self) -> String {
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
        if self.range_options.is_empty() {
            format!("{kind} chart: {names}")
        } else {
            format!(
                "{kind} chart: {names}; showing last {} points. Use left or right arrow to change range",
                self.range_points.unwrap_or(self.labels.len())
            )
        }
    }

    pub fn view(self) -> WidgetNode {
        let has_range_controls = !self.range_options.is_empty();
        let name = self.accessible_name();
        WidgetNode::new(WidgetSpec::EvangelionChart {
            chart: Box::new(self),
        })
        .with_role(if has_range_controls { "group" } else { "img" })
        .with_accessible_name(name)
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

    #[test]
    fn range_options_are_bounded_and_hide_stale_hover() {
        let theme = EvangelionTheme::new(super::super::EvangelionPreset::Original, ThemeKind::Dark);
        let mut chart = EvangelionChart::new(
            ChartKind::Line,
            theme,
            (0..8).map(|index| index.to_string()).collect(),
            vec![ChartSeries::new(
                "LINK",
                vec![50.0; 8],
                EvangelionTone::Live,
            )],
        )
        .expect("valid chart");
        chart.range_options = vec![
            ChartRangeOption::new("ALL", 8),
            ChartRangeOption::new("4", 4),
        ];
        assert_eq!(chart.validate(), Ok(()));
        let [x, _, width, _] = chart.range_button_bounds([0.0, 0.0], [120.0, 220.0], 1);
        assert!(x >= 0.0 && x + width <= 120.0);
        chart.set_hovered_sample(Some(1)).expect("valid hover");
        chart.set_range_points(Some(4)).expect("valid range");
        assert_eq!(chart.visible_start(), 4);
        assert_eq!(chart.hovered_sample, None);
        assert_eq!(
            chart.set_range_points(Some(1)),
            Err(ChartError::InvalidRange)
        );
        assert_eq!(chart.range_points, Some(4));
        chart.range_options.push(ChartRangeOption::new("BAD", 9));
        assert_eq!(chart.validate(), Err(ChartError::InvalidRange));
    }

    #[test]
    fn line_annotations_are_bounded() {
        let theme = EvangelionTheme::new(super::super::EvangelionPreset::Original, ThemeKind::Dark);
        let mut chart = EvangelionChart::new(
            ChartKind::Line,
            theme,
            vec!["A".into(), "B".into()],
            vec![ChartSeries::new(
                "LINK",
                vec![50.0, 75.0],
                EvangelionTone::Live,
            )],
        )
        .expect("valid chart");
        chart.dots = true;
        chart.status = vec![ChartStatusLine::new(
            "UNIT",
            "KESTREL-04",
            EvangelionTone::Neutral,
        )];
        assert_eq!(chart.validate(), Ok(()));
        chart.alarm_labels.push("THIRD ALARM".into());
        assert_eq!(chart.validate(), Err(ChartError::InvalidAnnotations));
    }
}
