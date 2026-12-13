//! A host-clocked, projected cylindrical lattice inspired by the supplied screen references.

use super::EvaTheme;
use crate::{WidgetNode, WidgetSpec};
use bbui_style::{Rgba, ThemeKind};
use bevy_ecs::prelude::Component;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolenoidOrientation {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolenoidHandedness {
    Right,
    Left,
}

impl SolenoidHandedness {
    pub(crate) fn sign(self) -> f32 {
        match self {
            Self::Right => 1.0,
            Self::Left => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolenoidColors {
    pub background: Rgba,
    pub front: Rgba,
    pub rear: Rgba,
    pub accent: Rgba,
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
                front: Rgba(0.27, 1.0, 0.55, 1.0),
                rear: Rgba(0.04, 0.49, 0.24, 1.0),
                accent: Rgba(0.56, 1.0, 0.72, 1.0),
                marker: p.secondary,
                frame: p.border,
                callout_background: Rgba(0.01, 0.035, 0.025, 0.86),
            }
        } else {
            Self {
                background: p.surface,
                front: Rgba(0.03, 0.48, 0.24, 1.0),
                rear: Rgba(0.08, 0.29, 0.16, 1.0),
                accent: Rgba(0.08, 0.56, 0.35, 1.0),
                marker: p.secondary,
                frame: p.border,
                callout_background: Rgba(0.97, 0.98, 0.95, 0.9),
            }
        }
    }

    fn valid(self) -> bool {
        [
            self.background,
            self.front,
            self.rear,
            self.accent,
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
    pub theme: EvaTheme,
    pub orientation: SolenoidOrientation,
    pub mirrored: bool,
    pub handedness: SolenoidHandedness,
    /// Host-owned winding position in strand spacings, wrapped to [0, 1).
    pub phase: f32,
    /// Physical helix turns along the graph axis.
    pub turns: f32,
    pub strands: u8,
    /// Tube radius as a fraction of the transverse plot size.
    pub radius: f32,
    pub bend_center: f32,
    pub bend_width: f32,
    pub bend_strength: f32,
    /// Radius reduction at the bend center, making a rounded neck.
    pub bend_radius: f32,
    /// Radius reduction near the beginning of the tube axis, in plot widths.
    pub end_taper: f32,
    /// Centerline displacement near the beginning of the tube axis.
    pub end_offset: f32,
    /// Translucent interior tint between strands.
    pub body_opacity: f32,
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
    pub fn new(theme: EvaTheme) -> Self {
        let colors = SolenoidColors::from_theme(&theme);
        Self {
            theme,
            orientation: SolenoidOrientation::Vertical,
            mirrored: false,
            handedness: SolenoidHandedness::Right,
            phase: 0.0,
            turns: 0.58,
            strands: 38,
            radius: 0.515,
            bend_center: 0.55,
            bend_width: 0.20,
            bend_strength: 0.35,
            bend_radius: 0.0,
            end_taper: 0.0,
            end_offset: 0.0,
            body_opacity: 0.015,
            speed: 0.5,
            paused: false,
            frame: true,
            markers: true,
            crt_strength: 0.0,
            callouts: Vec::new(),
            colors,
            accessible_name: "Solenoid graph".into(),
        }
    }

    pub fn validate(&self) -> Result<(), SolenoidError> {
        if ![
            self.turns,
            self.radius,
            self.bend_center,
            self.bend_width,
            self.bend_strength,
            self.bend_radius,
            self.end_taper,
            self.end_offset,
            self.body_opacity,
            self.crt_strength,
        ]
        .into_iter()
        .all(f32::is_finite)
            || !(0.05..=3.0).contains(&self.turns)
            || !(4..=128).contains(&self.strands)
            || !(0.05..=0.8).contains(&self.radius)
            || !(0.0..=1.0).contains(&self.bend_center)
            || !(0.05..=1.0).contains(&self.bend_width)
            || !(0.0..=0.75).contains(&self.bend_strength)
            || !(0.0..=0.5).contains(&self.bend_radius)
            || self.radius - self.end_taper - self.bend_radius < 0.04
            || !(0.0..=0.4).contains(&self.end_taper)
            || !(-0.4..=0.4).contains(&self.end_offset)
            || !(0.0..=0.3).contains(&self.body_opacity)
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
        WidgetNode::new(WidgetSpec::EvaSolenoidGraph {
            graph: Box::new(self),
        })
        .with_role("img")
        .with_accessible_name(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eva::EvaPreset;

    #[test]
    fn clock_and_geometry_are_bounded() {
        let mut graph = EvaSolenoidGraph::new(EvaTheme::new(EvaPreset::Original, ThemeKind::Dark));
        assert!(graph.validate().is_ok());
        assert_eq!(graph.advance(0.5), Ok(true));
        assert!((graph.phase - 0.25).abs() < 1e-6);
        graph.paused = true;
        assert_eq!(graph.advance(0.5), Ok(false));
        graph.radius = f32::NAN;
        assert_eq!(graph.validate(), Err(SolenoidError::InvalidGeometry));
        graph.radius = 0.515;
        graph.phase = 1.0;
        assert_eq!(graph.validate(), Err(SolenoidError::InvalidMotion));
        graph.phase = 0.25;
        graph.speed = 8.0;
        assert_eq!(graph.advance(f32::MAX), Err(SolenoidError::InvalidMotion));
    }
}
