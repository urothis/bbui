//! Retained, host-clocked dual-phase waveform.

use super::{EvaPreset, EvaTheme};
use crate::{WidgetNode, WidgetSpec};
use bbui_style::{Rgba, ThemeKind};
use bevy_ecs::prelude::Component;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveformShape {
    Solenoid,
    Smooth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveformOrientation {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveformColors {
    pub background: Rgba,
    pub grid: Rgba,
    pub carrier: Rgba,
    pub signal: [Rgba; 3],
    pub offset_ok: Rgba,
    pub offset_alert: Rgba,
    pub reference: [Rgba; 2],
    pub rail: Rgba,
    pub scale: Rgba,
    pub header: Rgba,
    pub subhead: Rgba,
}

impl WaveformColors {
    pub fn from_theme(theme: &EvaTheme) -> Self {
        let p = theme.palette;
        let (carrier, signal, offset_ok) = if theme.preset == EvaPreset::Original {
            if theme.kind == ThemeKind::Dark {
                (
                    Rgba(0.55, 0.08, 0.22, 0.9),
                    [
                        Rgba(0.15, 0.77, 0.98, 1.0),
                        Rgba(1.0, 0.26, 0.08, 1.0),
                        Rgba(1.0, 0.18, 0.50, 1.0),
                    ],
                    Rgba(0.32, 0.65, 0.98, 1.0),
                )
            } else {
                (
                    Rgba(0.52, 0.08, 0.20, 1.0),
                    [
                        Rgba(0.04, 0.40, 0.72, 1.0),
                        Rgba(0.78, 0.18, 0.05, 1.0),
                        Rgba(0.65, 0.08, 0.32, 1.0),
                    ],
                    Rgba(0.08, 0.37, 0.72, 1.0),
                )
            }
        } else {
            (p.muted, [p.live, p.nominal, p.live], p.secondary)
        };
        Self {
            background: p.surface,
            grid: p.grid,
            carrier,
            signal,
            offset_ok,
            offset_alert: p.danger,
            reference: [p.muted, p.nominal],
            rail: p.border,
            scale: p.muted,
            header: p.text,
            subhead: p.muted,
        }
    }

    fn valid(self) -> bool {
        [
            self.background,
            self.grid,
            self.carrier,
            self.signal[0],
            self.signal[1],
            self.signal[2],
            self.offset_ok,
            self.offset_alert,
            self.reference[0],
            self.reference[1],
            self.rail,
            self.scale,
            self.header,
            self.subhead,
        ]
        .into_iter()
        .flat_map(|color| [color.0, color.1, color.2, color.3])
        .all(f32::is_finite)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveformError {
    InvalidPhase,
    InvalidGeometry,
    InvalidMotion,
    InvalidText,
    InvalidColors,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WaveformTicks {
    pub min: i32,
    pub max: i32,
    pub step: usize,
    /// Optional labels in tick order, allowing host-specific formatting.
    pub labels: Option<Vec<String>>,
}

impl Default for WaveformTicks {
    fn default() -> Self {
        Self {
            min: -5,
            max: 5,
            step: 1,
            labels: None,
        }
    }
}

impl WaveformTicks {
    pub fn count(&self) -> usize {
        if self.step == 0 || self.max < self.min {
            return 0;
        }
        (i64::from(self.max) - i64::from(self.min)) as usize / self.step + 1
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WaveformLegendItem {
    pub label: String,
    pub color: Rgba,
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvaWaveform {
    pub theme: EvaTheme,
    /// Screen-inspired cylindrical mesh or the smoother sinusoidal tube.
    pub shape: WaveformShape,
    pub orientation: WaveformOrientation,
    pub mirrored: bool,
    pub phase: f32,
    pub tolerance: f32,
    pub reference: bool,
    pub show_carrier: bool,
    pub show_offset: bool,
    pub amplitude: f32,
    pub cycles: f32,
    /// Host-supplied horizontal position in cycles. Set this from a clock or stream.
    pub scroll_cycles: f32,
    pub speed: f32,
    pub paused: bool,
    pub axis: bool,
    pub ticks: WaveformTicks,
    pub grid: bool,
    pub rails: bool,
    pub header: bool,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub readout_label: Option<String>,
    pub readout_value: Option<String>,
    pub readout_unit: Option<String>,
    /// Show the source's default signed-phase readout even without overrides.
    pub readout: bool,
    pub legend: bool,
    pub legend_items: Vec<WaveformLegendItem>,
    pub colors: WaveformColors,
}

impl EvaWaveform {
    pub fn new(theme: EvaTheme) -> Self {
        let colors = WaveformColors::from_theme(&theme);
        Self {
            theme,
            shape: WaveformShape::Solenoid,
            orientation: WaveformOrientation::Horizontal,
            mirrored: false,
            phase: 12.0,
            tolerance: 22.0,
            reference: false,
            show_carrier: true,
            show_offset: true,
            amplitude: 0.36,
            cycles: 0.85,
            scroll_cycles: 0.0,
            speed: 1.0,
            paused: false,
            axis: true,
            ticks: WaveformTicks::default(),
            grid: true,
            rails: true,
            header: true,
            title: None,
            subtitle: None,
            readout_label: None,
            readout_value: None,
            readout_unit: Some("°".into()),
            readout: false,
            legend: false,
            legend_items: Vec::new(),
            colors,
        }
    }

    pub fn validate(&self) -> Result<(), WaveformError> {
        if !self.phase.is_finite() || !(-50.0..=50.0).contains(&self.phase) {
            return Err(WaveformError::InvalidPhase);
        }
        if !self.tolerance.is_finite() || !(0.0..=50.0).contains(&self.tolerance) {
            return Err(WaveformError::InvalidPhase);
        }
        if !self.amplitude.is_finite()
            || !(0.0..=0.5).contains(&self.amplitude)
            || !self.cycles.is_finite()
            || !(0.25..=8.0).contains(&self.cycles)
        {
            return Err(WaveformError::InvalidGeometry);
        }
        if !self.scroll_cycles.is_finite()
            || !self.speed.is_finite()
            || !(0.0..=10.0).contains(&self.speed)
        {
            return Err(WaveformError::InvalidMotion);
        }
        if self
            .title
            .as_ref()
            .is_some_and(|text| text.chars().count() > 40)
            || self
                .subtitle
                .as_ref()
                .is_some_and(|text| text.chars().count() > 60)
            || self
                .readout_label
                .as_ref()
                .is_some_and(|text| text.chars().count() > 12)
            || self
                .readout_value
                .as_ref()
                .is_some_and(|text| text.chars().count() > 12)
            || self
                .readout_unit
                .as_ref()
                .is_some_and(|text| text.chars().count() > 4)
        {
            return Err(WaveformError::InvalidText);
        }
        if self.ticks.min < -100
            || self.ticks.max > 100
            || self.ticks.max <= self.ticks.min
            || self.ticks.step == 0
            || self.ticks.count() > 21
            || self.ticks.labels.as_ref().is_some_and(|labels| {
                labels.len() != self.ticks.count()
                    || labels.iter().any(|label| label.chars().count() > 16)
            })
        {
            return Err(WaveformError::InvalidGeometry);
        }
        if self.legend_items.len() > 8
            || self.legend_items.iter().any(|item| {
                item.label.is_empty()
                    || item.label.chars().count() > 20
                    || [item.color.0, item.color.1, item.color.2, item.color.3]
                        .into_iter()
                        .any(|value| !value.is_finite())
            })
        {
            return Err(WaveformError::InvalidText);
        }
        if !self.colors.valid() {
            return Err(WaveformError::InvalidColors);
        }
        Ok(())
    }

    /// Advance a caller-owned clock. No BBUI system schedules this method.
    pub fn advance(&mut self, delta_seconds: f32) -> Result<bool, WaveformError> {
        if !delta_seconds.is_finite()
            || delta_seconds < 0.0
            || !self.scroll_cycles.is_finite()
            || !self.speed.is_finite()
            || !(0.0..=10.0).contains(&self.speed)
        {
            return Err(WaveformError::InvalidMotion);
        }
        if self.paused || self.speed == 0.0 || delta_seconds == 0.0 {
            return Ok(false);
        }
        let step = delta_seconds * self.speed * (1.55 / std::f32::consts::TAU);
        if !step.is_finite() {
            return Err(WaveformError::InvalidMotion);
        }
        let next = (self.scroll_cycles + step).rem_euclid(1.0);
        if next == self.scroll_cycles {
            return Ok(false);
        }
        self.scroll_cycles = next;
        Ok(true)
    }

    pub fn view(self) -> WidgetNode {
        let name = self
            .title
            .clone()
            .unwrap_or_else(|| "Live dual-phase waveform".into());
        WidgetNode::new(WidgetSpec::EvaWaveform {
            waveform: Box::new(self),
        })
        .with_role("img")
        .with_accessible_name(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_clock_respects_pause_and_wraps() {
        let theme = EvaTheme::new(
            super::super::EvaPreset::Original,
            bbui_style::ThemeKind::Dark,
        );
        let mut waveform = EvaWaveform::new(theme);
        assert_eq!(waveform.shape, WaveformShape::Solenoid);
        assert_eq!(waveform.orientation, WaveformOrientation::Horizontal);
        assert!(!waveform.mirrored);
        assert!(waveform.advance(0.5).is_ok());
        let first = waveform.scroll_cycles;
        assert!((first - 0.5 * 1.55 / std::f32::consts::TAU).abs() < 1e-6);
        waveform.paused = true;
        assert_eq!(waveform.advance(0.5), Ok(false));
        assert_eq!(waveform.scroll_cycles, first);
        waveform.paused = false;
        assert_eq!(waveform.advance(0.75), Ok(true));
        assert!((waveform.scroll_cycles - 1.25 * 1.55 / std::f32::consts::TAU).abs() < 1e-6);
        assert_eq!(waveform.advance(0.0), Ok(false));
        assert_eq!(waveform.advance(5.0), Ok(true));
        assert!(waveform.scroll_cycles < 1.0);
        assert_eq!(
            waveform.advance(f32::NAN),
            Err(WaveformError::InvalidMotion)
        );
        waveform.ticks.min = -3;
        waveform.ticks.max = 3;
        waveform.ticks.labels = Some(vec!["left".into()]);
        assert_eq!(waveform.validate(), Err(WaveformError::InvalidGeometry));
    }

    #[test]
    fn smooth_shape_preserves_the_source_option() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let mut waveform = EvaWaveform::new(theme);
        waveform.shape = WaveformShape::Smooth;
        assert!(waveform.validate().is_ok());
    }
}
