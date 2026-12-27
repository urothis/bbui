//! Retained, host-clocked dual-phase waveform.

use super::{EvaPalette, EvaPreset, EvaTheme};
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
        if theme.kind == bbui_style::ThemeKind::Dark
            && p == EvaPalette::preset(theme.preset, theme.kind)
        {
            let color = |hex: u32, alpha: f32| {
                Rgba(
                    ((hex >> 16) & 255) as f32 / 255.0,
                    ((hex >> 8) & 255) as f32 / 255.0,
                    (hex & 255) as f32 / 255.0,
                    alpha,
                )
            };
            return match theme.preset {
                EvaPreset::Original => Self {
                    background: color(0x060405, 1.0),
                    grid: color(0xf4e8dc, 0.72),
                    carrier: color(0xaf1610, 0.42),
                    signal: [
                        color(0x487cff, 0.9),
                        color(0xd84eb4, 0.9),
                        color(0xf86024, 0.92),
                    ],
                    offset_ok: color(0xf06e34, 0.65),
                    offset_alert: color(0xe31c18, 0.92),
                    reference: [color(0x5ee39b, 0.92), color(0x32e8d8, 0.85)],
                    rail: color(0xf4e8dc, 1.0),
                    scale: color(0xf4e8dc, 1.0),
                },
                EvaPreset::Modern => Self {
                    background: Rgba(0.0, 0.0, 0.0, 0.0),
                    grid: color(0x9f9fa9, 0.5),
                    carrier: color(0x7e1f10, 0.5),
                    signal: [
                        color(0x5a69c4, 0.85),
                        color(0xe8441f, 0.8),
                        color(0xd5b465, 0.9),
                    ],
                    offset_ok: color(0x826b3a, 0.8),
                    offset_alert: color(0xe0361c, 0.95),
                    reference: [color(0x9e9c96, 0.85), color(0xd8d4cc, 0.8)],
                    rail: color(0x8c2810, 1.0),
                    scale: color(0x9f9fa9, 1.0),
                },
                EvaPreset::Mono => Self {
                    background: Rgba(0.0, 0.0, 0.0, 0.0),
                    grid: color(0x9c9c9c, 0.5),
                    carrier: color(0x464646, 0.6),
                    signal: [
                        color(0x6e6e6e, 0.9),
                        color(0xaaaaaa, 0.85),
                        color(0xf0f0f0, 0.92),
                    ],
                    offset_ok: color(0x8a8a8a, 0.8),
                    offset_alert: color(0xffffff, 0.95),
                    reference: [color(0x8c8c8c, 0.85), color(0xdcdcdc, 0.8)],
                    rail: color(0x6a6a6a, 1.0),
                    scale: color(0x9c9c9c, 1.0),
                },
            };
        }
        Self {
            background: if theme.preset == EvaPreset::Original {
                p.surface
            } else {
                Rgba(0.0, 0.0, 0.0, 0.0)
            },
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
    /// Thickness of the two canvas rails in logical pixels.
    pub rail_height: f32,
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
        if self.rail_height == Self::preset_rail_height(self.theme.preset) {
            self.rail_height = Self::preset_rail_height(theme.preset);
        }
        self.theme = theme;
    }

    fn preset_rail_height(preset: EvaPreset) -> f32 {
        if preset == EvaPreset::Original {
            3.0
        } else {
            1.0
        }
    }

    pub fn new(theme: EvaTheme) -> Self {
        let colors = WaveformColors::from_theme(&theme);
        let rail_height = Self::preset_rail_height(theme.preset);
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
            rail_height,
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
            || !self.rail_height.is_finite()
            || !(0.5..=12.0).contains(&self.rail_height)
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
        let next = bbui_widgets::telemetry::advance_cycles(self.scroll_cycles, step)
            .ok_or(WaveformError::InvalidMotion)?;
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
    fn rail_thickness_follows_source_preset_and_preserves_host_override() {
        let dark = bbui_style::ThemeKind::Dark;
        let original = EvaTheme::new(EvaPreset::Original, dark);
        let modern = EvaTheme::new(EvaPreset::Modern, dark);
        let mono = EvaTheme::new(EvaPreset::Mono, dark);
        let mut wave = EvaWaveform::new(original);
        assert_eq!(wave.rail_height, 3.0);
        wave.set_theme(modern);
        assert_eq!(wave.rail_height, 1.0);
        wave.rail_height = 5.0;
        wave.set_theme(mono);
        assert_eq!(wave.rail_height, 5.0);
        assert!(wave.validate().is_ok());
        wave.rail_height = f32::NAN;
        assert_eq!(wave.validate(), Err(WaveformError::InvalidGeometry));
    }

    #[test]
    fn dark_source_palette_and_host_colors_survive_theme_change() {
        let dark = bbui_style::ThemeKind::Dark;
        let mut wave = EvaWaveform::new(EvaTheme::new(EvaPreset::Original, dark));
        assert_eq!(
            wave.colors.rail,
            Rgba(244.0 / 255.0, 232.0 / 255.0, 220.0 / 255.0, 1.0)
        );
        wave.colors.signal[0] = Rgba(0.1, 0.2, 0.3, 1.0);
        wave.set_theme(EvaTheme::new(EvaPreset::Modern, dark));
        assert_eq!(wave.colors.signal[0], Rgba(0.1, 0.2, 0.3, 1.0));
        assert_eq!(
            wave.colors.rail,
            Rgba(140.0 / 255.0, 40.0 / 255.0, 16.0 / 255.0, 1.0)
        );
        let mut custom = EvaTheme::new(EvaPreset::Original, dark);
        custom.palette.border = Rgba(0.2, 0.3, 0.4, 1.0);
        assert_eq!(
            WaveformColors::from_theme(&custom).rail,
            custom.palette.border
        );
    }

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
