//! Scoped, native BBUI interpretations of the Eva UI visual language.
//!
//! An [`EvaTheme`] is passed to a subtree or an individual widget. It
//! never replaces the application's global [`bbui_style::Theme`]. Values and
//! actions remain owned by the host application.

use bbui_layout::{UiEdges, UiLayoutMode, UiLayoutNode, UiLength};
use bbui_render::{ClipRect, Primitive};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bbui_text::UiFontFace;

use crate::{
    ProgressCorners, ProgressFill, ProgressStyle, SwitchGlow, SwitchGradient, SwitchOutline,
    SwitchStateColors, SwitchVisuals, UiBorderEffect, UiEdgeGlow, UiVisualEffects, WidgetNode,
    WidgetSpec,
};

mod registered;

// Keep explicitly changed color roles when a host swaps a scoped preset.
// Unmodified roles follow the new theme. This runs only in set_theme, never
// during a host-clocked paint or animation frame.
macro_rules! rebase_theme_colors {
    ($current:expr, $old:expr, $new:expr; $($field:ident),+ $(,)?) => {{
        let current = $current;
        let old = $old;
        let mut next = $new;
        $(if current.$field != old.$field { next.$field = current.$field; })+
        next
    }};
}
pub(crate) use rebase_theme_colors;

#[cfg(test)]
mod theme_swap_tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn cached_colors_follow_theme_changes_and_keep_overrides() {
        let old = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let new = EvaTheme::new(EvaPreset::Modern, ThemeKind::Light);
        let custom = Rgba(0.17, 0.31, 0.53, 1.0);

        let (topology, _) =
            system_map::system_map_triad(system_map::MapAlert::Standby, &[]).expect("valid map");
        let mut map = system_map::EvaSystemMap::new(
            old.clone(),
            topology,
            system_map::MapLayout::Auto,
            false,
        );
        map.colors.text = custom;
        map.set_theme(new.clone());
        assert_eq!(map.theme(), &new);
        assert_eq!(map.colors.text, custom);
        assert_eq!(
            map.colors.background,
            system_map::MapColors::from_theme(&new).background
        );

        let graph = Arc::new(flow::FlowGraph::new(vec![], vec![]).expect("valid graph"));
        let mut flow = flow::EvaLogicFlow::new(old.clone(), graph);
        flow.colors.text = custom;
        flow.set_theme(new.clone());
        assert_eq!(flow.theme(), &new);
        assert_eq!(flow.colors.text, custom);
        assert_eq!(
            flow.colors.background,
            flow::FlowColors::from_theme(&new).background
        );

        let mut connectors = connectors::EvaConnectors::new(old.clone());
        connectors.colors.text = custom;
        connectors.set_theme(new.clone());
        assert_eq!(connectors.theme(), &new);
        assert_eq!(connectors.colors.text, custom);
        assert_eq!(
            connectors.colors.background,
            connectors::ConnectorColors::from_theme(&new).background
        );

        let mut hex = hex_field::EvaHexField::new(old.clone());
        hex.colors.text = custom;
        hex.set_theme(new.clone());
        assert_eq!(hex.theme(), &new);
        assert_eq!(hex.colors.text, custom);
        assert_eq!(
            hex.colors.background,
            hex_field::HexFieldColors::from_theme(&new).background
        );

        let mut waveform = waveform::EvaWaveform::new(old.clone());
        waveform.colors.scale = custom;
        waveform.set_theme(new.clone());
        assert_eq!(waveform.theme(), &new);
        assert_eq!(waveform.colors.scale, custom);
        assert_eq!(
            waveform.colors.background,
            waveform::WaveformColors::from_theme(&new).background
        );

        let mut solenoid = solenoid::EvaSolenoidGraph::new(old);
        solenoid.colors.marker = custom;
        solenoid.set_theme(new.clone());
        assert_eq!(solenoid.theme(), &new);
        assert_eq!(solenoid.colors.marker, custom);
        assert_eq!(
            solenoid.colors.frame,
            solenoid::SolenoidColors::from_theme(&new).frame
        );
    }

    #[test]
    fn status_plate_foreground_override_reaches_both_labels() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let color = Rgba(0.17, 0.31, 0.53, 1.0);
        let plate = status_plate(
            &theme,
            "status",
            "ready",
            EvaTone::Live,
            &EvaVisuals {
                foreground: Some(color),
                ..Default::default()
            },
        );
        for child in &plate.children {
            assert_eq!(
                child
                    .style
                    .as_ref()
                    .and_then(|style| style.0.get(&UiStyleProperty::Foreground)),
                Some(&UiStyleValue::Color(color)),
            );
        }
    }
}

pub mod cards;
pub mod charts;
pub mod connectors;
pub mod controls;
pub mod disclosures;
pub mod display;
pub mod flow;
pub(crate) mod fonts;
pub mod hex_field;
pub mod signals;
pub mod solenoid;
pub mod system_map;
pub mod telemetry;
pub mod waveform;

/// The three visual systems from the reference, with the same widget behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EvaPreset {
    #[default]
    Original,
    Modern,
    Mono,
}

/// Source font roles. Modern and Mono intentionally map the display roles to Geist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvaFontRole {
    Body,
    Action,
    Mincho,
    Display,
    Serif,
    Mono,
    Wide,
    Typewriter,
    TypewriterBold,
}

/// Registered source faces, overridable for host typography.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaTypography {
    pub body: UiFontFace,
    pub action: UiFontFace,
    pub mincho: UiFontFace,
    pub display: UiFontFace,
    pub serif: UiFontFace,
    pub mono: UiFontFace,
    pub wide: UiFontFace,
    pub typewriter: UiFontFace,
    pub typewriter_bold: UiFontFace,
}

impl EvaTypography {
    pub fn preset(preset: EvaPreset) -> Self {
        match preset {
            EvaPreset::Original => Self {
                body: UiFontFace::new(fonts::BARLOW_MEDIUM, 500),
                action: UiFontFace::new(fonts::BARLOW_BOLD, 700),
                mincho: UiFontFace::new(fonts::MINCHO, 800),
                display: UiFontFace::new(fonts::LEAGUE_GOTHIC, 400),
                serif: UiFontFace::new(fonts::NEWSREADER, 700),
                mono: UiFontFace::new(fonts::SHARE_TECH_MONO, 400),
                wide: UiFontFace::new(fonts::ARCHIVO, 500),
                typewriter: UiFontFace::new(fonts::COURIER_REGULAR, 400),
                typewriter_bold: UiFontFace::new(fonts::COURIER_BOLD, 700),
            },
            EvaPreset::Modern | EvaPreset::Mono => {
                let geist = UiFontFace::new(fonts::GEIST, 400);
                let geist_heading = UiFontFace::new(fonts::GEIST, 600);
                let geist_mono = UiFontFace::new(fonts::GEIST_MONO, 400);
                Self {
                    body: geist.clone(),
                    action: geist_heading.clone(),
                    mincho: UiFontFace::new(fonts::MINCHO, 800),
                    display: geist_heading.clone(),
                    serif: geist_heading,
                    mono: geist_mono.clone(),
                    wide: UiFontFace::new(fonts::GEIST, 500),
                    typewriter: geist_mono.clone(),
                    typewriter_bold: geist_mono,
                }
            }
        }
    }

    pub fn face(&self, role: EvaFontRole) -> &UiFontFace {
        match role {
            EvaFontRole::Body => &self.body,
            EvaFontRole::Action => &self.action,
            EvaFontRole::Mincho => &self.mincho,
            EvaFontRole::Display => &self.display,
            EvaFontRole::Serif => &self.serif,
            EvaFontRole::Mono => &self.mono,
            EvaFontRole::Wide => &self.wide,
            EvaFontRole::Typewriter => &self.typewriter,
            EvaFontRole::TypewriterBold => &self.typewriter_bold,
        }
    }
}

/// Semantic colors shared across controls, overlays, and telemetry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvaPalette {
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

impl EvaPalette {
    pub fn preset(preset: EvaPreset, kind: ThemeKind) -> Self {
        match (preset, kind) {
            (EvaPreset::Original, ThemeKind::Dark) => Self {
                background: rgb(0x060405),
                surface: rgb(0x0b0607),
                raised: rgb(0x12090a),
                text: rgb(0xf4e8dc),
                muted: rgb(0xf4e8dc).with_alpha(0.62),
                border: rgb(0xf08724).with_alpha(0.5),
                live: rgb(0xf08724),
                nominal: rgb(0x5ee39b),
                caution: rgb(0xf08724),
                danger: rgb(0xe31c18),
                secondary: rgb(0x4c96ff),
                focus: rgb(0xf08724),
                grid: rgb(0xf08724).with_alpha(0.24),
            },
            (EvaPreset::Modern, ThemeKind::Dark) => Self {
                background: rgb(0x09090b),
                surface: rgb(0x0f0f12),
                raised: rgb(0x18181b),
                text: rgb(0xfafafa),
                muted: rgb(0x9f9fa9),
                border: rgb(0xffffff).with_alpha(0.15),
                live: rgb(0xd5b465),
                nominal: rgb(0x9f9fa9),
                caution: rgb(0xd5b465).mix(rgb(0xe0361c), 0.5),
                danger: rgb(0xe0361c),
                secondary: rgb(0x5a69c4),
                focus: rgb(0xd5b465),
                grid: rgb(0x27272a),
            },
            (EvaPreset::Mono, ThemeKind::Dark) => Self {
                background: rgb(0x0a0a0a),
                surface: rgb(0x0e0e0e),
                raised: rgb(0x171717),
                text: rgb(0xffffff),
                muted: rgb(0xa1a1a1),
                border: rgb(0xffffff).with_alpha(0.16),
                live: rgb(0xe9e9e9),
                nominal: rgb(0x9c9c9c),
                caution: rgb(0xc8c8c8),
                danger: rgb(0xffffff),
                secondary: rgb(0x7a7a7a),
                focus: rgb(0xffffff),
                grid: rgb(0x262626),
            },
            (EvaPreset::Original, ThemeKind::Light) => Self {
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
            (EvaPreset::Modern, ThemeKind::Light) => Self {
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
            (EvaPreset::Mono, ThemeKind::Light) => Self {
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
pub enum EvaTone {
    #[default]
    Neutral,
    Live,
    Nominal,
    Caution,
    Danger,
    Secondary,
}

impl EvaPalette {
    pub fn tone(self, tone: EvaTone) -> Rgba {
        match tone {
            EvaTone::Neutral => self.text,
            EvaTone::Live => self.live,
            EvaTone::Nominal => self.nominal,
            EvaTone::Caution => self.caution,
            EvaTone::Danger => self.danger,
            EvaTone::Secondary => self.secondary,
        }
    }
}

/// Scoped style and motion choices. Set `palette` to customize all semantic colors.
#[derive(Debug, Clone, PartialEq)]
pub struct EvaTheme {
    pub preset: EvaPreset,
    pub kind: ThemeKind,
    pub palette: EvaPalette,
    pub typography: EvaTypography,
    pub font_scale: f32,
    pub density: f32,
    pub corner_radius: f32,
    pub border_width: f32,
    pub glow_strength: f32,
}

impl EvaTheme {
    pub fn new(preset: EvaPreset, kind: ThemeKind) -> Self {
        Self {
            preset,
            kind,
            palette: EvaPalette::preset(preset, kind),
            typography: EvaTypography::preset(preset),
            font_scale: 1.0,
            density: 1.0,
            corner_radius: 0.0,
            border_width: 1.0,
            glow_strength: 0.0,
        }
    }

    pub fn with_palette(mut self, palette: EvaPalette) -> Self {
        self.palette = palette;
        self
    }

    pub fn with_typography(mut self, typography: EvaTypography) -> Self {
        self.typography = typography;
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

impl Default for EvaTheme {
    fn default() -> Self {
        Self::new(EvaPreset::Original, ThemeKind::Dark)
    }
}

/// Per-widget colors; unspecified roles inherit the scoped theme.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EvaVisuals {
    pub foreground: Option<Rgba>,
    pub background: Option<Rgba>,
    pub border: Option<Rgba>,
    pub accent: Option<Rgba>,
    pub gradient: Vec<Rgba>,
    pub glow_strength: Option<f32>,
}

impl EvaVisuals {
    fn color_or(value: Option<Rgba>, fallback: Rgba) -> Rgba {
        value.unwrap_or(fallback)
    }
}

/// Consistent framed surface used by cards, readouts, and overlay content.
pub fn plate(
    theme: &EvaTheme,
    tone: EvaTone,
    children: impl IntoIterator<Item = WidgetNode>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let foreground = EvaVisuals::color_or(visuals.foreground, theme.palette.text);
    let background = EvaVisuals::color_or(visuals.background, theme.palette.surface);
    let border = EvaVisuals::color_or(visuals.border, theme.palette.tone(tone));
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
    if glow > 0.0 && tone != EvaTone::Neutral {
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
    theme: &EvaTheme,
    label: impl Into<String>,
    value: impl Into<String>,
    tone: EvaTone,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let label = label.into();
    let value = value.into();
    let color = visuals
        .foreground
        .or(visuals.accent)
        .unwrap_or(theme.palette.tone(tone));
    let mut eyebrow = UiInlineStyle::default();
    eyebrow.set(UiStyleProperty::Foreground, UiStyleValue::Color(color));
    eyebrow.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(11.0 * theme.font_scale),
    );
    let mut number = UiInlineStyle::default();
    number.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(visuals.foreground.unwrap_or(theme.palette.text)),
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

/// Reuses BBUI's progress geometry while applying scoped Eva styling.
pub fn progress(theme: &EvaTheme, value: f32, tone: EvaTone, visuals: &EvaVisuals) -> WidgetNode {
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
        ..Default::default()
    };
    WidgetNode::progress(value)
        .with_progress_style(style)
        .with_width(UiLength::Fill(1.0))
}

/// Native switch behavior with state-aware border and glow visuals.
pub fn switch(
    theme: &EvaTheme,
    label: impl Into<String>,
    checked: bool,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let fui = theme.preset != EvaPreset::Original;
    let on = visuals.accent.unwrap_or(if fui {
        theme.palette.live
    } else {
        theme.palette.nominal
    });
    let off_track = visuals.background.unwrap_or(if fui {
        Rgba::TRANSPARENT
    } else {
        theme.palette.background
    });
    let on_track = if fui { on } else { on.with_alpha(0.22) };
    let off_border = visuals.border.unwrap_or(if fui {
        theme.palette.border
    } else {
        theme.palette.live
    });
    let on_border = visuals.border.unwrap_or(on);
    let off_thumb = visuals.foreground.unwrap_or(if fui {
        theme.palette.muted
    } else {
        theme.palette.live
    });
    let on_thumb = visuals
        .foreground
        .unwrap_or(if fui { theme.palette.surface } else { on });
    let track_gradient = if visuals.gradient.is_empty() {
        SwitchGradient::both([off_track], [on_track])
    } else {
        SwitchGradient::both([off_track], visuals.gradient.iter().copied())
    };
    let thumb_gradient = if visuals.gradient.is_empty() {
        SwitchGradient::both([off_thumb], [on_thumb])
    } else {
        SwitchGradient::both([off_thumb], visuals.gradient.iter().copied())
    };
    let track_outline = if visuals.gradient.is_empty() {
        SwitchOutline::new(
            SwitchStateColors::both(off_border, on_border),
            theme.border_width.max(1.0),
        )
    } else {
        SwitchOutline::gradient(
            SwitchGradient::both([off_border], visuals.gradient.iter().copied()),
            theme.border_width.max(1.0),
        )
    };
    let mut switch_visuals = SwitchVisuals {
        track_gradient: Some(track_gradient),
        thumb_gradient: Some(thumb_gradient),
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
        UiStyleValue::Color(off_track),
    );
    style.set(
        UiStyleProperty::SwitchThumbColor,
        UiStyleValue::Color(off_thumb),
    );
    let node = if theme.corner_radius == 0.0 {
        WidgetNode::switch_square(label, checked)
    } else {
        WidgetNode::switch(label, checked)
    };
    node.with_style(style)
        .with_switch_visuals(switch_visuals)
        .with_width(UiLength::Px(44.0 * theme.density))
        .with_height(UiLength::Px(22.0 * theme.density))
}

/// Full-width source switch row. The whole row is the native switch hit target.
pub fn switch_row(
    theme: &EvaTheme,
    label: impl Into<String>,
    checked: bool,
    visuals: &EvaVisuals,
) -> WidgetNode {
    switch_row_with_japanese(theme, label, None, checked, visuals)
}

/// Source switch row with an optional Japanese subtitle in the same hit target.
pub fn switch_row_with_japanese(
    theme: &EvaTheme,
    label: impl Into<String>,
    japanese: Option<&str>,
    checked: bool,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let label = label.into();
    let mut node = switch(theme, label.clone(), checked, visuals);
    node.spec = WidgetSpec::Checkbox {
        label: label.clone(),
        checked,
    };
    let fui = theme.preset != EvaPreset::Original;
    let mut style = node.style.take().unwrap_or_default();
    style.set(
        UiStyleProperty::Background,
        UiStyleValue::Color(visuals.background.unwrap_or(if fui {
            theme.palette.raised
        } else {
            theme.palette.surface
        })),
    );
    style.set(
        UiStyleProperty::BorderColor,
        UiStyleValue::Color(visuals.border.unwrap_or(if fui {
            Rgba::TRANSPARENT
        } else {
            theme.palette.border
        })),
    );
    style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(if fui { 1.0 } else { 1.5 } * theme.density),
    );
    style.set(
        UiStyleProperty::CornerRadius,
        UiStyleValue::Scalar(theme.corner_radius),
    );
    style.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(visuals.foreground.unwrap_or(theme.palette.text)),
    );
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(14.0 * theme.font_scale),
    );
    let mut node = node
        .with_role(if theme.corner_radius == 0.0 {
            "switch-row-square"
        } else {
            "switch-row"
        })
        .with_style(style)
        .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
        .with_letter_spacing(0.56 * theme.font_scale)
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(
            if japanese.is_some() { 52.0 } else { 45.0 } * theme.density,
        ))
        .with_accessible_name(
            japanese.map_or_else(|| label.clone(), |mark| format!("{label} {mark}")),
        );
    if let Some(mark) = japanese {
        let mut layout = UiLayoutNode::leaf(UiLength::Auto, UiLength::Px(13.0 * theme.density));
        layout.translation = [12.0 * theme.density, 27.0 * theme.density];
        layout.z_index = 20;
        let mut style = UiInlineStyle::default();
        style.set(
            UiStyleProperty::Foreground,
            UiStyleValue::Color(theme.palette.muted),
        );
        style.set(
            UiStyleProperty::FontSize,
            UiStyleValue::Scalar(11.0 * theme.font_scale),
        );
        let mut row_layout = node.layout.unwrap_or_default();
        row_layout.mode = UiLayoutMode::Overlay;
        row_layout.size.width = UiLength::Fill(1.0);
        row_layout.size.height = UiLength::Px(52.0 * theme.density);
        node = node.with_layout(row_layout);
        node = node.with_child(
            WidgetNode::label(mark)
                .with_role("presentation")
                .with_hit_test_excluded()
                .with_style(style)
                .with_font_face(theme.typography.face(EvaFontRole::Mincho).clone())
                .with_layout(layout),
        );
    }
    node
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_switch_uses_mint_on_state_and_shared_gradient_override() {
        use crate::UiEffectColor;
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let node = switch(&theme, "ARM", true, &EvaVisuals::default());
        assert_eq!(node.layout.unwrap().size.width, UiLength::Px(44.0));
        assert_eq!(node.layout.unwrap().size.height, UiLength::Px(22.0));
        let effects = node.component::<SwitchVisuals>().cloned().unwrap();
        assert_eq!(
            effects.track_gradient.unwrap().on,
            vec![UiEffectColor::Fixed(theme.palette.nominal.with_alpha(0.22))]
        );
        assert_eq!(
            effects.thumb_gradient.unwrap().on,
            vec![UiEffectColor::Fixed(theme.palette.nominal)]
        );
        let colors = [rgb(0xe64c20), rgb(0xf1c14a)];
        let visuals = EvaVisuals {
            gradient: colors.to_vec(),
            ..Default::default()
        };
        let effects = switch(&theme, "ARM", true, &visuals)
            .component::<SwitchVisuals>()
            .cloned()
            .unwrap();
        let expected = colors.map(UiEffectColor::Fixed).to_vec();
        assert_eq!(effects.track_gradient.unwrap().on, expected);
        assert_eq!(effects.thumb_gradient.unwrap().on, expected);
        let modern = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
        let effects = switch(&modern, "ARM", true, &EvaVisuals::default())
            .component::<SwitchVisuals>()
            .cloned()
            .unwrap();
        assert_eq!(
            effects.track_gradient.unwrap().on,
            vec![UiEffectColor::Fixed(modern.palette.live)]
        );
        assert_eq!(
            effects.thumb_gradient.unwrap().on,
            vec![UiEffectColor::Fixed(modern.palette.surface)]
        );
    }

    #[test]
    fn source_switch_row_keeps_one_native_checkbox_hit_target() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let row = switch_row(&theme, "POWER", true, &EvaVisuals::default());
        assert_eq!(row.role.as_deref(), Some("switch-row-square"));
        assert_eq!(row.layout.unwrap().size.height, UiLength::Px(45.0));
        assert!(row.children.is_empty());
        assert_eq!(row.accessible_name.as_deref(), Some("POWER"));
        assert!(matches!(
            row.spec,
            WidgetSpec::Checkbox { label, checked } if label == "POWER" && checked
        ));
    }

    #[test]
    fn bilingual_switch_row_keeps_one_native_target_and_excludes_subtitle_hit_testing() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let row = switch_row_with_japanese(
            &theme,
            "POWER CIRCUIT",
            Some("電源回路"),
            true,
            &EvaVisuals::default(),
        );
        assert!(matches!(
            row.spec,
            WidgetSpec::Checkbox { checked: true, .. }
        ));
        assert_eq!(
            row.accessible_name.as_deref(),
            Some("POWER CIRCUIT 電源回路")
        );
        assert_eq!(row.layout.unwrap().size.height, UiLength::Px(52.0));
        assert_eq!(row.children.len(), 1);
        assert!(row.children[0].hit_test_exclude);
        assert_eq!(row.children[0].role.as_deref(), Some("presentation"));
    }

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
        for preset in [EvaPreset::Original, EvaPreset::Modern, EvaPreset::Mono] {
            for kind in [ThemeKind::Dark, ThemeKind::Light] {
                let palette = EvaPalette::preset(preset, kind);
                assert_ne!(palette.background, palette.text);
                assert_ne!(palette.surface, palette.border);
                assert!(contrast(palette.text, palette.surface) >= 4.5);
                assert!(contrast(palette.muted, palette.surface) >= 4.5);
            }
        }
    }

    #[test]
    fn nonfinite_configuration_does_not_pollute_style() {
        let theme = EvaTheme::default()
            .with_density(f32::NAN)
            .with_font_scale(f32::INFINITY)
            .with_border_width(f32::NAN);
        assert_eq!(theme.density, 1.0);
        assert_eq!(theme.font_scale, 1.0);
        assert_eq!(theme.border_width, 1.0);
    }

    #[test]
    fn dark_preset_tokens_match_published_eva_css() {
        let original = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        assert_eq!(original.palette.background, rgb(0x060405));
        assert_eq!(original.palette.live, rgb(0xf08724));
        assert_eq!(original.palette.nominal, rgb(0x5ee39b));
        assert_eq!(original.palette.danger, rgb(0xe31c18));
        let modern = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
        assert_eq!(modern.palette.background, rgb(0x09090b));
        assert_eq!(modern.palette.live, rgb(0xd5b465));
        assert_eq!(modern.palette.danger, rgb(0xe0361c));
        assert_eq!(modern.palette.secondary, rgb(0x5a69c4));
        assert_eq!(modern.corner_radius, 0.0);
        let mono = EvaTheme::new(EvaPreset::Mono, ThemeKind::Dark);
        assert_eq!(mono.palette.background, rgb(0x0a0a0a));
        assert_eq!(mono.palette.live, rgb(0xe9e9e9));
        assert_eq!(mono.palette.secondary, rgb(0x7a7a7a));
    }

    #[test]
    fn typography_roles_resolve_to_shipped_font_assets_and_can_be_overridden() {
        for preset in [EvaPreset::Original, EvaPreset::Modern, EvaPreset::Mono] {
            let typography = EvaTypography::preset(preset);
            assert_eq!(typography.mincho.family, fonts::MINCHO);
            assert_eq!(typography.mincho.weight, 800);
            for role in [
                EvaFontRole::Body,
                EvaFontRole::Action,
                EvaFontRole::Mincho,
                EvaFontRole::Display,
                EvaFontRole::Serif,
                EvaFontRole::Mono,
                EvaFontRole::Wide,
                EvaFontRole::Typewriter,
                EvaFontRole::TypewriterBold,
            ] {
                assert!(typography.face(role).family.starts_with("BBUI Eva "));
                assert!((1..=1000).contains(&typography.face(role).weight));
            }
        }
        let mut custom = EvaTypography::preset(EvaPreset::Original);
        custom.action = UiFontFace::new("Custom Action", 650);
        let theme = EvaTheme::default().with_typography(custom);
        assert_eq!(
            theme.typography.face(EvaFontRole::Action),
            &UiFontFace::new("Custom Action", 650)
        );
    }
}
