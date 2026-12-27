//! Host-fed readings and chart calculations independent of theme and renderer.
use crate::{AlertSeverity, MeterValue, MeterValueText, WidgetNode};
use bbui_style::Rgba;

/// Meter thresholds follow the native HTML meter meaning: a value outside the
/// optimum interval is caution, and a value outside the low/high interval is danger.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterReading {
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub low: f32,
    pub high: f32,
    pub optimum_low: f32,
    pub optimum_high: f32,
}

impl MeterReading {
    /// Bounds and thresholds must be finite, ordered and nested.
    pub fn is_valid(self) -> bool {
        [
            self.value,
            self.min,
            self.low,
            self.optimum_low,
            self.optimum_high,
            self.high,
            self.max,
        ]
        .into_iter()
        .all(f32::is_finite)
            && self.min < self.max
            && self.min <= self.low
            && self.low <= self.optimum_low
            && self.optimum_low <= self.optimum_high
            && self.optimum_high <= self.high
            && self.high <= self.max
    }

    /// Keep invalid values out of the accessibility tree. The enclosing
    /// readout still supplies the error text.
    pub fn track(self, label: &str, value_text: &str) -> WidgetNode {
        let node = WidgetNode::progress(self.normalized());
        if !self.is_valid() {
            return node.with_role("presentation");
        }
        node.with_accessible_name(label)
            .with_meter_value(MeterValue {
                value: self.value.clamp(self.min, self.max),
                min: self.min,
                max: self.max,
            })
            .with_component(MeterValueText(value_text.to_owned()))
    }

    pub fn normalized(self) -> f32 {
        if !self.is_valid() {
            return 0.0;
        }
        ((f64::from(self.value) - f64::from(self.min))
            / (f64::from(self.max) - f64::from(self.min)))
        .clamp(0.0, 1.0) as f32
    }

    pub fn severity(self) -> AlertSeverity {
        if !self.is_valid() || self.value < self.low || self.value > self.high {
            AlertSeverity::Error
        } else if self.value < self.optimum_low || self.value > self.optimum_high {
            AlertSeverity::Warning
        } else {
            AlertSeverity::Success
        }
    }

    pub fn formatted(self, unit: &str) -> String {
        if self.is_valid() {
            format!("{:.1} {unit}", self.value)
        } else {
            "INVALID".into()
        }
    }
}

/// One channel of a bounded, host-fed level display.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelChannel {
    pub id: String,
    pub label: String,
    pub level: f32,
}

pub fn level_meter_text(value: f32, max: f32, below_threshold: bool) -> String {
    let percentage = ((value / max).clamp(0.0, 1.0) * 100.0).round();
    if below_threshold {
        format!("{percentage:.0}%, below threshold")
    } else {
        format!("{percentage:.0}%")
    }
}

pub fn normalized_level(level: f32) -> f32 {
    if level.is_finite() {
        level.clamp(0., 1.)
    } else {
        0.
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelBar {
    pub fraction: f32,
    pub active: u16,
    pub below_threshold: bool,
}

impl LevelBar {
    /// The threshold is a fraction of the group maximum, even for channels
    /// with an independent scale. Any positive level lights at least one cell.
    pub fn resolve(value: f32, max: f32, threshold: Option<f32>, segments: u16) -> Self {
        let fraction = if max.is_finite() && max > 0. && value.is_finite() {
            value.clamp(0., max) / max
        } else {
            0.
        };
        let active = if fraction > 0. && segments > 0 {
            (fraction * f32::from(segments)).round().max(1.) as u16
        } else {
            0
        };
        Self {
            fraction,
            active,
            below_threshold: threshold.is_some_and(|limit| fraction < limit),
        }
    }
}

pub const MAX_CHART_POINTS: usize = 256;
pub const MAX_CHART_SERIES: usize = 4;
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSeries<T> {
    pub label: String,
    pub values: Vec<f32>,
    pub tone: T,
    pub color: Option<Rgba>,
    pub gradient: Option<[Rgba; 2]>,
}

impl<T> ChartSeries<T> {
    pub fn new(label: impl Into<String>, values: Vec<f32>, tone: T) -> Self {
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
pub enum SampleError {
    Empty,
    TooManyPoints,
    TooManySeries,
    LengthMismatch,
    NonFiniteValue,
    NegativeSeriesValue,
}

pub fn validate_values(count: usize, values: &[f32], signed: bool) -> Result<(), SampleError> {
    if values.len() != count {
        return Err(SampleError::LengthMismatch);
    }
    if values.iter().any(|value| !value.is_finite()) {
        return Err(SampleError::NonFiniteValue);
    }
    if !signed && values.iter().any(|value| *value < 0.0) {
        return Err(SampleError::NegativeSeriesValue);
    }
    Ok(())
}
pub fn validate_series<T>(
    count: usize,
    series: &[ChartSeries<T>],
    signed: bool,
) -> Result<(), SampleError> {
    if count < 2 || series.is_empty() {
        return Err(SampleError::Empty);
    }
    if count > MAX_CHART_POINTS {
        return Err(SampleError::TooManyPoints);
    }
    if series.len() > MAX_CHART_SERIES {
        return Err(SampleError::TooManySeries);
    }

    for item in series {
        validate_values(count, &item.values, signed)?;
    }
    Ok(())
}

pub fn visible_start(count: usize, points: Option<usize>) -> usize {
    count.saturating_sub(points.unwrap_or(count).max(2))
}

/// Peak across the visible window, summing each sample for stacked plots.
pub fn observed_max<T>(series: &[ChartSeries<T>], start: usize, stacked: bool) -> f32 {
    if stacked {
        let end = series.first().map_or(0, |s| s.values.len());
        (start..end)
            .map(|i| series.iter().filter_map(|s| s.values.get(i)).sum::<f32>())
            .fold(0., f32::max)
    } else {
        series
            .iter()
            .flat_map(|s| s.values.iter().skip(start).copied())
            .fold(0., f32::max)
    }
}

pub fn nice_max(value: f32) -> f32 {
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

/// Normalized line segments painted as a single retained fragment.
#[derive(bevy_ecs::prelude::Component, Debug, Clone, Default, PartialEq)]
#[component(summary_tick)]
pub struct LinePlot(Vec<Stroke>);
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stroke {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub width: f32,
    pub color: Rgba,
}
impl LinePlot {
    pub fn line(&mut self, from: [f32; 2], to: [f32; 2], width: f32, color: Rgba) {
        if width.is_finite()
            && width > 0.
            && from.into_iter().chain(to).all(|p| (0.0..=1.0).contains(&p))
        {
            self.0.push(Stroke {
                from,
                to,
                width,
                color,
            });
        }
    }
    pub(crate) fn strokes(&self) -> &[Stroke] {
        &self.0
    }
}

/// Advance a periodic display without tying it to the renderer's frame rate.
pub fn advance_cycles(phase: f32, step: f32) -> Option<f32> {
    let next = phase + step;
    next.is_finite().then(|| next.rem_euclid(1.))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_round_and_compare_against_the_normalized_minimum() {
        assert_eq!(LevelBar::resolve(0.01, 100., None, 12).active, 1);
        assert_eq!(LevelBar::resolve(125., 100., None, 12).active, 12);
        assert!(!LevelBar::resolve(10., 20., Some(0.5), 12).below_threshold);
        let invalid = LevelBar::resolve(f32::NAN, 20., Some(0.5), 12);
        assert!(invalid.below_threshold);
        assert_eq!(invalid.active, 0);
        assert_eq!(level_meter_text(1., 8., true), "13%, below threshold");
    }

    #[test]
    fn visible_peaks_ignore_old_samples_and_distinguish_stacking() {
        let series = [
            ChartSeries::new("A", vec![90., 2., 4.], ()),
            ChartSeries::new("B", vec![1., 5., 1.], ()),
        ];
        let start = visible_start(3, Some(2));
        assert_eq!(start, 1);
        assert_eq!(observed_max(&series, start, true), 7.);
        assert_eq!(observed_max(&series, start, false), 5.);
        assert_eq!(observed_max(&series, 3, false), 0.);
        assert_eq!(visible_start(0, None), 0);
        assert_eq!(visible_start(1, Some(10)), 0);
        assert_eq!(
            validate_series(2, &series, false),
            Err(SampleError::LengthMismatch)
        );
        assert_eq!(
            validate_values(2, &[0., f32::INFINITY], true),
            Err(SampleError::NonFiniteValue)
        );
        assert!(validate_values(2, &[-1., 0.], true).is_ok());
    }
}
