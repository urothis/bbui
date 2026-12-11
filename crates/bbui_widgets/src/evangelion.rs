//! Scoped, native BBUI interpretations of the Evangelion UI visual language.
//!
//! An [`EvangelionTheme`] is passed to a subtree or an individual widget. It
//! never replaces the application's global [`bbui_style::Theme`]. Values and
//! actions remain owned by the host application.

use bbui_layout::{UiEdges, UiLength};
use bbui_render::{ClipRect, Primitive};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};

use crate::{
    ProgressCorners, ProgressFill, ProgressStyle, SwitchGlow, SwitchGradient, SwitchOutline,
    SwitchStateColors, SwitchVisuals, UiBorderEffect, UiEdgeGlow, UiVisualEffects, WidgetNode,
};

pub mod charts;
pub mod connectors;
pub mod controls;
pub mod display;
pub mod flow;
pub mod hex_field;
pub mod signals;
pub mod system_map;
pub mod telemetry;
pub mod waveform;

/// The three visual systems from the reference, with the same widget behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EvangelionPreset {
    #[default]
    Original,
    Modern,
    Mono,
}

/// Semantic colors shared across controls, overlays, and telemetry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvangelionPalette {
    pub background: Rgba,
    pub surface: Rgba,
    pub raised: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub border: Rgba,
    pub live: Rgba,
    pub nominal: Rgba,
    pub caution: Rgba,
    pub danger: Rgba,
    pub secondary: Rgba,
    pub focus: Rgba,
    pub grid: Rgba,
}

fn rgb(hex: u32) -> Rgba {
    Rgba(
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
        1.0,
    )
}

impl EvangelionPalette {
    pub fn preset(preset: EvangelionPreset, kind: ThemeKind) -> Self {
        match (preset, kind) {
            (EvangelionPreset::Original, ThemeKind::Dark) => Self {
                background: rgb(0x0b0d0a),
                surface: rgb(0x171a13),
                raised: rgb(0x23271b),
                text: rgb(0xf4eccb),
                muted: rgb(0xaaa58b),
                border: rgb(0x6b633b),
                live: rgb(0xf4b73c),
                nominal: rgb(0x7dcfa6),
                caution: rgb(0xf1b447),
                danger: rgb(0xe95146),
                secondary: rgb(0x9da47b),
                focus: rgb(0xffd37b),
                grid: rgb(0x393a28),
            },
            (EvangelionPreset::Modern, ThemeKind::Dark) => Self {
                background: rgb(0x0e1013),
                surface: rgb(0x181b20),
                raised: rgb(0x252a30),
                text: rgb(0xf4f1e8),
                muted: rgb(0xaaaeb2),
                border: rgb(0x525961),
                live: rgb(0xf1c84f),
                nominal: rgb(0x87cdb0),
                caution: rgb(0xf1b447),
                danger: rgb(0xe95d57),
                secondary: rgb(0x77aee2),
                focus: rgb(0xffde82),
                grid: rgb(0x353b43),
            },
            (EvangelionPreset::Mono, ThemeKind::Dark) => Self {
                background: rgb(0x111111),
                surface: rgb(0x1c1c1c),
                raised: rgb(0x292929),
                text: rgb(0xf2f2f2),
                muted: rgb(0xb0b0b0),
                border: rgb(0x686868),
                live: rgb(0xe2e2e2),
                nominal: rgb(0xc6c6c6),
                caution: rgb(0xd4d4d4),
                danger: rgb(0xffffff),
                secondary: rgb(0xa0a0a0),
                focus: rgb(0xffffff),
                grid: rgb(0x424242),
            },
            (EvangelionPreset::Original, ThemeKind::Light) => Self {
                background: rgb(0xf4f0db),
                surface: rgb(0xfffbed),
                raised: rgb(0xe9e1c4),
                text: rgb(0x242719),
                muted: rgb(0x5c604b),
                border: rgb(0x8b8356),
                live: rgb(0x9f6500),
                nominal: rgb(0x176743),
                caution: rgb(0x976000),
                danger: rgb(0xa82820),
                secondary: rgb(0x536a37),
                focus: rgb(0x885700),
                grid: rgb(0xc9c39f),
            },
            (EvangelionPreset::Modern, ThemeKind::Light) => Self {
                background: rgb(0xf0f1ee),
                surface: rgb(0xffffff),
                raised: rgb(0xe1e5e7),
                text: rgb(0x171c20),
                muted: rgb(0x535d62),
                border: rgb(0x889096),
                live: rgb(0x896500),
                nominal: rgb(0x176547),
                caution: rgb(0x946000),
                danger: rgb(0xb32d28),
                secondary: rgb(0x205e9a),
                focus: rgb(0x725500),
                grid: rgb(0xc2c8ca),
            },
            (EvangelionPreset::Mono, ThemeKind::Light) => Self {
                background: rgb(0xf0f0f0),
                surface: rgb(0xffffff),
                raised: rgb(0xe4e4e4),
                text: rgb(0x161616),
                muted: rgb(0x505050),
                border: rgb(0x777777),
                live: rgb(0x252525),
                nominal: rgb(0x383838),
                caution: rgb(0x303030),
                danger: rgb(0x000000),
                secondary: rgb(0x575757),
                focus: rgb(0x000000),
                grid: rgb(0xc8c8c8),
            },
        }
    }
}

/// Widget state has an explicit name and shape as well as a color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EvangelionTone {
    #[default]
    Neutral,
    Live,
    Nominal,
    Caution,
    Danger,
    Secondary,
}

impl EvangelionPalette {
    pub fn tone(self, tone: EvangelionTone) -> Rgba {
        match tone {
            EvangelionTone::Neutral => self.text,
            EvangelionTone::Live => self.live,
            EvangelionTone::Nominal => self.nominal,
            EvangelionTone::Caution => self.caution,
            EvangelionTone::Danger => self.danger,
            EvangelionTone::Secondary => self.secondary,
        }
    }
}

/// Scoped style and motion choices. Set `palette` to customize all semantic colors.
#[derive(Debug, Clone, PartialEq)]
pub struct EvangelionTheme {
    pub preset: EvangelionPreset,
    pub kind: ThemeKind,
    pub palette: EvangelionPalette,
    pub font_scale: f32,
    pub density: f32,
    pub corner_radius: f32,
    pub border_width: f32,
    pub glow_strength: f32,
}

impl EvangelionTheme {
    pub fn new(preset: EvangelionPreset, kind: ThemeKind) -> Self {
        Self {
            preset,
            kind,
            palette: EvangelionPalette::preset(preset, kind),
            font_scale: 1.0,
            density: 1.0,
            corner_radius: match preset {
                EvangelionPreset::Modern => 4.0,
                _ => 0.0,
            },
            border_width: 1.0,
            glow_strength: 0.0,
        }
    }

    pub fn with_palette(mut self, palette: EvangelionPalette) -> Self {
        self.palette = palette;
        self
    }

    pub fn with_density(mut self, density: f32) -> Self {
        if density.is_finite() {
            self.density = density.clamp(0.65, 1.75);
        }
        self
    }

    pub fn with_font_scale(mut self, scale: f32) -> Self {
        if scale.is_finite() {
            self.font_scale = scale.clamp(0.75, 2.0);
        }
        self
    }

    pub fn with_corner_radius(mut self, radius: f32) -> Self {
        if radius.is_finite() {
            self.corner_radius = radius.clamp(0.0, 24.0);
        }
        self
    }

    pub fn with_border_width(mut self, width: f32) -> Self {
        if width.is_finite() {
            self.border_width = width.clamp(0.0, 5.0);
        }
        self
    }

    pub fn with_glow_strength(mut self, strength: f32) -> Self {
        if strength.is_finite() {
            self.glow_strength = strength.clamp(0.0, 1.0);
        }
        self
    }
}

impl Default for EvangelionTheme {
    fn default() -> Self {
        Self::new(EvangelionPreset::Original, ThemeKind::Dark)
    }
}

/// Per-widget colors; unspecified roles inherit the scoped theme.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EvangelionVisuals {
    pub foreground: Option<Rgba>,
    pub background: Option<Rgba>,
    pub border: Option<Rgba>,
    pub accent: Option<Rgba>,
    pub gradient: Vec<Rgba>,
    pub glow_strength: Option<f32>,
}

impl EvangelionVisuals {
    fn color_or(value: Option<Rgba>, fallback: Rgba) -> Rgba {
        value.unwrap_or(fallback)
    }
}

/// Consistent framed surface used by cards, readouts, and overlay content.
pub fn plate(
    theme: &EvangelionTheme,
    tone: EvangelionTone,
    children: impl IntoIterator<Item = WidgetNode>,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let foreground = EvangelionVisuals::color_or(visuals.foreground, theme.palette.text);
    let background = EvangelionVisuals::color_or(visuals.background, theme.palette.surface);
    let border = EvangelionVisuals::color_or(visuals.border, theme.palette.tone(tone));
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Background, UiStyleValue::Color(background));
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(foreground));
    style.set(UiStyleProperty::BorderColor, UiStyleValue::Color(border));
    style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(theme.border_width),
    );
    style.set(
        UiStyleProperty::CornerRadius,
        UiStyleValue::Scalar(theme.corner_radius),
    );
    let border_effect = if !visuals.gradient.is_empty() {
        UiBorderEffect::gradient(
            visuals.gradient.iter().copied(),
            theme.border_width,
            theme.corner_radius,
        )
    } else {
        UiBorderEffect::solid(border, theme.border_width, theme.corner_radius)
    };
    let mut effects = UiVisualEffects {
        border: Some(border_effect),
        ..Default::default()
    };
    let glow = visuals
        .glow_strength
        .unwrap_or(theme.glow_strength)
        .clamp(0.0, 1.0);
    if glow > 0.0 && tone != EvangelionTone::Neutral {
        effects.edge_glow = Some(UiEdgeGlow::solid(border, 8.0, 1.0).with_strength(glow));
    }
    WidgetNode::boxed(children)
        .with_role("group")
        .with_paint(Primitive::RoundedRect {
            rect: ClipRect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            radius: theme.corner_radius,
            color: background,
        })
        .with_style(style)
        .with_visual_effects(effects)
        .with_padding(UiEdges::all(12.0 * theme.density))
        .with_gap(8.0 * theme.density)
}

/// A compact status readout with both a visible state label and an accessible name.
pub fn status_plate(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    value: impl Into<String>,
    tone: EvangelionTone,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let label = label.into();
    let value = value.into();
    let color = visuals.accent.unwrap_or(theme.palette.tone(tone));
    let mut eyebrow = UiInlineStyle::default();
    eyebrow.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    eyebrow.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(11.0 * theme.font_scale),
    );
    let mut number = UiInlineStyle::default();
    number.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(theme.palette.text),
    );
    number.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(21.0 * theme.font_scale),
    );
    plate(
        theme,
        tone,
        [
            WidgetNode::label(label.clone()).with_style(eyebrow),
            WidgetNode::label(value.clone()).with_style(number),
        ],
        visuals,
    )
    .with_accessible_name(format!("{label}: {value}"))
}

/// Reuses BBUI's progress geometry while applying scoped Evangelion styling.
pub fn progress(
    theme: &EvangelionTheme,
    value: f32,
    tone: EvangelionTone,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let fill = if visuals.gradient.is_empty() {
        ProgressFill::Solid(visuals.accent.unwrap_or(theme.palette.tone(tone)).into())
    } else {
        ProgressFill::Gradient(visuals.gradient.iter().copied().map(Into::into).collect())
    };
    let style = ProgressStyle {
        fill,
        track: Some(theme.palette.raised.into()),
        corners: ProgressCorners::Radius(theme.corner_radius),
        segments: None,
        fill_border: None,
        fill_glow: None,
    };
    WidgetNode::progress(value)
        .with_progress_style(style)
        .with_width(UiLength::Fill(1.0))
}

/// Native switch behavior with state-aware border and glow visuals.
pub fn switch(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    checked: bool,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let on = visuals.accent.unwrap_or(theme.palette.live);
    let off = visuals.border.unwrap_or(theme.palette.border);
    let track_gradient = if visuals.gradient.is_empty() {
        SwitchGradient::both([off], [on])
    } else {
        SwitchGradient::both([off], visuals.gradient.iter().copied())
    };
    let track_outline = if visuals.gradient.is_empty() {
        SwitchOutline::new(
            SwitchStateColors::both(off, on),
            theme.border_width.max(1.0),
        )
    } else {
        SwitchOutline::gradient(
            SwitchGradient::both([off], visuals.gradient.iter().copied()),
            theme.border_width.max(1.0),
        )
    };
    let mut switch_visuals = SwitchVisuals {
        track_gradient: Some(track_gradient),
        track_outline: Some(track_outline),
        ..Default::default()
    };
    let strength = visuals.glow_strength.unwrap_or(theme.glow_strength);
    if strength > 0.0 {
        switch_visuals.track_glow =
            Some(SwitchGlow::new(SwitchStateColors::on(on), 7.0, 1.0).with_strength(strength));
    }
    let mut style = UiInlineStyle::default();
    style.set(
        UiStyleProperty::SwitchOffTrackColor,
        UiStyleValue::Color(off),
    );
    style.set(
        UiStyleProperty::SwitchThumbColor,
        UiStyleValue::Color(theme.palette.background),
    );
    let node = if theme.corner_radius == 0.0 {
        WidgetNode::switch_square(label, checked)
    } else {
        WidgetNode::switch(label, checked)
    };
    node.with_style(style).with_switch_visuals(switch_visuals)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_presets_have_readable_distinct_text() {
        fn luminance(color: Rgba) -> f32 {
            let linear = |channel: f32| {
                if channel <= 0.04045 {
                    channel / 12.92
                } else {
                    ((channel + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(color.0) + 0.7152 * linear(color.1) + 0.0722 * linear(color.2)
        }
        fn contrast(a: Rgba, b: Rgba) -> f32 {
            let a = luminance(a);
            let b = luminance(b);
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        }
        for preset in [
            EvangelionPreset::Original,
            EvangelionPreset::Modern,
            EvangelionPreset::Mono,
        ] {
            for kind in [ThemeKind::Dark, ThemeKind::Light] {
                let palette = EvangelionPalette::preset(preset, kind);
                assert_ne!(palette.background, palette.text);
                assert_ne!(palette.surface, palette.border);
                assert!(contrast(palette.text, palette.surface) >= 4.5);
                assert!(contrast(palette.muted, palette.surface) >= 4.5);
            }
        }
    }

    #[test]
    fn nonfinite_configuration_does_not_pollute_style() {
        let theme = EvangelionTheme::default()
            .with_density(f32::NAN)
            .with_font_scale(f32::INFINITY)
            .with_border_width(f32::NAN);
        assert_eq!(theme.density, 1.0);
        assert_eq!(theme.font_scale, 1.0);
        assert_eq!(theme.border_width, 1.0);
    }
}
