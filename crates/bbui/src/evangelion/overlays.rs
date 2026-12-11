//! Window overlays styled with a scoped Evangelion palette.

use bevy::ecs::entity::Entity;

use bbui_core::UiLiveRegion;
use bbui_layout::{UiEdges, UiLength};
use bbui_render::{ClipRect, Primitive};
use bbui_style::{Rgba, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bbui_widgets::{
    UiBorderEffect, UiVisualEffects, WidgetNode,
    evangelion::{EvangelionTheme, EvangelionTone, EvangelionVisuals, plate},
    menus::MenuEntry,
};

use crate::{
    modal::{ModalAction, ModalDialog, ModalDialogAppearance},
    toasts::{ToastAppearance, ToastCenter, ToastOverlayAppearance},
};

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
            Rgba(0.0, 0.0, 0.0, 0.72),
            Rgba::TRANSPARENT,
        ),
        backdrop_paint: Some(surface_paint(theme, Rgba(0.0, 0.0, 0.0, 0.72))),
        card_style: colored_style(theme, foreground, background, border),
        card_paint: Some(surface_paint(theme, background)),
        padding: UiEdges::all(20.0 * theme.density),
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

/// A compact, reusable emergency cell. The symbol remains legible in Mono.
pub fn emergency_hex(
    theme: &EvangelionTheme,
    code: impl Into<String>,
    level: AlarmLevel,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let code = code.into();
    let accent = visuals.accent.unwrap_or(theme.palette.tone(level.tone()));
    let mut symbol_style = colored_style(theme, accent, theme.palette.surface, accent);
    symbol_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(30.0 * theme.font_scale),
    );
    plate(
        theme,
        level.tone(),
        [
            WidgetNode::label("⬡").with_style(symbol_style),
            WidgetNode::label(code.clone()).with_style(colored_style(
                theme,
                accent,
                theme.palette.surface,
                accent,
            )),
        ],
        visuals,
    )
    .with_accessible_name(format!(
        "{}: {code}",
        match level {
            AlarmLevel::Alert => "Alert",
            AlarmLevel::Danger => "Danger",
            AlarmLevel::Emergency => "Emergency",
        }
    ))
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
        emergency_hex(theme, code.clone(), level, visuals)
            .with_key(code)
            .with_width(UiLength::Px(108.0 * theme.density))
            .with_height(UiLength::Px(86.0 * theme.density))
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
}
