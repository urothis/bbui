//! Source-compatible Progress and Meter compositions over BBUI's retained bar.
//! Hosts own values. Only an indeterminate bar uses the existing BBUI motion path.

use super::{EvangelionTheme, EvangelionTone, EvangelionVisuals, MeterValue, plate, text};
use crate::evangelion::EvangelionPreset;
use crate::{ProgressCorners, ProgressFill, ProgressStyle, WidgetNode};
use bbui_layout::UiLength;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GaugeSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl GaugeSize {
    fn height(self, theme: &EvangelionTheme) -> f32 {
        let modern = theme.preset == EvangelionPreset::Modern;
        (match (self, modern) {
            (Self::Small, true) => 4.0,
            (Self::Medium, true) => 8.0,
            (Self::Large, true) => 14.0,
            (Self::Small, false) => 6.0,
            (Self::Medium, false) => 12.0,
            (Self::Large, false) => 18.0,
        }) * theme.density
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GaugeError {
    InvalidRange,
    InvalidValue,
    InvalidThreshold,
    InvalidSegments,
    InvalidTicks,
}

/// A progress value, or `None` for indeterminate progress.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressGaugeOptions {
    pub value: Option<f32>,
    pub min: f32,
    pub max: f32,
    pub label: Option<String>,
    pub show_value: bool,
    pub value_text: Option<String>,
    pub tone: EvangelionTone,
    pub size: GaugeSize,
    pub box_frame: bool,
    pub accessible_name: Option<String>,
    pub palette_phase: f32,
    /// `None` uses BBUI's native sweep; `Some` uses a caller-owned phase.
    pub indeterminate_phase: Option<f32>,
}

impl Default for ProgressGaugeOptions {
    fn default() -> Self {
        Self {
            value: None,
            min: 0.0,
            max: 100.0,
            label: None,
            show_value: false,
            value_text: None,
            tone: EvangelionTone::Nominal,
            size: GaugeSize::Medium,
            box_frame: false,
            accessible_name: None,
            palette_phase: 0.0,
            indeterminate_phase: None,
        }
    }
}

/// A continuous or segmented native meter with HTML-style low/high/optimum regions.
#[derive(Debug, Clone, PartialEq)]
pub struct MeterGaugeOptions {
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub low: Option<f32>,
    pub high: Option<f32>,
    pub optimum: Option<f32>,
    pub label: Option<String>,
    pub show_value: bool,
    pub value_text: Option<String>,
    pub tone: Option<EvangelionTone>,
    pub ticks: Option<usize>,
    pub segments: Option<usize>,
    /// `None` follows the source default: show marks when a threshold exists.
    pub marks: Option<bool>,
    pub size: GaugeSize,
    pub box_frame: bool,
    pub accessible_name: Option<String>,
    pub palette_phase: f32,
}

impl Default for MeterGaugeOptions {
    fn default() -> Self {
        Self {
            value: 0.0,
            min: 0.0,
            max: 100.0,
            low: None,
            high: None,
            optimum: None,
            label: None,
            show_value: false,
            value_text: None,
            tone: None,
            ticks: None,
            segments: None,
            marks: None,
            size: GaugeSize::Medium,
            box_frame: false,
            accessible_name: None,
            palette_phase: 0.0,
        }
    }
}

fn validate_range(min: f32, max: f32) -> Result<(), GaugeError> {
    if min.is_finite() && max.is_finite() && max > min {
        Ok(())
    } else {
        Err(GaugeError::InvalidRange)
    }
}

fn accessible_name(label: &Option<String>, name: &Option<String>, fallback: &str) -> String {
    label
        .as_ref()
        .or(name.as_ref())
        .filter(|name| !name.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| fallback.to_owned())
}

fn fill(
    theme: &EvangelionTheme,
    tone: EvangelionTone,
    visuals: &EvangelionVisuals,
) -> ProgressFill {
    if visuals.gradient.len() >= 2 {
        ProgressFill::Gradient(visuals.gradient.iter().copied().map(Into::into).collect())
    } else {
        ProgressFill::Solid(visuals.accent.unwrap_or(theme.palette.tone(tone)).into())
    }
}

fn compose(
    theme: &EvangelionTheme,
    label: &Option<String>,
    readout: Option<String>,
    tone: EvangelionTone,
    box_frame: bool,
    visuals: &EvangelionVisuals,
    bar: WidgetNode,
) -> WidgetNode {
    let mut contents = Vec::with_capacity(2);
    let mut head = Vec::with_capacity(2);
    if let Some(label) = label {
        head.push(
            WidgetNode::label(label.clone())
                .with_style(text(theme.palette.muted, 11.0 * theme.font_scale)),
        );
    }
    if let Some(readout) = readout {
        head.push(
            WidgetNode::label(readout)
                .with_style(text(theme.palette.tone(tone), 12.0 * theme.font_scale)),
        );
    }
    if !head.is_empty() {
        contents.push(WidgetNode::row(head).with_gap(12.0 * theme.density));
    }
    contents.push(bar);
    if box_frame {
        plate(theme, tone, contents, visuals)
    } else {
        WidgetNode::column(contents).with_gap(6.0 * theme.density)
    }
}

pub fn progress_with(
    theme: &EvangelionTheme,
    options: &ProgressGaugeOptions,
    visuals: &EvangelionVisuals,
) -> Result<WidgetNode, GaugeError> {
    validate_range(options.min, options.max)?;
    if !options.palette_phase.is_finite()
        || options
            .indeterminate_phase
            .is_some_and(|phase| !phase.is_finite())
    {
        return Err(GaugeError::InvalidValue);
    }
    if options.value.is_some_and(|value| !value.is_finite()) {
        return Err(GaugeError::InvalidValue);
    }
    let name = accessible_name(&options.label, &options.accessible_name, "Progress");
    let percent = options
        .value
        .map(|value| ((value - options.min) / (options.max - options.min)).clamp(0.0, 1.0));
    let readout = options
        .value_text
        .clone()
        .unwrap_or_else(|| format!("{:.0}%", percent.unwrap_or(0.0) * 100.0));
    let style = ProgressStyle {
        fill: fill(theme, options.tone, visuals),
        track: Some(theme.palette.raised.into()),
        corners: ProgressCorners::Square,
        sweep_through: true,
        ..Default::default()
    };
    let bar_name = if options.value_text.is_some() {
        format!("{name}: {readout}")
    } else {
        name
    };
    let bar = if let Some(value) = percent {
        WidgetNode::progress(value)
    } else {
        WidgetNode::indeterminate_progress()
    }
    .with_progress_style(style)
    .with_progress_palette_phase(options.palette_phase);
    let bar = if let Some(phase) = options.indeterminate_phase {
        bar.with_progress_phase(phase)
    } else {
        bar
    };
    let bar = bar
        .with_key("progress-bar")
        .with_accessible_name(bar_name)
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(options.size.height(theme)));
    Ok(compose(
        theme,
        &options.label,
        (options.show_value && options.value.is_some()).then_some(readout),
        options.tone,
        options.box_frame,
        visuals,
        bar,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterGaugeLevel {
    Optimum,
    Suboptimal,
    Critical,
}

/// The source's HTML meter region algorithm. Color overrides do not change level.
pub fn meter_level(options: &MeterGaugeOptions) -> MeterGaugeLevel {
    let value = options.value.clamp(options.min, options.max);
    let low = options
        .low
        .unwrap_or(options.min)
        .clamp(options.min, options.max);
    let high = options.high.unwrap_or(options.max).clamp(low, options.max);
    let optimum = options
        .optimum
        .unwrap_or((options.min + options.max) * 0.5)
        .clamp(options.min, options.max);
    if optimum < low {
        if value <= low {
            MeterGaugeLevel::Optimum
        } else if value <= high {
            MeterGaugeLevel::Suboptimal
        } else {
            MeterGaugeLevel::Critical
        }
    } else if optimum > high {
        if value >= high {
            MeterGaugeLevel::Optimum
        } else if value >= low {
            MeterGaugeLevel::Suboptimal
        } else {
            MeterGaugeLevel::Critical
        }
    } else if value >= low && value <= high {
        MeterGaugeLevel::Optimum
    } else {
        MeterGaugeLevel::Suboptimal
    }
}

pub fn meter_tone(options: &MeterGaugeOptions) -> EvangelionTone {
    options.tone.unwrap_or_else(|| match meter_level(options) {
        MeterGaugeLevel::Optimum => EvangelionTone::Nominal,
        MeterGaugeLevel::Suboptimal => EvangelionTone::Caution,
        MeterGaugeLevel::Critical => EvangelionTone::Danger,
    })
}

pub fn meter_with(
    theme: &EvangelionTheme,
    options: &MeterGaugeOptions,
    visuals: &EvangelionVisuals,
) -> Result<WidgetNode, GaugeError> {
    validate_range(options.min, options.max)?;
    if !options.palette_phase.is_finite() {
        return Err(GaugeError::InvalidValue);
    }
    if !options.value.is_finite() {
        return Err(GaugeError::InvalidValue);
    }
    let low = options.low.unwrap_or(options.min);
    let high = options.high.unwrap_or(options.max);
    let optimum = options.optimum.unwrap_or((options.min + options.max) * 0.5);
    if !low.is_finite()
        || !high.is_finite()
        || !optimum.is_finite()
        || low < options.min
        || high > options.max
        || low > high
        || optimum < options.min
        || optimum > options.max
    {
        return Err(GaugeError::InvalidThreshold);
    }
    if options
        .segments
        .is_some_and(|count| !(1..=128).contains(&count))
    {
        return Err(GaugeError::InvalidSegments);
    }
    if options
        .ticks
        .is_some_and(|count| !(1..=64).contains(&count))
    {
        return Err(GaugeError::InvalidTicks);
    }
    let name = accessible_name(&options.label, &options.accessible_name, "Meter");
    let tone = meter_tone(options);
    let percent = ((options.value - options.min) / (options.max - options.min)).clamp(0.0, 1.0);
    let readout = options
        .value_text
        .clone()
        .unwrap_or_else(|| format!("{:.0}%", percent * 100.0));
    let scale = options.max - options.min;
    let style = ProgressStyle {
        fill: fill(theme, tone, visuals),
        track: Some(if options.segments.is_some() {
            theme
                .palette
                .background
                .mix(theme.palette.tone(tone), 0.12)
                .into()
        } else {
            theme.palette.raised.into()
        }),
        corners: ProgressCorners::Square,
        segments: options.segments,
        segment_track: options.segments.is_some(),
        segment_snap: options.segments.is_some(),
        ticks: options.ticks,
        marks: if options
            .marks
            .unwrap_or(options.low.is_some() || options.high.is_some())
        {
            [
                options
                    .low
                    .filter(|value| *value > options.min && *value < options.max)
                    .map(|value| (value - options.min) / scale),
                options
                    .high
                    .filter(|value| *value > options.min && *value < options.max)
                    .map(|value| (value - options.min) / scale),
            ]
        } else {
            [None; 2]
        },
        marker_color: Some(theme.palette.muted.into()),
        ..Default::default()
    };
    let bar_name = if options.value_text.is_some() {
        format!("{name}: {readout}")
    } else {
        name
    };
    let bar = WidgetNode::progress(percent)
        .with_progress_style(style)
        .with_progress_palette_phase(options.palette_phase)
        .with_meter_value(MeterValue {
            value: options.value.clamp(options.min, options.max),
            min: options.min,
            max: options.max,
        })
        .with_key("meter-bar")
        .with_accessible_name(bar_name)
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(
            options.size.height(theme) + if options.ticks.is_some() { 6.0 } else { 0.0 },
        ));
    Ok(compose(
        theme,
        &options.label,
        options.show_value.then_some(readout),
        tone,
        options.box_frame,
        visuals,
        bar,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evangelion::EvangelionPreset;
    use bbui_style::ThemeKind;

    #[test]
    fn meter_regions_and_tone_override() {
        let mut options = MeterGaugeOptions {
            value: 25.0,
            low: Some(40.0),
            high: Some(80.0),
            optimum: Some(90.0),
            ..Default::default()
        };
        assert_eq!(meter_tone(&options), EvangelionTone::Danger);
        options.value = 60.0;
        assert_eq!(meter_tone(&options), EvangelionTone::Caution);
        options.value = 95.0;
        assert_eq!(meter_tone(&options), EvangelionTone::Nominal);
        options.tone = Some(EvangelionTone::Neutral);
        assert_eq!(meter_tone(&options), EvangelionTone::Neutral);
        let battery = MeterGaugeOptions {
            value: 28.0,
            low: Some(20.0),
            high: Some(80.0),
            optimum: Some(90.0),
            ..Default::default()
        };
        assert_eq!(meter_tone(&battery), EvangelionTone::Caution);
        let cpu = MeterGaugeOptions {
            value: 91.0,
            low: Some(40.0),
            high: Some(80.0),
            optimum: Some(20.0),
            ..Default::default()
        };
        assert_eq!(meter_tone(&cpu), EvangelionTone::Danger);
        assert_eq!(
            meter_tone(&MeterGaugeOptions::default()),
            EvangelionTone::Nominal
        );
    }

    #[test]
    fn gauge_validation_and_indeterminate_progress() {
        let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
        let visuals = EvangelionVisuals::default();
        let progress = ProgressGaugeOptions {
            value: None,
            label: Some("SYNC".into()),
            ..Default::default()
        };
        assert!(progress_with(&theme, &progress, &visuals).is_ok());
        let bad = MeterGaugeOptions {
            value: 42.0,
            low: Some(80.0),
            high: Some(30.0),
            accessible_name: Some("Bad".into()),
            ..Default::default()
        };
        assert_eq!(
            meter_with(&theme, &bad, &visuals),
            Err(GaugeError::InvalidThreshold)
        );
    }
}
