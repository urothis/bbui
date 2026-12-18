//! Retained, host-fed Eva chart models. A chart is one ECS widget and one
//! display-list fragment; its geometry is rebuilt only when its snapshot or
//! layout changes.

use super::{EvaPreset, EvaTheme, EvaTone};
use bbui_core::{UiFocusable, UiTabIndex};
use bbui_layout::{UiLayoutNode, UiLength};
use bbui_style::Rgba;
use bbui_widgets::{WidgetDefinition, WidgetNode};
use bevy_ecs::prelude::Component;
use bevy_ecs::prelude::{Entity, World};
use std::{fmt, sync::Arc};

/// Host-supplied Y formatter, sampled only when a retained chart fragment is
/// rebuilt. Reuse the same instance for unchanged chart snapshots.
#[derive(Clone)]
pub struct ChartValueFormatter(Arc<dyn Fn(f32) -> String + Send + Sync>);

impl ChartValueFormatter {
    pub fn new(format: impl Fn(f32) -> String + Send + Sync + 'static) -> Self {
        Self(Arc::new(format))
    }

    fn format(&self, value: f32) -> String {
        (self.0)(value)
    }
}

impl fmt::Debug for ChartValueFormatter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ChartValueFormatter(..)")
    }
}

impl PartialEq for ChartValueFormatter {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

pub const MAX_CHART_POINTS: usize = 256;
pub const MAX_CHART_SERIES: usize = 4;
pub const MAX_CHART_RANGES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct OriginalChartHeader {
    pub height: f32,
    pub description_top: f32,
    pub status_top: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartRangeOption {
    pub label: String,
    pub points: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartStatusLine {
    pub label: String,
    pub value: String,
    pub tone: EvaTone,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChartAnnotations {
    pub title: Option<String>,
    pub title_jp: Option<String>,
    pub description: Option<String>,
    pub footer: Option<String>,
    pub footer_note: Option<String>,
    /// Source Bar Chart tags under the plot.
    pub tags: Vec<String>,
}

impl ChartStatusLine {
    pub fn new(label: impl Into<String>, value: impl Into<String>, tone: EvaTone) -> Self {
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BarSpikePhase {
    Rest,
    Rising { elapsed_ms: f32 },
    Live { tick: u32 },
}

impl BarSpikePhase {
    /// Sample the published left-to-right rise, strike, and live-jitter clock.
    /// The host supplies elapsed time only while the spike is active.
    pub fn sample_source(elapsed_ms: f32, columns: usize, reduced_motion: bool) -> Self {
        if columns == 0 || !elapsed_ms.is_finite() || elapsed_ms < 0.0 {
            return Self::Rest;
        }
        if reduced_motion {
            return Self::Live { tick: 0 };
        }
        let stagger_ms = (150.0 / columns.saturating_sub(1).max(1) as f32).min(26.0);
        let live_start_ms = (columns - 1) as f32 * stagger_ms + 150.0 + 40.0;
        if elapsed_ms < live_start_ms {
            Self::Rising { elapsed_ms }
        } else {
            Self::Live {
                tick: ((elapsed_ms - live_start_ms) / 83.0) as u32,
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarSpike {
    pub scale: f32,
    pub phase: BarSpikePhase,
}

impl BarSpike {
    pub fn resting() -> Self {
        Self {
            scale: 2.8,
            phase: BarSpikePhase::Rest,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartSeries {
    pub label: String,
    pub values: Vec<f32>,
    pub tone: EvaTone,
    pub color: Option<Rgba>,
    pub gradient: Option<[Rgba; 2]>,
}

impl ChartSeries {
    pub fn new(label: impl Into<String>, values: Vec<f32>, tone: EvaTone) -> Self {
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
    InvalidSpike,
}

/// Chart data and appearance stay with the host. Replacing one component
/// invalidates only that chart's retained fragment.
#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvaChart {
    pub kind: ChartKind,
    pub theme: EvaTheme,
    pub labels: Vec<String>,
    pub series: Vec<ChartSeries>,
    pub curve: ChartCurve,
    pub stacked: bool,
    pub expanded: bool,
    pub axes: bool,
    pub legend: bool,
    /// Optional source-style `formatY` callback for axis ticks and hover values.
    pub y_formatter: Option<ChartValueFormatter>,
    /// Major Y divisions; Line defaults to the source's six.
    pub ticks: usize,
    pub max: Option<f32>,
    pub limit: Option<f32>,
    pub warn: Option<f32>,
    pub alert: Option<f32>,
    pub highlight: Vec<usize>,
    pub range_points: Option<usize>,
    pub range_options: Vec<ChartRangeOption>,
    pub dots: bool,
    pub alarm_labels: Vec<String>,
    /// Host-sampled visibility for the Original alarm plates. Settled charts
    /// require no clock or paint work; hosts advance this only while tripped.
    pub alarm_visible: bool,
    pub status: Vec<ChartStatusLine>,
    pub annotations: ChartAnnotations,
    /// Host-sampled source Bar spike; settled charts schedule no clock.
    pub spike: Option<BarSpike>,
    /// Absolute sample index under the pointer, or a host-selected sample.
    pub hovered_sample: Option<usize>,
}

impl EvaChart {
    /// Sample the source's one-second Original alarm blink from a host clock.
    /// Returns whether the retained chart needs publishing. Reduced-motion
    /// views keep the warning visible rather than blinking it.
    pub fn set_alarm_time_millis(&mut self, elapsed_millis: u64, reduced_motion: bool) -> bool {
        if self.kind != ChartKind::Line
            || self.theme.preset != crate::EvaPreset::Original
            || self.limit.is_none()
            || self.alarm_labels.is_empty()
        {
            return false;
        }
        let visible = reduced_motion || (elapsed_millis / 500).is_multiple_of(2);
        if self.alarm_visible == visible {
            return false;
        }
        let Some(limit) = self.limit else {
            return false;
        };
        let start = self.visible_start();
        if !self
            .series
            .iter()
            .any(|series| series.values[start..].iter().any(|value| *value >= limit))
        {
            return false;
        }
        self.alarm_visible = visible;
        true
    }

    pub fn new(
        kind: ChartKind,
        theme: EvaTheme,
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
            stacked: kind == ChartKind::Bar,
            expanded: false,
            axes: kind == ChartKind::Line,
            legend: false,
            y_formatter: None,
            ticks: if kind == ChartKind::Line { 6 } else { 4 },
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
            alarm_visible: true,
            status: Vec::new(),
            annotations: ChartAnnotations::default(),
            spike: None,
            hovered_sample: None,
        })
    }

    pub fn with_y_formatter(mut self, formatter: ChartValueFormatter) -> Self {
        self.y_formatter = Some(formatter);
        self
    }

    /// The published defaults use compact thousands. Expanded Area values
    /// are percentages and bypass the formatter, matching the source.
    pub fn formatted_y(&self, value: f32) -> String {
        if self.kind == ChartKind::Area && self.expanded {
            return format!("{:.0}%", value.round());
        }
        if let Some(formatter) = &self.y_formatter {
            return formatter.format(value);
        }
        if value.abs() >= 1_000.0 {
            format!("{:.1}k", (value / 100.0).round() / 10.0)
        } else if self.kind == ChartKind::Line && value.fract() != 0.0 {
            format!("{:.1}", (value * 10.0).round() / 10.0)
        } else {
            format!("{:.0}", value.round())
        }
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
        if !(2..=12).contains(&self.ticks) {
            return Err(ChartError::InvalidAnnotations);
        }
        if self.spike.is_some_and(|spike| {
            self.kind != ChartKind::Bar
                || !spike.scale.is_finite()
                || !(1.2..=8.0).contains(&spike.scale)
                || matches!(spike.phase, BarSpikePhase::Rising { elapsed_ms } if !elapsed_ms.is_finite() || elapsed_ms < 0.0)
        }) {
            return Err(ChartError::InvalidSpike);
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
            || self
                .annotations
                .title
                .as_ref()
                .is_some_and(|text| text.chars().count() > 64)
            || self
                .annotations
                .title_jp
                .as_ref()
                .is_some_and(|text| text.chars().count() > 20)
            || self
                .annotations
                .description
                .as_ref()
                .is_some_and(|text| text.chars().count() > 100)
            || self
                .annotations
                .footer
                .as_ref()
                .is_some_and(|text| text.chars().count() > 100)
            || self
                .annotations
                .footer_note
                .as_ref()
                .is_some_and(|text| text.chars().count() > 100)
            || self.annotations.tags.len() > 6
            || self
                .annotations
                .tags
                .iter()
                .any(|tag| tag.is_empty() || tag.chars().count() > 24)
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

    pub fn range_button_bounds(&self, origin: [f32; 2], size: [f32; 2], index: usize) -> [f32; 4] {
        self.range_button_bounds_with_widths(origin, size, index, None)
    }

    pub(crate) fn range_button_bounds_with_widths(
        &self,
        origin: [f32; 2],
        size: [f32; 2],
        index: usize,
        measured_widths: Option<&[f32]>,
    ) -> [f32; 4] {
        let gap = 3.0;
        let count = self.range_options.len().max(1) as f32;
        let desired_width = measured_widths
            .filter(|widths| widths.len() == self.range_options.len())
            .map(|widths| widths.iter().copied().fold(33.0_f32, f32::max) + 10.0)
            .unwrap_or_else(|| {
                self.range_options
                    .iter()
                    .map(|option| option.label.chars().count() as f32 * 8.0 + 10.0)
                    .fold(43.0_f32, f32::max)
            });
        let available_width = ((size[0] - 16.0 - gap * (count - 1.0)) / count).max(12.0);
        let width = desired_width.min(available_width);
        let all_width = self.range_options.len() as f32 * (width + gap) - gap;
        [
            origin[0] + size[0] - all_width - 8.0 + index as f32 * (width + gap),
            origin[1] + 5.0,
            width,
            25.0,
        ]
    }

    pub fn set_hovered_sample(&mut self, sample: Option<usize>) -> Result<(), ChartError> {
        if sample.is_some_and(|index| index >= self.labels.len()) {
            return Err(ChartError::InvalidHover);
        }
        self.hovered_sample = sample;
        Ok(())
    }

    pub fn plot_bounds(&self, origin: [f32; 2], size: [f32; 2]) -> [f32; 4] {
        self.plot_bounds_with_original_header(origin, size, self.original_plate_header(size[0]))
    }

    pub(crate) fn plot_bounds_with_original_header(
        &self,
        origin: [f32; 2],
        size: [f32; 2],
        original_header: Option<OriginalChartHeader>,
    ) -> [f32; 4] {
        let header_height = original_header.map_or_else(
            || {
                (if self.range_options.is_empty() {
                    16.0
                } else {
                    29.0
                }) + self.status.len() as f32 * 15.0
                    + if self.annotations.title.is_some() {
                        23.0
                    } else {
                        0.0
                    }
                    + if self.annotations.description.is_some() {
                        16.0
                    } else {
                        0.0
                    }
            },
            |layout| layout.height,
        );
        let footer_height = match (
            self.annotations.footer.is_some(),
            self.annotations.footer_note.is_some(),
        ) {
            (true, true) => 39.0,
            (true, false) | (false, true) => 23.0,
            (false, false) => 0.0,
        };
        let tags_height = if self.kind == ChartKind::Bar && !self.annotations.tags.is_empty() {
            19.0
        } else {
            0.0
        };
        [
            origin[0] + if self.axes { 42.0 } else { 14.0 },
            origin[1] + header_height,
            (size[0] - if self.axes { 56.0 } else { 28.0 }).max(1.0),
            (size[1]
                - if self.legend { 68.0 } else { 46.0 }
                - (header_height - 16.0)
                - footer_height
                - tags_height)
                .max(1.0),
        ]
    }

    /// Shared paint and pointer geometry for the Original Bar/Line header.
    pub(crate) fn original_plate_header(&self, width: f32) -> Option<OriginalChartHeader> {
        if self.theme.preset != EvaPreset::Original || self.kind == ChartKind::Area {
            return None;
        }
        let title_width = self.annotations.title.as_ref().map_or(0.0, |title| {
            title.chars().count() as f32 * 9.0
                + self
                    .annotations
                    .title_jp
                    .as_ref()
                    .map_or(0.0, |jp| jp.chars().count() as f32 * 13.0 + 10.0)
                + 24.0
        });
        let status_width = self
            .status
            .iter()
            .map(|status| {
                status.label.chars().count() as f32 * 6.0
                    + status.value.chars().count() as f32 * 8.0
                    + 27.0
            })
            .fold(0.0_f32, f32::max);
        self.original_plate_header_with_widths(width, title_width, status_width)
    }

    pub(crate) fn original_plate_header_with_widths(
        &self,
        width: f32,
        title_width: f32,
        status_width: f32,
    ) -> Option<OriginalChartHeader> {
        if self.theme.preset != EvaPreset::Original || self.kind == ChartKind::Area {
            return None;
        }
        let title_height = if self.annotations.title.is_some() {
            34.0
        } else {
            0.0
        };
        let description_height = if self.annotations.description.is_some() {
            22.0
        } else {
            0.0
        };
        let ranges_height = if self.range_options.is_empty() {
            0.0
        } else {
            24.0
        };
        let status_height = if self.status.is_empty() {
            0.0
        } else {
            self.status.len() as f32 * 26.0 + (self.status.len() - 1) as f32 * 6.0
        };
        let right_height = ranges_height
            + if ranges_height > 0.0 && status_height > 0.0 {
                6.0
            } else {
                0.0
            }
            + status_height;
        let title_block: f32 = title_height + description_height;
        let wrapped =
            title_width > 0.0 && status_width > 0.0 && title_width + status_width + 28.0 > width;
        let status_top = if wrapped {
            title_block.max(ranges_height) + 8.0
        } else {
            ranges_height + if ranges_height > 0.0 { 6.0 } else { 0.0 }
        };
        let content_height = if wrapped {
            status_top + status_height
        } else {
            title_block.max(right_height)
        };
        Some(OriginalChartHeader {
            height: 16.0 + content_height,
            description_top: title_height + 6.0,
            status_top,
        })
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
        let heading = self.annotations.title.as_deref().unwrap_or(kind);
        if self.range_options.is_empty() {
            format!("{heading} chart: {names}")
        } else {
            format!(
                "{heading} chart: {names}; showing last {} points. Use left or right arrow to change range",
                self.range_points.unwrap_or(self.labels.len())
            )
        }
    }

    pub fn view(self) -> WidgetNode {
        let has_range_controls = !self.range_options.is_empty();
        let name = self.accessible_name();
        WidgetNode::widget(self)
            .with_role(if has_range_controls { "group" } else { "img" })
            .with_accessible_name(name)
    }

    pub fn visible_start(&self) -> usize {
        self.labels
            .len()
            .saturating_sub(self.range_points.unwrap_or(self.labels.len()).max(2))
    }

    pub fn y_max(&self, start: usize) -> f32 {
        if self.expanded {
            return 100.0;
        }
        if let Some(spike) = self.spike {
            let total = (start..self.labels.len())
                .map(|index| {
                    self.series
                        .iter()
                        .map(|series| series.values[index])
                        .sum::<f32>()
                })
                .fold(0.0_f32, f32::max);
            return (total * spike.scale).max(1.0);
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
        let headroom = match self.kind {
            ChartKind::Area | ChartKind::Line => 1.05,
            ChartKind::Bar => 1.08,
        };
        nice_max((observed.max(threshold) * headroom).max(1.0))
    }
}

fn nice_max(value: f32) -> f32 {
    if value <= 0.0 {
        return 1.0;
    }
    let base = 10.0_f32.powf(value.log10().floor());
    let factor = value / base;
    let rounded = if factor <= 1.0 {
        1.0
    } else if factor <= 2.0 {
        2.0
    } else if factor <= 2.5 {
        2.5
    } else if factor <= 5.0 {
        5.0
    } else {
        10.0
    };
    rounded * base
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

impl WidgetDefinition for EvaChart {
    fn owns_paint() -> bool {
        true
    }

    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(360.0), UiLength::Px(240.0))
    }

    fn validate(&self) -> Result<(), String> {
        EvaChart::validate(self).map_err(|error| format!("{error:?}"))
    }

    fn insert(&self, world: &mut World, entity: Entity) {
        for face in [
            &self.theme.typography.action,
            &self.theme.typography.mincho,
            &self.theme.typography.mono,
            &self.theme.typography.wide,
        ] {
            bbui_text::register_ui_font_face_if_used(world, face);
        }
        world.entity_mut(entity).insert(self.clone());
        if self.range_options.is_empty() {
            world
                .entity_mut(entity)
                .remove::<(UiFocusable, UiTabIndex)>();
        } else {
            world
                .entity_mut(entity)
                .insert((UiFocusable, UiTabIndex(0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_style::ThemeKind;

    #[test]
    fn source_y_defaults_and_host_formatter_cover_ticks_and_hover_values() {
        let theme = EvaTheme::new(super::super::EvaPreset::Original, ThemeKind::Dark);
        let series = || {
            vec![ChartSeries::new(
                "SYNC",
                vec![500.0, 1_250.0],
                EvaTone::Live,
            )]
        };
        let labels = || vec!["0".into(), "1".into()];
        let area = EvaChart::new(ChartKind::Area, theme.clone(), labels(), series())
            .expect("valid area chart");
        assert_eq!(area.formatted_y(1_250.0), "1.3k");
        assert_eq!(area.formatted_y(12.6), "13");
        let line =
            EvaChart::new(ChartKind::Line, theme, labels(), series()).expect("valid line chart");
        assert_eq!(line.formatted_y(12.6), "12.6");
        let formatter = ChartValueFormatter::new(|value| format!("{value:.2} V"));
        let custom = line.with_y_formatter(formatter.clone());
        assert_eq!(custom.formatted_y(12.6), "12.60 V");
        assert_eq!(custom.y_formatter, Some(formatter));
        let mut expanded = area;
        expanded.stacked = true;
        expanded.expanded = true;
        expanded.y_formatter = custom.y_formatter;
        assert_eq!(expanded.formatted_y(25.0), "25%");
    }

    #[test]
    fn chart_rejects_unbounded_or_invalid_snapshots() {
        let theme = EvaTheme::new(super::super::EvaPreset::Original, ThemeKind::Dark);
        let labels = vec!["0".into(), "1".into()];
        assert_eq!(
            EvaChart::new(
                ChartKind::Bar,
                theme.clone(),
                labels.clone(),
                vec![ChartSeries::new("A", vec![1.0, -1.0], EvaTone::Live)]
            )
            .unwrap_err(),
            ChartError::NegativeSeriesValue
        );
        assert_eq!(
            EvaChart::new(
                ChartKind::Line,
                theme,
                vec![String::new(); MAX_CHART_POINTS + 1],
                vec![ChartSeries::new(
                    "A",
                    vec![0.0; MAX_CHART_POINTS + 1],
                    EvaTone::Live
                )]
            )
            .unwrap_err(),
            ChartError::TooManyPoints
        );
    }

    #[test]
    fn area_expansion_requires_stacking_and_uses_percent_axis() {
        let theme = EvaTheme::new(super::super::EvaPreset::Original, ThemeKind::Dark);
        let labels = vec!["A".into(), "B".into()];
        let series = vec![
            ChartSeries::new("EXTERNAL", vec![20.0, 40.0], EvaTone::Secondary),
            ChartSeries::new("INTERNAL", vec![30.0, 10.0], EvaTone::Live),
        ];
        let mut chart =
            EvaChart::new(ChartKind::Area, theme, labels, series).expect("valid area chart");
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
        let theme = EvaTheme::new(super::super::EvaPreset::Original, ThemeKind::Dark);
        let mut chart = EvaChart::new(
            ChartKind::Line,
            theme,
            (0..8).map(|index| index.to_string()).collect(),
            vec![ChartSeries::new("LINK", vec![50.0; 8], EvaTone::Live)],
        )
        .expect("valid chart");
        chart.range_options = vec![
            ChartRangeOption::new("ALL", 8),
            ChartRangeOption::new("4", 4),
        ];
        assert_eq!(chart.validate(), Ok(()));
        let [x, y, width, height] = chart.range_button_bounds([0.0, 0.0], [120.0, 220.0], 1);
        assert!(x >= 0.0 && x + width <= 120.0);
        assert_eq!((y, height), (5.0, 25.0));
        let narrow = chart.range_button_bounds_with_widths(
            [0.0, 0.0],
            [220.0, 220.0],
            1,
            Some(&[19.0, 11.0]),
        );
        let wide = chart.range_button_bounds_with_widths(
            [0.0, 0.0],
            [220.0, 220.0],
            1,
            Some(&[65.0, 11.0]),
        );
        assert!(wide[2] > narrow[2]);
        assert_eq!(wide[0] + wide[2], narrow[0] + narrow[2]);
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
        let theme = EvaTheme::new(super::super::EvaPreset::Original, ThemeKind::Dark);
        let mut chart = EvaChart::new(
            ChartKind::Line,
            theme,
            vec!["A".into(), "B".into()],
            vec![ChartSeries::new("LINK", vec![50.0, 75.0], EvaTone::Live)],
        )
        .expect("valid chart");
        chart.dots = true;
        chart.status = vec![ChartStatusLine::new("UNIT", "KESTREL-04", EvaTone::Neutral)];
        assert_eq!(chart.validate(), Ok(()));
        chart.alarm_labels.push("THIRD ALARM".into());
        assert_eq!(chart.validate(), Err(ChartError::InvalidAnnotations));
    }

    #[test]
    fn original_alarm_blinks_only_on_phase_changes_and_respects_reduced_motion() {
        let theme = EvaTheme::new(super::super::EvaPreset::Original, ThemeKind::Dark);
        let mut chart = EvaChart::new(
            ChartKind::Line,
            theme,
            vec!["A".into(), "B".into()],
            vec![ChartSeries::new("LINK", vec![50.0, 75.0], EvaTone::Live)],
        )
        .unwrap();
        chart.limit = Some(70.0);
        assert!(!chart.set_alarm_time_millis(499, false));
        assert!(chart.set_alarm_time_millis(500, false));
        assert!(!chart.alarm_visible);
        assert!(!chart.set_alarm_time_millis(999, false));
        assert!(chart.set_alarm_time_millis(1000, false));
        assert!(chart.alarm_visible);
        assert!(chart.set_alarm_time_millis(1500, false));
        assert!(chart.set_alarm_time_millis(1500, true));
        assert!(chart.alarm_visible);
        chart.series[0].values = vec![10.0, 20.0];
        assert!(!chart.set_alarm_time_millis(1500, false));
        assert!(chart.alarm_visible);
        chart.theme.preset = crate::EvaPreset::Modern;
        chart.series[0].values[1] = 75.0;
        assert!(!chart.set_alarm_time_millis(1500, false));
    }

    #[test]
    fn source_chart_scale_rounding_and_bar_stacking_defaults() {
        assert_eq!(nice_max(1.0), 1.0);
        assert_eq!(nice_max(1.1), 2.0);
        assert_eq!(nice_max(2.1), 2.5);
        assert_eq!(nice_max(3.0), 5.0);
        assert_eq!(nice_max(8.0), 10.0);
        let theme = EvaTheme::new(super::super::EvaPreset::Original, ThemeKind::Dark);
        let chart = EvaChart::new(
            ChartKind::Bar,
            theme,
            vec!["A".into(), "B".into()],
            vec![
                ChartSeries::new("CORE", vec![40.0, 60.0], EvaTone::Live),
                ChartSeries::new("AUX", vec![20.0, 10.0], EvaTone::Secondary),
            ],
        )
        .unwrap();
        assert!(chart.stacked);
        assert_eq!(chart.y_max(0), 100.0);
    }

    #[test]
    fn source_annotations_reserve_plot_space_and_validate_bounds() {
        let theme = EvaTheme::new(super::super::EvaPreset::Original, ThemeKind::Dark);
        let mut chart = EvaChart::new(
            ChartKind::Bar,
            theme,
            vec!["A".into(), "B".into()],
            vec![ChartSeries::new("CORE", vec![40.0, 60.0], EvaTone::Live)],
        )
        .unwrap();
        let base = chart.plot_bounds([0.0, 0.0], [360.0, 260.0]);
        chart.annotations = ChartAnnotations {
            title: Some("ENERGY OUTPUT".into()),
            title_jp: Some("出力".into()),
            description: Some("SYSTEM LOAD".into()),
            footer: Some("TREND".into()),
            tags: vec!["CORE".into()],
            ..Default::default()
        };
        let annotated = chart.plot_bounds([0.0, 0.0], [360.0, 260.0]);
        assert!(annotated[1] > base[1]);
        assert!(annotated[3] < base[3]);
        assert!(chart.accessible_name().starts_with("ENERGY OUTPUT chart"));
        assert_eq!(chart.validate(), Ok(()));
        chart.annotations.tags.push("X".repeat(25));
        assert_eq!(chart.validate(), Err(ChartError::InvalidAnnotations));
    }

    #[test]
    fn original_header_status_wraps_below_title_at_narrow_width_with_shared_plot_bounds() {
        let theme = EvaTheme::new(super::super::EvaPreset::Original, ThemeKind::Dark);
        let mut chart = EvaChart::new(
            ChartKind::Line,
            theme,
            vec!["A".into(), "B".into()],
            vec![ChartSeries::new("LINK", vec![50.0, 75.0], EvaTone::Live)],
        )
        .unwrap();
        chart.annotations.title = Some("LINK MONITOR".into());
        chart.annotations.title_jp = Some("回線監視".into());
        chart.annotations.description = Some("CHANNEL TRACE".into());
        chart.status = vec![
            ChartStatusLine::new("UNIT", "KESTREL-04", EvaTone::Live),
            ChartStatusLine::new("READ BY", "NODE 3", EvaTone::Nominal),
        ];
        let wide = chart.original_plate_header(374.0).unwrap();
        let narrow = chart.original_plate_header(260.0).unwrap();
        assert_eq!(wide.status_top, 0.0);
        assert!(narrow.status_top >= wide.description_top + 22.0);
        assert!(narrow.height > wide.height);
        assert_eq!(
            chart.plot_bounds([0.0, 0.0], [374.0, 264.0])[1],
            wide.height
        );
        assert_eq!(
            chart.plot_bounds([0.0, 0.0], [260.0, 264.0])[1],
            narrow.height
        );
    }

    #[test]
    fn source_bar_spike_uses_calm_scale_and_rejects_invalid_clock() {
        let theme = EvaTheme::new(super::super::EvaPreset::Original, ThemeKind::Dark);
        let mut chart = EvaChart::new(
            ChartKind::Bar,
            theme,
            vec!["A".into(), "B".into()],
            vec![ChartSeries::new("CORE", vec![40.0, 60.0], EvaTone::Live)],
        )
        .unwrap();
        chart.spike = Some(BarSpike::resting());
        assert_eq!(chart.y_max(0), 168.0);
        assert_eq!(chart.validate(), Ok(()));
        chart.spike = Some(BarSpike {
            scale: 2.8,
            phase: BarSpikePhase::Rising {
                elapsed_ms: f32::NAN,
            },
        });
        assert_eq!(chart.validate(), Err(ChartError::InvalidSpike));
    }

    #[test]
    fn source_bar_spike_clock_reaches_live_after_last_strike() {
        let stagger_ms = 150.0 / 11.0;
        let live_start_ms = 11.0 * stagger_ms + 150.0 + 40.0;
        assert_eq!(
            BarSpikePhase::sample_source(-1.0, 12, false),
            BarSpikePhase::Rest
        );
        assert_eq!(
            BarSpikePhase::sample_source(0.0, 0, false),
            BarSpikePhase::Rest
        );
        assert_eq!(
            BarSpikePhase::sample_source(0.0, 12, false),
            BarSpikePhase::Rising { elapsed_ms: 0.0 }
        );
        assert!(matches!(
            BarSpikePhase::sample_source(live_start_ms - 0.01, 12, false),
            BarSpikePhase::Rising { .. }
        ));
        assert_eq!(
            BarSpikePhase::sample_source(live_start_ms, 12, false),
            BarSpikePhase::Live { tick: 0 }
        );
        assert_eq!(
            BarSpikePhase::sample_source(live_start_ms + 83.0, 12, false),
            BarSpikePhase::Live { tick: 1 }
        );
        assert_eq!(
            BarSpikePhase::sample_source(0.0, 12, true),
            BarSpikePhase::Live { tick: 0 }
        );
    }
}
