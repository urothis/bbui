//! Retained, host-clocked dual-phase waveform.

use super::EvaTheme;
use bbui_layout::{UiLayoutNode, UiLength};
use bbui_style::Rgba;
use bbui_widgets::{WidgetDefinition, WidgetNode};
use bevy_ecs::prelude::Component;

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
}

impl WaveformColors {
    pub fn from_theme(theme: &EvaTheme) -> Self {
        let p = theme.palette;
        Self {
            background: p.surface,
            grid: p.grid,
            carrier: p.muted,
            signal: [p.live, p.nominal, p.live],
            offset_ok: p.secondary,
            offset_alert: p.danger,
            reference: [p.muted, p.nominal],
            rail: p.border,
            scale: p.muted,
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
    pub(crate) theme: EvaTheme,
    pub phase: f32,
    pub tolerance: f32,
    pub reference: bool,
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
    pub fn theme(&self) -> &EvaTheme {
        &self.theme
    }

    pub fn set_theme(&mut self, theme: EvaTheme) {
        if self.theme == theme {
            return;
        }
        self.colors = crate::rebase_theme_colors!(
            self.colors, WaveformColors::from_theme(&self.theme), WaveformColors::from_theme(&theme);
            background, grid, carrier, signal, offset_ok, offset_alert, reference, rail, scale
        );
        self.theme = theme;
    }

    pub fn new(theme: EvaTheme) -> Self {
        let colors = WaveformColors::from_theme(&theme);
        Self {
            theme,
            phase: 12.0,
            tolerance: 22.0,
            reference: false,
            amplitude: 0.36,
            cycles: 1.25,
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
        WidgetNode::widget(self)
            .with_role("img")
            .with_accessible_name(name)
    }
}

impl WidgetDefinition for EvaWaveform {
    fn owns_paint() -> bool {
        true
    }

    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(360.0), UiLength::Px(240.0))
    }
    fn validate(&self) -> Result<(), String> {
        EvaWaveform::validate(self).map_err(|error| format!("{error:?}"))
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
}
