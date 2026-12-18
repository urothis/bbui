//! A host-clocked Waveform-derived noodle graph for the supplied screen references.

use super::EvaTheme;
use bbui_layout::{UiLayoutNode, UiLength};
use bbui_style::{Rgba, ThemeKind};
use bbui_widgets::{WidgetDefinition, WidgetNode};
use bevy_ecs::prelude::Component;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolenoidOrientation {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolenoidColors {
    pub background: Rgba,
    pub carrier: Rgba,
    pub front: Rgba,
    pub rear: Rgba,
    pub accent: Rgba,
    pub offset: Rgba,
    pub marker: Rgba,
    pub frame: Rgba,
    pub callout_background: Rgba,
}

impl SolenoidColors {
    pub fn from_theme(theme: &EvaTheme) -> Self {
        let p = theme.palette;
        if theme.kind == ThemeKind::Dark {
            Self {
                background: Rgba(0.012, 0.016, 0.016, 1.0),
                carrier: Rgba(0.30, 0.70, 0.45, 0.55),
                front: Rgba(0.27, 1.0, 0.55, 1.0),
                rear: Rgba(0.04, 0.49, 0.24, 1.0),
                accent: Rgba(0.56, 1.0, 0.72, 1.0),
                offset: Rgba(0.12, 0.78, 0.36, 0.75),
                marker: p.secondary,
                frame: p.border,
                callout_background: Rgba(0.01, 0.035, 0.025, 0.86),
            }
        } else {
            Self {
                background: p.surface,
                carrier: Rgba(0.10, 0.36, 0.20, 0.55),
                front: Rgba(0.03, 0.48, 0.24, 1.0),
                rear: Rgba(0.08, 0.29, 0.16, 1.0),
                accent: Rgba(0.08, 0.56, 0.35, 1.0),
                offset: Rgba(0.06, 0.38, 0.20, 0.75),
                marker: p.secondary,
                frame: p.border,
                callout_background: Rgba(0.97, 0.98, 0.95, 0.9),
            }
        }
    }

    fn valid(self) -> bool {
        [
            self.background,
            self.carrier,
            self.front,
            self.rear,
            self.accent,
            self.offset,
            self.marker,
            self.frame,
            self.callout_background,
        ]
        .into_iter()
        .all(Rgba::is_finite)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolenoidCallout {
    /// Top-left position in normalized plot coordinates.
    pub position: [f32; 2],
    pub width: f32,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolenoidError {
    InvalidGeometry,
    InvalidMotion,
    InvalidColors,
    InvalidText,
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvaSolenoidGraph {
    pub(crate) theme: EvaTheme,
    pub orientation: SolenoidOrientation,
    pub mirrored: bool,
    /// Host-owned animation cycle, wrapped to [0, 1).
    pub phase: f32,
    pub cycles: f32,
    pub amplitude: f32,
    /// Strand density; GPU work stays bounded by nearest-strand lookup.
    pub strands: u8,
    pub strand_span: f32,
    pub phase_bias: f32,
    pub fold_center: f32,
    pub fold_width: f32,
    pub fold_shift: f32,
    pub fold_scale: f32,
    /// Spacing of the optional light ribs, in 96ths of the graph axis.
    pub rib_spacing: u8,
    /// Light-rib strength. Zero disables the ribs.
    pub rib_strength: f32,
    pub width: f32,
    pub carrier: bool,
    pub offset: bool,
    pub speed: f32,
    pub paused: bool,
    pub frame: bool,
    pub markers: bool,
    pub crt_strength: f32,
    pub callouts: Vec<SolenoidCallout>,
    pub colors: SolenoidColors,
    pub accessible_name: String,
}

impl EvaSolenoidGraph {
    pub fn theme(&self) -> &EvaTheme {
        &self.theme
    }

    pub fn set_theme(&mut self, theme: EvaTheme) {
        if self.theme == theme {
            return;
        }
        self.colors = crate::rebase_theme_colors!(
            self.colors, SolenoidColors::from_theme(&self.theme), SolenoidColors::from_theme(&theme);
            background, carrier, front, rear, accent, offset, marker, frame, callout_background
        );
        self.theme = theme;
    }

    pub fn new(theme: EvaTheme) -> Self {
        let colors = SolenoidColors::from_theme(&theme);
        Self {
            theme,
            orientation: SolenoidOrientation::Vertical,
            mirrored: false,
            phase: 0.0,
            cycles: 1.25,
            amplitude: 0.36,
            strands: 80,
            strand_span: std::f32::consts::TAU,
            phase_bias: 0.0,
            fold_center: 0.5,
            fold_width: 0.2,
            fold_shift: 0.0,
            fold_scale: 0.0,
            rib_spacing: 5,
            rib_strength: 8.0,
            width: 1.5,
            carrier: false,
            offset: false,
            speed: 0.5,
            paused: false,
            frame: false,
            markers: true,
            crt_strength: 0.0,
            callouts: Vec::new(),
            colors,
            accessible_name: "Solenoid graph".into(),
        }
    }

    pub fn validate(&self) -> Result<(), SolenoidError> {
        if ![
            self.cycles,
            self.amplitude,
            self.strand_span,
            self.phase_bias,
            self.fold_center,
            self.fold_width,
            self.fold_shift,
            self.fold_scale,
            self.rib_strength,
            self.width,
            self.crt_strength,
        ]
        .into_iter()
        .all(f32::is_finite)
            || !(0.01..=8.0).contains(&self.cycles)
            || !(0.01..=0.5).contains(&self.amplitude)
            || !(2..=128).contains(&self.strands)
            || !(0.1..=6.2831855).contains(&self.strand_span)
            || !(-6.2831855..=6.2831855).contains(&self.phase_bias)
            || !(0.0..=1.0).contains(&self.fold_center)
            || !(0.05..=1.0).contains(&self.fold_width)
            || !(-0.5..=0.5).contains(&self.fold_shift)
            || !(0.0..=0.8).contains(&self.fold_scale)
            || !(1..=96).contains(&self.rib_spacing)
            || !(0.0..=24.0).contains(&self.rib_strength)
            || !(0.5..=4.0).contains(&self.width)
            || !(0.0..=1.0).contains(&self.crt_strength)
        {
            return Err(SolenoidError::InvalidGeometry);
        }
        if !(0.0..1.0).contains(&self.phase)
            || !self.speed.is_finite()
            || !(0.0..=8.0).contains(&self.speed)
        {
            return Err(SolenoidError::InvalidMotion);
        }
        if !self.colors.valid() {
            return Err(SolenoidError::InvalidColors);
        }
        if self.accessible_name.is_empty()
            || self.accessible_name.chars().count() > 80
            || self.callouts.len() > 8
            || self.callouts.iter().any(|callout| {
                !(0.0..=1.0).contains(&callout.position[0])
                    || !(0.0..=1.0).contains(&callout.position[1])
                    || !callout.width.is_finite()
                    || !(60.0..=240.0).contains(&callout.width)
                    || callout.label.is_empty()
                    || callout.label.chars().count() > 32
            })
        {
            return Err(SolenoidError::InvalidText);
        }
        Ok(())
    }

    pub fn advance(&mut self, delta_seconds: f32) -> Result<bool, SolenoidError> {
        if !delta_seconds.is_finite()
            || delta_seconds < 0.0
            || !(0.0..1.0).contains(&self.phase)
            || !self.speed.is_finite()
            || !(0.0..=8.0).contains(&self.speed)
            || !(self.phase + delta_seconds * self.speed).is_finite()
        {
            return Err(SolenoidError::InvalidMotion);
        }
        if self.paused || self.speed == 0.0 || delta_seconds == 0.0 {
            return Ok(false);
        }
        self.phase = (self.phase + delta_seconds * self.speed).rem_euclid(1.0);
        Ok(true)
    }

    pub fn view(self) -> WidgetNode {
        let name = self.accessible_name.clone();
        WidgetNode::widget(self)
            .with_role("img")
            .with_accessible_name(name)
    }
}

impl WidgetDefinition for EvaSolenoidGraph {
    fn owns_paint() -> bool {
        true
    }

    fn default_layout(&self) -> UiLayoutNode {
        UiLayoutNode::leaf(UiLength::Px(440.0), UiLength::Px(720.0))
    }

    fn validate(&self) -> Result<(), String> {
        EvaSolenoidGraph::validate(self).map_err(|error| format!("{error:?}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EvaPreset;

    #[test]
    fn clock_and_geometry_are_bounded() {
        let mut graph = EvaSolenoidGraph::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
        assert!(graph.validate().is_ok());
        assert!(!graph.carrier && !graph.offset);
        assert_eq!(graph.advance(0.5), Ok(true));
        assert!((graph.phase - 0.25).abs() < 1e-6);
        graph.paused = true;
        assert_eq!(graph.advance(0.5), Ok(false));
        graph.amplitude = f32::NAN;
        assert_eq!(graph.validate(), Err(SolenoidError::InvalidGeometry));
        graph.amplitude = 0.36;
        graph.phase = 1.0;
        assert_eq!(graph.validate(), Err(SolenoidError::InvalidMotion));
        graph.phase = 0.25;
        graph.speed = 8.0;
        assert_eq!(graph.advance(f32::MAX), Err(SolenoidError::InvalidMotion));
    }
}
