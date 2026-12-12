//! Window overlays styled with a scoped Evangelion palette.

use bevy::ecs::entity::Entity;

use bbui_core::UiLiveRegion;
use bbui_layout::{UiAlign, UiEdges, UiJustify, UiLayoutNode, UiLength};
use bbui_motion::MotionCurve;
use bbui_render::{ClipRect, Primitive};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bbui_widgets::{
    UiBorderEffect, UiVisualEffects, WidgetNode,
    evangelion::{
        EvangelionFontRole, EvangelionPalette, EvangelionPreset, EvangelionTheme, EvangelionTone,
        EvangelionVisuals, plate,
    },
    menus::MenuEntry,
};

use crate::{
    modal::{ModalAction, ModalDialog, ModalDialogAppearance},
    toasts::{ToastAppearance, ToastCenter, ToastOverlayAppearance},
};

mod alert_flash_source;
pub use alert_flash_source::*;
mod emergency_source;
pub use emergency_source::*;

fn colored_style(
    theme: &EvangelionTheme,
    foreground: Rgba,
    background: Rgba,
    border: Rgba,
) -> UiInlineStyle {
    let mut style = UiInlineStyle::default();
    style.set(UiStyleProperty::Foreground, UiStyleValue::Color(foreground));
    style.set(UiStyleProperty::Background, UiStyleValue::Color(background));
    style.set(UiStyleProperty::BorderColor, UiStyleValue::Color(border));
    style.set(
        UiStyleProperty::AccentColor,
        UiStyleValue::Color(theme.palette.live),
    );
    style.set(
        UiStyleProperty::FocusColor,
        UiStyleValue::Color(theme.palette.focus),
    );
    style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(theme.border_width),
    );
    style.set(
        UiStyleProperty::CornerRadius,
        UiStyleValue::Scalar(theme.corner_radius),
    );
    style
}

fn surface_paint(theme: &EvangelionTheme, color: Rgba) -> Primitive {
    Primitive::RoundedRect {
        rect: ClipRect {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        },
        radius: theme.corner_radius,
        color,
    }
}

pub fn dialog_appearance(
    theme: &EvangelionTheme,
    tone: EvangelionTone,
    visuals: &EvangelionVisuals,
) -> ModalDialogAppearance {
    let background = visuals.background.unwrap_or(theme.palette.surface);
    let border = visuals.border.unwrap_or(theme.palette.tone(tone));
    let foreground = visuals.foreground.unwrap_or(theme.palette.text);
    let mut appearance = ModalDialogAppearance {
        backdrop_style: colored_style(
            theme,
            foreground,
            Rgba(0.016, 0.008, 0.012, 0.84),
            Rgba::TRANSPARENT,
        ),
        backdrop_paint: Some(surface_paint(theme, Rgba(0.016, 0.008, 0.012, 0.84))),
        card_style: colored_style(theme, foreground, background, border),
        card_paint: Some(surface_paint(theme, background)),
        padding: UiEdges::all(22.0 * theme.density),
        gap: 12.0 * theme.density,
        ..Default::default()
    };
    appearance
        .card_style
        .set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_002));
    appearance.card_effects = Some(UiVisualEffects::default().with_border(
        if visuals.gradient.is_empty() {
            UiBorderEffect::solid(border, theme.border_width, theme.corner_radius)
        } else {
            UiBorderEffect::gradient(
                visuals.gradient.iter().copied(),
                theme.border_width,
                theme.corner_radius,
            )
        },
    ));
    let mut content_style = colored_style(theme, foreground, background, border);
    content_style.set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_004));
    appearance.content_style = content_style;
    appearance.title_style = colored_style(theme, border, background, border);
    appearance.title_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(22.0 * theme.font_scale),
    );
    appearance.title_font_face = Some(theme.typography.face(EvangelionFontRole::Action).clone());
    appearance.message_style = colored_style(theme, theme.palette.muted, background, border);
    appearance.message_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(12.5 * theme.font_scale),
    );
    appearance.message_font_face = Some(theme.typography.face(EvangelionFontRole::Mono).clone());
    appearance.action_style = colored_style(theme, foreground, theme.palette.raised, border);
    appearance
        .action_style
        .set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_004));
    appearance
}

/// Native modal lifecycle, focus trap, Escape handling, and host action IDs.
pub fn dialog(
    theme: &EvangelionTheme,
    title: impl Into<String>,
    message: impl Into<String>,
    actions: Vec<ModalAction>,
    visuals: &EvangelionVisuals,
) -> ModalDialog {
    ModalDialog::new(title, message, actions).with_appearance(dialog_appearance(
        theme,
        EvangelionTone::Live,
        visuals,
    ))
}

/// Destructive confirmation with the same native focus and action behavior.
pub fn alert_dialog(
    theme: &EvangelionTheme,
    title: impl Into<String>,
    message: impl Into<String>,
    actions: Vec<ModalAction>,
    visuals: &EvangelionVisuals,
) -> ModalDialog {
    let mut appearance = dialog_appearance(theme, EvangelionTone::Danger, visuals);
    let danger = visuals.accent.unwrap_or(theme.palette.danger);
    if let Some(last) = actions.last() {
        let mut destructive = colored_style(theme, theme.palette.background, danger, danger);
        destructive.set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_004));
        appearance
            .action_styles
            .insert(last.id.clone(), destructive);
    }
    ModalDialog::new(title, message, actions).with_appearance(appearance)
}

/// Reuses the existing toast queue and motion; only the visual contract changes.
pub fn toast_appearance(theme: &EvangelionTheme, visuals: &EvangelionVisuals) -> ToastAppearance {
    let mut appearance = ToastAppearance::default();
    let background = visuals.background.unwrap_or(theme.palette.surface);
    let border = visuals.border.unwrap_or(theme.palette.border);
    appearance.center_style = colored_style(theme, theme.palette.text, background, border);
    appearance.card_style = colored_style(theme, theme.palette.text, background, border);
    appearance.card_paint = Some(surface_paint(theme, background));
    appearance.card_padding = UiEdges::all(10.0 * theme.density);
    appearance.card_gap = 5.0 * theme.density;
    appearance.title_style = colored_style(theme, theme.palette.text, background, border);
    appearance.message_style = colored_style(theme, theme.palette.muted, background, border);
    appearance.dismiss_style =
        colored_style(theme, theme.palette.text, theme.palette.raised, border);
    appearance.empty_style = colored_style(theme, theme.palette.muted, background, border);
    for (style, tone) in [
        (&mut appearance.info_style, EvangelionTone::Secondary),
        (&mut appearance.success_style, EvangelionTone::Nominal),
        (&mut appearance.warning_style, EvangelionTone::Caution),
        (&mut appearance.error_style, EvangelionTone::Danger),
    ] {
        style.set(
            UiStyleProperty::Foreground,
            UiStyleValue::Color(theme.palette.tone(tone)),
        );
    }
    appearance.severity_borders = true;
    let effect = |tone: EvangelionTone| {
        let border = visuals.border.unwrap_or(theme.palette.tone(tone));
        UiVisualEffects::default().with_border(if visuals.gradient.is_empty() {
            UiBorderEffect::solid(border, theme.border_width, theme.corner_radius)
        } else {
            UiBorderEffect::gradient(
                visuals.gradient.iter().copied(),
                theme.border_width,
                theme.corner_radius,
            )
        })
    };
    appearance.info_effects = Some(effect(EvangelionTone::Secondary));
    appearance.success_effects = Some(effect(EvangelionTone::Nominal));
    appearance.warning_effects = Some(effect(EvangelionTone::Caution));
    appearance.error_effects = Some(effect(EvangelionTone::Danger));
    appearance
}

pub fn toast_view(
    center: &ToastCenter,
    window: Entity,
    theme: &EvangelionTheme,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    center.view_with(window, &toast_appearance(theme, visuals))
}

pub fn floating_toast_view(
    center: &mut ToastCenter,
    window: Entity,
    content: WidgetNode,
    theme: &EvangelionTheme,
    visuals: &EvangelionVisuals,
    overlay: &ToastOverlayAppearance,
) -> WidgetNode {
    center.floating_view(window, content, &toast_appearance(theme, visuals), overlay)
}

pub fn popover(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    entries: impl IntoIterator<Item = MenuEntry>,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let background = visuals.background.unwrap_or(theme.palette.surface);
    let border = visuals.border.unwrap_or(theme.palette.live);
    WidgetNode::popover(label, entries).with_style(colored_style(
        theme,
        theme.palette.text,
        background,
        border,
    ))
}

pub fn tooltip(
    theme: &EvangelionTheme,
    text: impl Into<String>,
    child: WidgetNode,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let background = visuals.background.unwrap_or(theme.palette.raised);
    let border = visuals.border.unwrap_or(theme.palette.border);
    let child = if child.style.is_none() {
        child.with_style(colored_style(theme, theme.palette.text, background, border))
    } else {
        child
    };
    WidgetNode::tooltip(text, child).with_style(colored_style(
        theme,
        theme.palette.text,
        background,
        border,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlarmLevel {
    Alert,
    Danger,
    Emergency,
}

impl AlarmLevel {
    pub fn tone(self) -> EvangelionTone {
        match self {
            Self::Alert => EvangelionTone::Caution,
            Self::Danger | Self::Emergency => EvangelionTone::Danger,
        }
    }
}

/// Host-controlled full-screen alert. Hosts may animate its entrance through BBUI motion.
pub fn alert_flash(
    theme: &EvangelionTheme,
    level: AlarmLevel,
    title: impl Into<String>,
    detail: impl Into<String>,
    visible: bool,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    if !visible {
        return WidgetNode::column([]);
    }
    let title = title.into();
    let detail = detail.into();
    let tone = level.tone();
    let accent = visuals.accent.unwrap_or(theme.palette.tone(tone));
    let mut title_style = colored_style(theme, accent, theme.palette.surface, accent);
    title_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(42.0 * theme.font_scale),
    );
    let mut detail_style = colored_style(theme, theme.palette.text, theme.palette.surface, accent);
    detail_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(17.0 * theme.font_scale),
    );
    plate(
        theme,
        tone,
        [
            WidgetNode::label(title.clone())
                .with_style(title_style)
                .with_height(UiLength::Px(56.0 * theme.font_scale)),
            WidgetNode::label(detail.clone())
                .with_style(detail_style)
                .with_height(UiLength::Px(28.0 * theme.font_scale)),
        ],
        visuals,
    )
    .with_role("alert")
    .with_accessible_name(format!("{title}: {detail}"))
    .with_live_region(UiLiveRegion::assertive().atomic())
    .with_width(UiLength::Fill(1.0))
    .with_height(UiLength::Fill(1.0))
}

/// Published emergency tile tone. Grey is distinct from the alarm wall's danger state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmergencyHexTone {
    #[default]
    Red,
    Amber,
    Grey,
}

/// Source tile variants. `strike_progress` is a host-clocked one-shot value: `Some(0)`
/// starts the overexposed strike and `Some(1)` settles on the normal fill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmergencyHexOptions {
    pub tone: EmergencyHexTone,
    pub size: f32,
    pub lit: bool,
    pub strike_progress: Option<f32>,
    pub grain: f32,
    pub decorative: bool,
}

impl Default for EmergencyHexOptions {
    fn default() -> Self {
        Self {
            tone: EmergencyHexTone::Red,
            size: 200.0,
            lit: false,
            strike_progress: None,
            grain: 0.26,
            decorative: false,
        }
    }
}

/// Sample the published 220 ms one-shot strike curve from host-owned elapsed time.
/// Reduced motion settles immediately and no clock is scheduled after the strike.
pub fn emergency_hex_strike_progress(elapsed_seconds: f32, reduced_motion: bool) -> f32 {
    if reduced_motion || !elapsed_seconds.is_finite() {
        return 1.0;
    }
    let fraction = (elapsed_seconds / 0.22).clamp(0.0, 1.0);
    MotionCurve::cubic_bezier(0.23, 1.0, 0.32, 1.0)
        .unwrap_or(MotionCurve::EaseOut)
        .sample(fraction)
}

/// Source-proportioned flat-top hexagon with GPU-painted plate and triangle marks.
pub fn emergency_hex_with(
    theme: &EvangelionTheme,
    word: impl Into<String>,
    options: EmergencyHexOptions,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let word = word.into();
    let strike_progress = options
        .strike_progress
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, 1.0));
    let grain = if options.grain.is_finite() {
        options.grain.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let size = if options.size.is_finite() {
        options.size.clamp(32.0, 2048.0)
    } else {
        200.0
    } * theme.density;
    let height = size * (3.0_f32.sqrt() * 0.5);
    let semantic_tone = match options.tone {
        EmergencyHexTone::Red => theme.palette.danger,
        EmergencyHexTone::Amber => theme.palette.caution,
        EmergencyHexTone::Grey => theme.palette.muted.with_alpha(1.0),
    };
    // The published Original tile uses brighter independent SVG colors than the
    // shell's danger/caution tokens. A custom palette still owns all three tones.
    let source_original = theme.preset == EvangelionPreset::Original
        && theme.kind == ThemeKind::Dark
        && theme.palette == EvangelionPalette::preset(theme.preset, theme.kind);
    let source_color = |hex: u32| {
        Rgba(
            ((hex >> 16) & 255) as f32 / 255.0,
            ((hex >> 8) & 255) as f32 / 255.0,
            (hex & 255) as f32 / 255.0,
            1.0,
        )
    };
    let tone = if source_original {
        source_color(match options.tone {
            EmergencyHexTone::Red => 0xff2214,
            EmergencyHexTone::Amber => 0xff9a1a,
            EmergencyHexTone::Grey => 0x9a9a9a,
        })
    } else {
        semantic_tone
    };
    let accent = visuals.accent.unwrap_or(tone).with_alpha(1.0);
    let fui = theme.preset != EvangelionPreset::Original;
    let fill = visuals.background.unwrap_or(if fui {
        accent.with_alpha(if options.lit { 0.72 } else { 0.18 })
    } else {
        accent
    });
    let outline = visuals.border.unwrap_or(if fui {
        accent.with_alpha(if options.lit { 1.0 } else { 0.7 })
    } else {
        Rgba::TRANSPARENT
    });
    let ink = if source_original {
        source_color(0x120100)
    } else {
        theme.palette.background.with_alpha(1.0)
    };
    let mark_fill = if fui {
        if options.lit {
            accent.with_alpha(0.85)
        } else {
            Rgba::TRANSPARENT
        }
    } else {
        ink
    };
    let mark_outline = if fui && !options.lit {
        accent.with_alpha(0.8)
    } else {
        Rgba::TRANSPARENT
    };
    let strike = if fui || strike_progress.is_none() {
        fill
    } else {
        if source_original {
            source_color(match options.tone {
                EmergencyHexTone::Red => 0xfff3ee,
                EmergencyHexTone::Amber => 0xffe0b0,
                EmergencyHexTone::Grey => 0xe6e6e6,
            })
        } else {
            theme.palette.text.with_alpha(1.0)
        }
    };
    let text_color = visuals.foreground.unwrap_or(if fui {
        if options.lit {
            theme.palette.text
        } else {
            accent
        }
    } else {
        ink
    });
    let mut text_style = colored_style(theme, text_color, Rgba::TRANSPARENT, Rgba::TRANSPARENT);
    text_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(if fui { 24.0 } else { 30.0 } * size / 200.0 * theme.font_scale),
    );
    let layout = UiLayoutNode {
        align_items: UiAlign::Center,
        justify_content: UiJustify::Center,
        ..Default::default()
    };
    WidgetNode::column([WidgetNode::label(word.clone())
        .with_style(text_style)
        .with_font_face(theme.typography.wide.clone())
        .with_width(UiLength::Px(size))
        .with_height(UiLength::Px(36.0 * size / 200.0 * theme.font_scale))
        .with_role("presentation")])
    .with_layout(layout)
    .with_width(UiLength::Px(size))
    .with_height(UiLength::Px(height))
    .with_paint(Primitive::HexTile {
        rect: ClipRect {
            x: 0.0,
            y: 0.0,
            width: size,
            height,
        },
        fill,
        outline,
        mark_fill,
        mark_outline,
        strike,
        border_width: if fui { 1.0 } else { 0.0 },
        grain: if fui { grain * 0.6 } else { grain },
        strike_progress: strike_progress.unwrap_or(1.0),
    })
    .with_role(if options.decorative {
        "decorative"
    } else {
        "img"
    })
    .with_accessible_name(word)
}

/// Compatibility adapter from alarm level to the source tile tone.
pub fn emergency_hex(
    theme: &EvangelionTheme,
    code: impl Into<String>,
    level: AlarmLevel,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    emergency_hex_with(
        theme,
        code,
        EmergencyHexOptions {
            tone: match level {
                AlarmLevel::Alert => EmergencyHexTone::Amber,
                AlarmLevel::Danger | AlarmLevel::Emergency => EmergencyHexTone::Red,
            },
            ..Default::default()
        },
        visuals,
    )
}

/// A bounded alarm wall assembled from host-specified emergency IDs.
pub fn emergency(
    theme: &EvangelionTheme,
    title: impl Into<String>,
    codes: impl IntoIterator<Item = String>,
    level: AlarmLevel,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let title = title.into();
    let cells = codes.into_iter().take(24).map(|code| {
        emergency_hex_with(
            theme,
            code.clone(),
            EmergencyHexOptions {
                tone: if level == AlarmLevel::Alert {
                    EmergencyHexTone::Amber
                } else {
                    EmergencyHexTone::Red
                },
                size: 108.0,
                decorative: true,
                ..Default::default()
            },
            visuals,
        )
        .with_key(code)
    });
    plate(
        theme,
        level.tone(),
        [
            WidgetNode::label(title.clone())
                .with_accessible_name(&title)
                .with_live_region(UiLiveRegion::assertive().atomic()),
            WidgetNode::responsive_grid(108, 6, cells),
        ],
        visuals,
    )
    .with_role("alert")
}

#[cfg(test)]
mod tests {
    use super::*;
    use bbui_style::ThemeKind;
    use bbui_widgets::evangelion::EvangelionPreset;

    #[test]
    fn emergency_wall_is_bounded_and_keyed() {
        let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
        let node = emergency(
            &theme,
            "EMERGENCY",
            (0..30).map(|index| format!("UNIT-{index}")),
            AlarmLevel::Emergency,
            &EvangelionVisuals::default(),
        );
        assert_eq!(node.children[1].children.len(), 24);
        assert_eq!(node.children[1].children[0].key.as_deref(), Some("UNIT-0"));
        assert_eq!(
            node.children[1].children[0].role.as_deref(),
            Some("decorative")
        );
    }

    #[test]
    fn emergency_hex_uses_source_geometry_and_mode_colors() {
        let visuals = EvangelionVisuals::default();
        let original = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
        let tile = emergency_hex_with(
            &original,
            "EMERGENCY",
            EmergencyHexOptions {
                size: 200.0,
                strike_progress: Some(0.0),
                ..Default::default()
            },
            &visuals,
        );
        assert_eq!(tile.role.as_deref(), Some("img"));
        assert_eq!(tile.accessible_name.as_deref(), Some("EMERGENCY"));
        let Some(bbui_render::UiPaint(Primitive::HexTile {
            rect,
            fill,
            mark_fill,
            strike_progress,
            ..
        })) = tile.paint
        else {
            panic!("source tile must use one native GPU primitive");
        };
        assert_eq!(rect.width, 200.0);
        assert!((rect.height - 173.20508).abs() < 0.01);
        assert_eq!(fill, Rgba(1.0, 34.0 / 255.0, 20.0 / 255.0, 1.0));
        assert_eq!(fill.3, 1.0);
        assert_eq!(mark_fill.3, 1.0);
        assert_eq!(strike_progress, 0.0);

        let modern = EvangelionTheme::new(EvangelionPreset::Modern, ThemeKind::Dark);
        let outline =
            emergency_hex_with(&modern, "ALERT", EmergencyHexOptions::default(), &visuals);
        let lit = emergency_hex_with(
            &modern,
            "ALERT",
            EmergencyHexOptions {
                lit: true,
                ..Default::default()
            },
            &visuals,
        );
        let (
            Some(bbui_render::UiPaint(Primitive::HexTile {
                fill: outline_fill,
                mark_fill: outline_mark,
                ..
            })),
            Some(bbui_render::UiPaint(Primitive::HexTile {
                fill: lit_fill,
                mark_fill: lit_mark,
                ..
            })),
        ) = (outline.paint, lit.paint)
        else {
            panic!("FUI variants must use native GPU primitives");
        };
        assert_eq!(outline_fill.3, 0.18);
        assert_eq!(outline_mark.3, 0.0);
        assert_eq!(lit_fill.3, 0.72);
        assert_eq!(lit_mark.3, 0.85);

        let mut palette = original.palette;
        palette.danger = Rgba(0.2, 0.4, 0.6, 1.0);
        let recolored = emergency_hex_with(
            &original.with_palette(palette),
            "ALERT",
            EmergencyHexOptions::default(),
            &visuals,
        );
        assert!(
            matches!(recolored.paint, Some(bbui_render::UiPaint(Primitive::HexTile { fill, .. }))
            if fill == palette.danger)
        );
    }

    #[test]
    fn emergency_hex_strike_settles_once_and_respects_reduced_motion() {
        assert_eq!(emergency_hex_strike_progress(0.0, false), 0.0);
        assert!(emergency_hex_strike_progress(0.11, false) > 0.5);
        assert_eq!(emergency_hex_strike_progress(0.22, false), 1.0);
        assert_eq!(emergency_hex_strike_progress(9.0, false), 1.0);
        assert_eq!(emergency_hex_strike_progress(0.0, true), 1.0);
    }

    #[test]
    fn alert_dialog_marks_only_the_destructive_action() {
        let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
        let dialog = alert_dialog(
            &theme,
            "Stop?",
            "Disconnect this channel?",
            vec![
                ModalAction::new("cancel", "Cancel"),
                ModalAction::new("stop", "Stop"),
            ],
            &EvangelionVisuals::default(),
        );
        let appearance = dialog.appearance.unwrap_or_default();
        assert!(!appearance.action_styles.contains_key("cancel"));
        assert!(appearance.action_styles.contains_key("stop"));
    }

    #[test]
    fn source_dialog_uses_distinct_title_and_description_roles() {
        let theme = EvangelionTheme::new(EvangelionPreset::Original, ThemeKind::Dark);
        let appearance =
            dialog_appearance(&theme, EvangelionTone::Live, &EvangelionVisuals::default());
        assert_eq!(
            appearance.title_font_face,
            Some(theme.typography.face(EvangelionFontRole::Action).clone())
        );
        assert_eq!(
            appearance.message_font_face,
            Some(theme.typography.face(EvangelionFontRole::Mono).clone())
        );
        assert_eq!(
            appearance.title_style.0.get(&UiStyleProperty::FontSize),
            Some(&UiStyleValue::Scalar(22.0))
        );
        assert_eq!(
            appearance.message_style.0.get(&UiStyleProperty::FontSize),
            Some(&UiStyleValue::Scalar(12.5))
        );
    }
}
