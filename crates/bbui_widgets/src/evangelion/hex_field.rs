//! A retained hex field with host-owned progress and pointer state.

use super::EvangelionTheme;
use crate::{WidgetNode, WidgetSpec};
use bbui_motion::MotionCurve;
use bbui_style::Rgba;
use bevy_ecs::prelude::Component;

pub(crate) const TOP_BAND_HEIGHT: f32 = 32.0;
pub(crate) const BOTTOM_BAND_HEIGHT: f32 = 28.0;
pub const HEX_SPREAD_HOLD_SECONDS: f32 = 1.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HexFieldMode {
    Operation,
    Breach,
    Spread,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HexSpreadCurve {
    Linear,
    Exponential,
    Logistic,
    EaseOut,
    Motion(MotionCurve),
}

impl HexSpreadCurve {
    pub fn sample(self, fraction: f32) -> Result<f32, HexFieldError> {
        if !fraction.is_finite() || !(0.0..=1.0).contains(&fraction) {
            return Err(HexFieldError::InvalidProgress);
        }
        let value = match self {
            Self::Linear => fraction,
            Self::Exponential => (2.0_f32.powf(6.0 * fraction) - 1.0) / 63.0,
            Self::Logistic => {
                let logistic = |x: f32| 1.0 / (1.0 + (-10.0 * (x - 0.5)).exp());
                (logistic(fraction) - logistic(0.0)) / (logistic(1.0) - logistic(0.0))
            }
            Self::EaseOut => 1.0 - (1.0 - fraction).powi(3),
            Self::Motion(curve) => curve.sample(fraction),
        };
        Ok(value)
    }
}

/// Pure host-clock helper. A looping spread holds fully covered for the
/// published 1.6 seconds before restarting. The host only updates the widget
/// when it chooses to sample this clock.
pub fn spread_progress(
    elapsed_seconds: f32,
    duration_seconds: f32,
    looped: bool,
    curve: HexSpreadCurve,
) -> Result<f32, HexFieldError> {
    if !elapsed_seconds.is_finite()
        || elapsed_seconds < 0.0
        || !duration_seconds.is_finite()
        || duration_seconds <= 0.0
    {
        return Err(HexFieldError::InvalidProgress);
    }
    let fraction = if looped {
        let elapsed = elapsed_seconds.rem_euclid(duration_seconds + HEX_SPREAD_HOLD_SECONDS);
        (elapsed / duration_seconds).min(1.0)
    } else {
        (elapsed_seconds / duration_seconds).min(1.0)
    };
    curve.sample(fraction)
}

impl HexFieldMode {
    pub const fn shader_code(self) -> f32 {
        match self {
            Self::Operation => 0.0,
            Self::Breach => 1.0,
            Self::Spread => 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HexFieldBands {
    None,
    Top,
    Bottom,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HexFieldColors {
    pub background: Rgba,
    pub grid: Rgba,
    pub active: Rgba,
    pub accent: Rgba,
    pub frame: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
}

impl HexFieldColors {
    pub fn from_theme(theme: &EvangelionTheme) -> Self {
        let palette = theme.palette;
        Self {
            background: palette.surface,
            grid: palette.grid,
            active: palette.caution,
            accent: palette.caution,
            frame: palette.border,
            text: palette.text,
            muted: palette.muted,
        }
    }

    fn valid(self) -> bool {
        [
            self.background,
            self.grid,
            self.active,
            self.accent,
            self.frame,
            self.text,
            self.muted,
        ]
        .into_iter()
        .all(|color| color.is_finite())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HexFieldError {
    InvalidProgress,
    InvalidGeometry,
    InvalidPointer,
    InvalidText,
    InvalidColors,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HexFieldTag {
    pub code: String,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HexRipple {
    pub origin: [f32; 2],
    /// Host-clocked ring position, 0..=1. Set to `None` when complete.
    pub progress: f32,
}

#[derive(Component, Debug, Clone, PartialEq)]
#[component(summary_tick)]
pub struct EvangelionHexField {
    pub theme: EvangelionTheme,
    pub mode: HexFieldMode,
    /// Operation density, or the host-supplied breach/spread front, in 0..=1.
    pub progress: f32,
    pub cell_radius: f32,
    pub line_width: f32,
    /// Pointer position normalized to the hex surface. `None` disables the glow.
    pub pointer: Option<[f32; 2]>,
    pub ripple: Option<HexRipple>,
    pub interactive: bool,
    /// Optional horizontal active-cell fill gradient. The outline uses `colors.accent`.
    pub active_gradient: Option<[Rgba; 2]>,
    pub eyebrow: Option<String>,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub nameplate: Option<String>,
    pub tags: Vec<HexFieldTag>,
    pub alarm_line: Option<String>,
    pub alarm_word: Option<String>,
    pub bands: HexFieldBands,
    pub frame: bool,
    pub label: bool,
    pub accessible_name: Option<String>,
    pub colors: HexFieldColors,
}

impl EvangelionHexField {
    pub(crate) fn bottom_band_height(&self) -> f32 {
        BOTTOM_BAND_HEIGHT
    }

    pub(crate) fn band_heights(&self, height: f32) -> (f32, f32) {
        let mut top = if matches!(self.bands, HexFieldBands::Top | HexFieldBands::Both) {
            if self.nameplate.is_some() {
                TOP_BAND_HEIGHT
            } else {
                BOTTOM_BAND_HEIGHT
            }
        } else {
            0.0
        };
        let mut bottom = if matches!(self.bands, HexFieldBands::Bottom | HexFieldBands::Both) {
            self.bottom_band_height()
        } else {
            0.0
        };
        if height < top + bottom + 24.0 {
            bottom = 0.0;
        }
        if height < top + 24.0 {
            top = 0.0;
        }
        (top, bottom)
    }

    pub fn new(theme: EvangelionTheme) -> Self {
        let colors = HexFieldColors::from_theme(&theme);
        Self {
            theme,
            mode: HexFieldMode::Operation,
            progress: 0.42,
            cell_radius: 13.0,
            line_width: 1.2,
            pointer: None,
            ripple: None,
            interactive: true,
            active_gradient: None,
            eyebrow: None,
            title: Some("FIELD ACTIVE".into()),
            subtitle: None,
            nameplate: None,
            tags: Vec::new(),
            alarm_line: None,
            alarm_word: None,
            bands: HexFieldBands::Both,
            frame: true,
            label: true,
            accessible_name: None,
            colors,
        }
    }

    pub fn validate(&self) -> Result<(), HexFieldError> {
        if !self.progress.is_finite() || !(0.0..=1.0).contains(&self.progress) {
            return Err(HexFieldError::InvalidProgress);
        }
        if !self.cell_radius.is_finite()
            || !(4.0..=64.0).contains(&self.cell_radius)
            || !self.line_width.is_finite()
            || !(0.25..=8.0).contains(&self.line_width)
        {
            return Err(HexFieldError::InvalidGeometry);
        }
        if self.pointer.is_some_and(|point| {
            point
                .into_iter()
                .any(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
        }) {
            return Err(HexFieldError::InvalidPointer);
        }
        if self.ripple.is_some_and(|ripple| {
            ripple
                .origin
                .into_iter()
                .any(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
                || !ripple.progress.is_finite()
                || !(0.0..=1.0).contains(&ripple.progress)
        }) {
            return Err(HexFieldError::InvalidPointer);
        }
        if self
            .active_gradient
            .is_some_and(|colors| colors.into_iter().any(|color| !color.is_finite()))
        {
            return Err(HexFieldError::InvalidColors);
        }
        if [
            (self.eyebrow.as_deref(), 28),
            (self.title.as_deref(), 24),
            (self.subtitle.as_deref(), 16),
            (self.nameplate.as_deref(), 20),
            (self.alarm_line.as_deref(), 40),
            (self.alarm_word.as_deref(), 24),
            (self.accessible_name.as_deref(), 64),
        ]
        .into_iter()
        .any(|(text, limit)| text.is_some_and(|text| text.chars().count() > limit))
            || self.tags.len() > 6
            || self.tags.iter().any(|tag| {
                tag.code.is_empty()
                    || tag.label.is_empty()
                    || tag.code.chars().count() > 8
                    || tag.label.chars().count() > 12
            })
        {
            return Err(HexFieldError::InvalidText);
        }
        if !self.colors.valid() {
            return Err(HexFieldError::InvalidColors);
        }
        Ok(())
    }

    /// Applies a host-provided spread fraction without scheduling idle work.
    pub fn set_progress(&mut self, progress: f32) -> Result<bool, HexFieldError> {
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err(HexFieldError::InvalidProgress);
        }
        if self.progress == progress {
            return Ok(false);
        }
        self.progress = progress;
        Ok(true)
    }

    pub fn view(self) -> WidgetNode {
        let name = self
            .accessible_name
            .clone()
            .or_else(|| self.title.clone())
            .unwrap_or_else(|| "Hex field".into());
        WidgetNode::new(WidgetSpec::EvangelionHexField {
            field: Box::new(self),
        })
        .with_role("img")
        .with_accessible_name(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_bounded_and_host_owned() {
        let theme = EvangelionTheme::new(
            super::super::EvangelionPreset::Original,
            bbui_style::ThemeKind::Dark,
        );
        let mut field = EvangelionHexField::new(theme);
        assert_eq!(field.band_heights(240.0), (28.0, 28.0));
        assert_eq!(field.band_heights(65.0), (28.0, 0.0));
        assert_eq!(field.set_progress(0.7), Ok(true));
        assert_eq!(field.set_progress(0.7), Ok(false));
        assert_eq!(
            field.set_progress(f32::NAN),
            Err(HexFieldError::InvalidProgress)
        );
        field.pointer = Some([1.2, 0.0]);
        assert_eq!(field.validate(), Err(HexFieldError::InvalidPointer));
        assert_eq!(
            spread_progress(1.0, 2.0, false, HexSpreadCurve::Linear),
            Ok(0.5)
        );
        assert_eq!(
            spread_progress(2.5, 2.0, true, HexSpreadCurve::Linear),
            Ok(1.0)
        );
        assert!(
            (spread_progress(3.8, 2.0, true, HexSpreadCurve::Linear).unwrap() - 0.1).abs() < 1e-5
        );
        assert!((HexSpreadCurve::Exponential.sample(0.5).unwrap() - 7.0 / 63.0).abs() < 1e-5);
        assert_eq!(HexSpreadCurve::EaseOut.sample(0.5), Ok(0.875));
        for curve in [
            HexSpreadCurve::Exponential,
            HexSpreadCurve::Logistic,
            HexSpreadCurve::EaseOut,
            HexSpreadCurve::Motion(MotionCurve::EaseIn),
        ] {
            assert_eq!(curve.sample(0.0), Ok(0.0));
            assert!((curve.sample(1.0).unwrap_or_default() - 1.0).abs() < 1e-5);
        }
    }
}
