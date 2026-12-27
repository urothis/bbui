//! Window overlays styled with a scoped Eva palette.
use crate::gpu_paint::AlarmTapeMode;

use bevy::ecs::entity::Entity;
use std::time::Duration;

use crate::{EvaFontRole, EvaPalette, EvaPreset, EvaTheme, EvaTone, EvaVisuals, plate};
use bbui_core::UiLiveRegion;
use bbui_layout::{UiAlign, UiEdges, UiJustify, UiLayoutNode, UiLength};
use bbui_motion::MotionCurve;
use bbui_render::{ClipRect, Primitive};
use bbui_style::{Rgba, ThemeKind, UiInlineStyle, UiStyleProperty, UiStyleValue};
use bbui_widgets::{
    PopoverPanelMotion, PopoverPanelOptions, TooltipOptions, UiBorderEffect, UiEdgeGlow,
    UiTextEffects, UiVisualEffects, WidgetNode, menus::MenuEntry,
};

use bbui::{
    modal::{ModalAction, ModalDialog, ModalDialogAppearance, ModalDialogMotion},
    toasts::{
        Toast, ToastAppearance, ToastCenter, ToastMotion, ToastOverlayAppearance, ToastSeverity,
        ToastSlots,
    },
};

mod alert_flash_source;
pub use alert_flash_source::*;
mod emergency_source;
pub use emergency_source::*;

fn colored_style(
    theme: &EvaTheme,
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

fn surface_paint(theme: &EvaTheme, color: Rgba) -> Primitive {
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
    theme: &EvaTheme,
    tone: EvaTone,
    visuals: &EvaVisuals,
) -> ModalDialogAppearance {
    let fui = theme.preset != EvaPreset::Original;
    let background = visuals.background.unwrap_or(if fui {
        theme.palette.raised
    } else {
        theme.palette.surface
    });
    let border = visuals.border.unwrap_or(if fui {
        if tone == EvaTone::Danger {
            theme.palette.danger.with_alpha(0.32)
        } else {
            theme.palette.border
        }
    } else {
        theme.palette.tone(tone)
    });
    let foreground = visuals.foreground.unwrap_or(theme.palette.text);
    let mut appearance = ModalDialogAppearance {
        motion: Some(ModalDialogMotion {
            enter: Duration::from_millis(140),
            exit: Duration::from_millis(140),
            travel: 8.0 * theme.density,
            curve: MotionCurve::cubic_bezier(0.23, 1.0, 0.32, 1.0).unwrap_or(MotionCurve::EaseOut),
            scale: 0.96,
        }),
        backdrop_style: colored_style(
            theme,
            foreground,
            Rgba(0.016, 0.008, 0.012, 0.84),
            Rgba::TRANSPARENT,
        ),
        backdrop_paint: Some(surface_paint(theme, Rgba(0.016, 0.008, 0.012, 0.84))),
        card_style: colored_style(theme, foreground, background, border),
        card_paint: None,
        max_width: 480.0,
        padding: UiEdges::all(22.0 * theme.density),
        gap: 12.0 * theme.density,
        ..Default::default()
    };
    appearance
        .card_style
        .set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_002));
    appearance.card_style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(if fui { 1.0 } else { 2.5 } * theme.density),
    );
    let mut card_effects = UiVisualEffects::default().with_border(if visuals.gradient.is_empty() {
        UiBorderEffect::solid(
            border,
            if fui { 1.0 } else { 2.5 } * theme.density,
            theme.corner_radius,
        )
    } else {
        UiBorderEffect::gradient(
            visuals.gradient.iter().copied(),
            if fui { 1.0 } else { 2.5 } * theme.density,
            theme.corner_radius,
        )
    });
    let glow_strength = visuals.glow_strength.unwrap_or_else(|| {
        if theme.preset == EvaPreset::Original {
            if tone == EvaTone::Danger {
                if theme.kind == ThemeKind::Dark {
                    0.32
                } else {
                    0.16
                }
            } else if theme.kind == ThemeKind::Dark {
                0.25
            } else {
                0.14
            }
        } else {
            0.0
        }
    });
    if glow_strength > 0.0 {
        // The native shadow falloff extends farther than CSS box-shadow at the
        // same nominal radius; these values match the published visible halo.
        let blur = if tone == EvaTone::Danger { 9.0 } else { 8.0 } * theme.density;
        card_effects.edge_glow = Some(if visuals.gradient.is_empty() {
            UiEdgeGlow::solid(border, blur, 0.0).with_strength(glow_strength)
        } else {
            UiEdgeGlow::gradient(visuals.gradient.iter().copied(), blur, 0.0)
                .with_strength(glow_strength)
        });
    }
    appearance.card_effects = Some(card_effects);
    let mut content_style = colored_style(theme, foreground, background, border);
    content_style.set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_004));
    appearance.content_style = content_style;
    appearance.title_style = colored_style(
        theme,
        visuals.accent.unwrap_or(theme.palette.live),
        background,
        border,
    );
    appearance.title_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(if fui { 18.0 } else { 22.0 } * theme.font_scale),
    );
    appearance
        .title_style
        .set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_004));
    appearance.title_font_face = Some(theme.typography.face(EvaFontRole::Action).clone());
    appearance.title_letter_spacing = Some(if fui { 0.9 } else { 1.1 } * theme.font_scale);
    appearance.message_style = colored_style(theme, theme.palette.muted, background, border);
    appearance.message_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(12.5 * theme.font_scale),
    );
    appearance
        .message_style
        .set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_004));
    appearance.message_font_face = Some(theme.typography.face(EvaFontRole::Mono).clone());
    appearance.action_style = colored_style(
        theme,
        visuals.foreground.unwrap_or(theme.palette.live),
        if fui {
            theme.palette.raised
        } else {
            theme.palette.surface
        },
        visuals.border.unwrap_or(theme.palette.live),
    );
    appearance.action_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(if fui { 12.0 } else { 13.0 } * theme.font_scale),
    );
    appearance.action_font_face = Some(theme.typography.face(EvaFontRole::Action).clone());
    appearance.action_letter_spacing = Some(if fui { 1.2 } else { 1.04 } * theme.font_scale);
    appearance.action_height = Some(32.0 * theme.density);
    appearance.action_effects = Some(UiVisualEffects::default().with_border(
        if visuals.gradient.is_empty() {
            UiBorderEffect::solid(
                visuals.border.unwrap_or(theme.palette.live),
                if fui { 1.0 } else { 2.0 } * theme.density,
                theme.corner_radius,
            )
        } else {
            UiBorderEffect::gradient(
                visuals.gradient.iter().copied(),
                if fui { 1.0 } else { 2.0 } * theme.density,
                theme.corner_radius,
            )
        },
    ));
    appearance.action_style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(if fui { 1.0 } else { 2.0 } * theme.density),
    );
    appearance
        .action_style
        .set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_004));
    appearance
}

/// Native modal lifecycle, focus trap, Escape handling, and host action IDs.
pub fn dialog(
    theme: &EvaTheme,
    title: impl Into<String>,
    message: impl Into<String>,
    actions: Vec<ModalAction>,
    visuals: &EvaVisuals,
) -> ModalDialog {
    ModalDialog::new(title, message, actions).with_appearance(dialog_appearance(
        theme,
        EvaTone::Live,
        visuals,
    ))
}

/// Source dialog heading with a caller-provided Japanese mark.
pub fn dialog_with_japanese(
    theme: &EvaTheme,
    japanese: impl Into<String>,
    title: impl Into<String>,
    message: impl Into<String>,
    actions: Vec<ModalAction>,
    visuals: &EvaVisuals,
) -> ModalDialog {
    let title = title.into();
    let message = message.into();
    let appearance = dialog_appearance(theme, EvaTone::Live, visuals);
    let content = source_dialog_content(
        theme,
        &appearance,
        &japanese.into(),
        &title,
        &message,
        &actions,
        DialogContentOptions {
            body: None,
            emergency: false,
        },
    );
    ModalDialog::new(title, message, actions)
        .with_appearance(appearance)
        .with_content(content)
}

/// Source heading and an arbitrary interactive BBUI body inside the modal.
/// The native modal keeps its focus scope and routes its action IDs to the host.
pub fn dialog_with_content(
    theme: &EvaTheme,
    japanese: impl Into<String>,
    title: impl Into<String>,
    message: impl Into<String>,
    body: WidgetNode,
    actions: Vec<ModalAction>,
    visuals: &EvaVisuals,
) -> ModalDialog {
    let title = title.into();
    let message = message.into();
    let appearance = dialog_appearance(theme, EvaTone::Live, visuals);
    let content = source_dialog_content(
        theme,
        &appearance,
        &japanese.into(),
        &title,
        &message,
        &actions,
        DialogContentOptions {
            body: Some(body),
            emergency: false,
        },
    );
    ModalDialog::new(title, message, actions)
        .with_appearance(appearance)
        .with_content(content)
}

struct DialogContentOptions {
    body: Option<WidgetNode>,
    emergency: bool,
}

fn source_dialog_content(
    theme: &EvaTheme,
    appearance: &ModalDialogAppearance,
    japanese: &str,
    title: &str,
    message: &str,
    actions: &[ModalAction],
    options: DialogContentOptions,
) -> WidgetNode {
    let DialogContentOptions { body, emergency } = options;
    let mut jp_style = colored_style(
        theme,
        theme.palette.danger,
        Rgba::TRANSPARENT,
        Rgba::TRANSPARENT,
    );
    jp_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(28.0 * theme.font_scale),
    );
    jp_style.set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_004));
    let mut title_node = WidgetNode::label(title)
        .with_role("modal-title")
        .with_style(appearance.title_style.clone());
    if let Some(face) = &appearance.title_font_face {
        title_node = title_node.with_font_face(face.clone());
    }
    if let Some(spacing) = appearance.title_letter_spacing {
        title_node = title_node.with_letter_spacing(spacing);
    }
    let mut message_node = WidgetNode::wrapped_label(message)
        .with_role("modal-message")
        .with_style(appearance.message_style.clone());
    if let Some(face) = &appearance.message_font_face {
        message_node = message_node.with_font_face(face.clone());
    }
    let buttons = actions.iter().enumerate().map(|(index, action)| {
        let mut button = WidgetNode::button(&action.label)
            .with_key(format!("modal:action:{index}"))
            .with_style(
                appearance
                    .action_styles
                    .get(&action.id)
                    .cloned()
                    .unwrap_or_else(|| appearance.action_style.clone()),
            );
        if let Some(face) = &appearance.action_font_face {
            button = button.with_font_face(face.clone());
        }
        if let Some(spacing) = appearance.action_letter_spacing {
            button = button.with_letter_spacing(spacing);
        }
        if let Some(height) = appearance.action_height {
            button = button.with_height(UiLength::Px(height));
        }
        if let Some(effects) = appearance
            .action_effects_by_id
            .get(&action.id)
            .or(appearance.action_effects.as_ref())
        {
            button = button.with_visual_effects(effects.clone());
        }
        button
    });
    let mut actions_layout = UiLayoutNode::row(10.0 * theme.density);
    actions_layout.justify_content = UiJustify::End;
    let mut content = vec![
        WidgetNode::label(japanese)
            .with_key("modal:jp")
            .with_style(jp_style)
            .with_font_face(theme.typography.face(EvaFontRole::Mincho).clone())
            .with_label_horizontal_scale(0.76)
            .with_role("presentation"),
        title_node,
        message_node,
    ];
    if let Some(body) = body {
        let mut body_style = UiInlineStyle::default();
        body_style.set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_004));
        content.push(
            WidgetNode::column([body])
                .with_key("modal:body")
                .with_style(body_style),
        );
    }
    content.push(
        WidgetNode::row(buttons)
            .with_layout(actions_layout)
            .with_width(UiLength::Fill(1.0)),
    );
    let inner = WidgetNode::column(content)
        .with_padding(appearance.padding)
        .with_gap(appearance.gap)
        .with_width(UiLength::Fill(1.0));
    let mut children = Vec::with_capacity(if emergency { 2 } else { 1 });
    if emergency {
        let mut hazard_style = UiInlineStyle::default();
        hazard_style.set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_003));
        children.push(
            WidgetNode::column([])
                .with_key("modal:hazard")
                .with_style(hazard_style)
                .with_width(UiLength::Fill(1.0))
                .with_height(UiLength::Px(14.0 * theme.density))
                .with_paint(crate::gpu_paint::primitive(
                    crate::gpu_paint::EvaGpuPaint::AlarmTape {
                        rect: ClipRect {
                            x: 0.0,
                            y: 0.0,
                            width: 1.0,
                            height: 1.0,
                        },
                        mode: if theme.preset == EvaPreset::Original {
                            AlarmTapeMode::HatchWide
                        } else {
                            AlarmTapeMode::HatchThin
                        },
                        color: theme.palette.danger,
                        field: if theme.preset == EvaPreset::Original {
                            theme.palette.background
                        } else {
                            Rgba::TRANSPARENT
                        },
                        phase: 0.0,
                    },
                ))
                .with_component(crate::gpu_paint::EvaDirectPaint)
                .with_role("presentation"),
        );
    }
    children.push(inner);
    WidgetNode::column(children)
        .with_role("box")
        .with_style(appearance.card_style.clone())
        .with_width(UiLength::Fill(1.0))
        .with_padding(UiEdges::all(0.0))
}

/// Destructive confirmation with the same native focus and action behavior.
pub fn alert_dialog(
    theme: &EvaTheme,
    title: impl Into<String>,
    message: impl Into<String>,
    actions: Vec<ModalAction>,
    visuals: &EvaVisuals,
) -> ModalDialog {
    alert_dialog_with_optional_content(theme, title, message, None, actions, visuals)
}

/// Destructive confirmation with arbitrary interactive BBUI body content.
pub fn alert_dialog_with_content(
    theme: &EvaTheme,
    title: impl Into<String>,
    message: impl Into<String>,
    body: WidgetNode,
    actions: Vec<ModalAction>,
    visuals: &EvaVisuals,
) -> ModalDialog {
    alert_dialog_with_optional_content(theme, title, message, Some(body), actions, visuals)
}

fn alert_dialog_with_optional_content(
    theme: &EvaTheme,
    title: impl Into<String>,
    message: impl Into<String>,
    body: Option<WidgetNode>,
    actions: Vec<ModalAction>,
    visuals: &EvaVisuals,
) -> ModalDialog {
    let mut appearance = dialog_appearance(theme, EvaTone::Danger, visuals);
    let danger = visuals.accent.unwrap_or(theme.palette.danger);
    if let Some(last) = actions.last() {
        let mut destructive = colored_style(theme, theme.palette.background, danger, danger);
        destructive.set(UiStyleProperty::ZIndex, UiStyleValue::Integer(10_004));
        destructive.set(
            UiStyleProperty::BorderWidth,
            UiStyleValue::Scalar(
                if theme.preset == EvaPreset::Original {
                    2.0
                } else {
                    1.0
                } * theme.density,
            ),
        );
        destructive.set(
            UiStyleProperty::FontSize,
            UiStyleValue::Scalar(
                if theme.preset == EvaPreset::Original {
                    13.0
                } else {
                    12.0
                } * theme.font_scale,
            ),
        );
        appearance
            .action_styles
            .insert(last.id.clone(), destructive);
        appearance.action_effects_by_id.insert(
            last.id.clone(),
            UiVisualEffects::default().with_border(if visuals.gradient.is_empty() {
                UiBorderEffect::solid(
                    danger,
                    if theme.preset == EvaPreset::Original {
                        2.0
                    } else {
                        1.0
                    } * theme.density,
                    theme.corner_radius,
                )
            } else {
                UiBorderEffect::gradient(
                    visuals.gradient.iter().copied(),
                    if theme.preset == EvaPreset::Original {
                        2.0
                    } else {
                        1.0
                    } * theme.density,
                    theme.corner_radius,
                )
            }),
        );
    }
    let title = title.into();
    let message = message.into();
    let content = source_dialog_content(
        theme,
        &appearance,
        "警報",
        &title,
        &message,
        &actions,
        DialogContentOptions {
            body,
            emergency: true,
        },
    );
    ModalDialog::new(title, message, actions)
        .with_appearance(appearance)
        .with_content(content)
}

/// Reuses the existing toast queue and motion; only the visual contract changes.
pub fn toast_appearance(theme: &EvaTheme, visuals: &EvaVisuals) -> ToastAppearance {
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
        (&mut appearance.info_style, EvaTone::Secondary),
        (&mut appearance.success_style, EvaTone::Nominal),
        (&mut appearance.warning_style, EvaTone::Caution),
        (&mut appearance.error_style, EvaTone::Danger),
    ] {
        style.set(
            UiStyleProperty::Foreground,
            UiStyleValue::Color(theme.palette.tone(tone)),
        );
    }
    appearance.severity_borders = true;
    let effect = |tone: EvaTone| {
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
    appearance.info_effects = Some(effect(EvaTone::Secondary));
    appearance.success_effects = Some(effect(EvaTone::Nominal));
    appearance.warning_effects = Some(effect(EvaTone::Caution));
    appearance.error_effects = Some(effect(EvaTone::Danger));
    appearance
}

pub fn toast_view(
    center: &ToastCenter,
    window: Entity,
    theme: &EvaTheme,
    visuals: &EvaVisuals,
) -> WidgetNode {
    toast_view_with_marks(center, window, theme, visuals, |_| None)
}

/// Render source toast cards with host-owned Japanese marks per message.
pub fn toast_view_with_marks(
    center: &ToastCenter,
    window: Entity,
    theme: &EvaTheme,
    visuals: &EvaVisuals,
    mark_for: impl Fn(&Toast) -> Option<String>,
) -> WidgetNode {
    let render = |toast: &Toast| source_toast(theme, toast, visuals, mark_for(toast));
    center.view_with_slots(
        window,
        &toast_appearance(theme, visuals),
        ToastSlots {
            toast: Some(&render),
            ..Default::default()
        },
    )
}

/// The published toast's 200 ms, 8 px entry with its shared ease-out curve.
/// Apply this once with `ToastCenter::set_motion` before posting source toasts;
/// callers may still replace individual timing and curves afterward.
pub fn toast_motion() -> ToastMotion {
    let curve = MotionCurve::cubic_bezier(0.23, 1.0, 0.32, 1.0).unwrap_or(MotionCurve::EaseOut);
    ToastMotion {
        enter: Duration::from_millis(200),
        exit: Duration::from_millis(200),
        travel: 8.0,
        enter_opacity_curve: curve,
        enter_travel_curve: curve,
        exit_opacity_curve: curve,
        exit_travel_curve: curve,
    }
}

pub fn floating_toast_view(
    center: &mut ToastCenter,
    window: Entity,
    content: WidgetNode,
    theme: &EvaTheme,
    visuals: &EvaVisuals,
    overlay: &ToastOverlayAppearance,
) -> WidgetNode {
    floating_toast_view_with_marks(center, window, content, theme, visuals, overlay, |_| None)
}

/// Floating source toast stack with host-owned Japanese marks per message.
pub fn floating_toast_view_with_marks(
    center: &mut ToastCenter,
    window: Entity,
    content: WidgetNode,
    theme: &EvaTheme,
    visuals: &EvaVisuals,
    overlay: &ToastOverlayAppearance,
    mark_for: impl Fn(&Toast) -> Option<String>,
) -> WidgetNode {
    let render = |toast: &Toast| source_toast(theme, toast, visuals, mark_for(toast));
    center.floating_view_with_slots(
        window,
        content,
        &toast_appearance(theme, visuals),
        overlay,
        ToastSlots {
            toast: Some(&render),
            ..Default::default()
        },
    )
}

fn source_toast(
    theme: &EvaTheme,
    toast: &Toast,
    visuals: &EvaVisuals,
    japanese_override: Option<String>,
) -> WidgetNode {
    let (tone, japanese, label, urgent) = match toast.severity {
        ToastSeverity::Info => (EvaTone::Live, "報", "Info", false),
        ToastSeverity::Success => (EvaTone::Nominal, "完", "Success", false),
        ToastSeverity::Warning => (EvaTone::Caution, "注", "Warning", false),
        ToastSeverity::Error => (EvaTone::Danger, "警", "Error", true),
    };
    let fui = theme.preset != EvaPreset::Original;
    let accent = visuals.accent.unwrap_or(theme.palette.tone(tone));
    let background = visuals.background.unwrap_or(if fui {
        theme.palette.raised
    } else {
        theme.palette.surface
    });
    let border = visuals.border.unwrap_or(if fui {
        if urgent {
            theme.palette.danger.with_alpha(0.32)
        } else {
            theme.palette.border
        }
    } else {
        accent
    });
    let mut card_style = colored_style(theme, theme.palette.text, background, border);
    let toast_border_width = if fui { 1.0 } else { 2.0 } * theme.border_width;
    card_style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(toast_border_width),
    );
    let mut jp_style = colored_style(theme, accent, background, border);
    jp_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(18.0 * theme.font_scale),
    );
    let mut message_style = colored_style(theme, theme.palette.text, background, border);
    message_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(12.0 * theme.font_scale),
    );
    let mut title_style = colored_style(theme, accent, background, border);
    title_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(11.0 * theme.font_scale),
    );
    let mut dismiss_style =
        colored_style(theme, theme.palette.muted, background, theme.palette.border);
    dismiss_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(14.0 * theme.font_scale),
    );
    let mut body = Vec::with_capacity(2);
    if let Some(title) = toast.title.as_ref() {
        body.push(
            WidgetNode::label(title)
                .with_key(format!("toast:title:{}", toast.id))
                .with_style(title_style)
                .with_font_face(theme.typography.face(EvaFontRole::Action).clone()),
        );
    }
    body.push(
        WidgetNode::wrapped_label(&toast.message)
            .with_key(format!("toast:message:{}", toast.id))
            .with_style(message_style)
            .with_font_face(theme.typography.face(EvaFontRole::Mono).clone())
            .with_live_region(if urgent {
                UiLiveRegion::assertive().atomic()
            } else {
                UiLiveRegion::polite().atomic()
            }),
    );
    let body = WidgetNode::column(body)
        .with_width(UiLength::Fill(1.0))
        .with_gap(3.0 * theme.density);
    let mut node = WidgetNode::row([
        WidgetNode::label(japanese_override.unwrap_or_else(|| japanese.to_owned()))
            .with_key(format!("toast:jp:{}", toast.id))
            .with_style(jp_style)
            .with_font_face(theme.typography.face(EvaFontRole::Mincho).clone())
            .with_label_horizontal_scale(0.76)
            .with_width(UiLength::Auto)
            .with_role("presentation"),
        body,
        WidgetNode::button("×")
            .with_key(format!("toast:dismiss:{}", toast.id))
            .with_style(dismiss_style)
            .with_width(UiLength::Px(28.0 * theme.density))
            .with_height(UiLength::Px(28.0 * theme.density))
            .with_accessible_name(format!("Dismiss {label} toast")),
    ])
    .with_key(format!("toast:{}", toast.id))
    .with_role(if urgent { "alert" } else { "status" })
    .with_accessible_name(format!("{label}: {}", toast.message))
    .with_style(card_style)
    .with_padding(UiEdges::horizontal_vertical(
        12.0 * theme.density,
        10.0 * theme.density,
    ))
    .with_gap(12.0 * theme.density)
    .with_width(UiLength::Fill(1.0));
    if !visuals.gradient.is_empty() {
        node = node.with_visual_effects(UiVisualEffects::default().with_border(
            UiBorderEffect::gradient(
                visuals.gradient.iter().copied(),
                toast_border_width,
                theme.corner_radius,
            ),
        ));
    }
    node
}

pub fn popover(
    theme: &EvaTheme,
    label: impl Into<String>,
    entries: impl IntoIterator<Item = MenuEntry>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let fui = theme.preset != EvaPreset::Original;
    let background = visuals.background.unwrap_or(if fui {
        theme.palette.raised
    } else {
        theme.palette.surface
    });
    let border = visuals.border.unwrap_or(if fui {
        theme.palette.border
    } else {
        theme.palette.live
    });
    let mut style = colored_style(theme, theme.palette.text, background, border);
    style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(if fui { 1.0 } else { 2.0 } * theme.density),
    );
    WidgetNode::popover(label, entries).with_style(style)
}

/// Source-style anchored panel containing any BBUI widget subtree.
///
/// The host owns `options.open`; activate the trigger or handle outside/Escape
/// requests to publish the next snapshot.
pub fn popover_panel(
    theme: &EvaTheme,
    trigger_label: impl Into<String>,
    title: impl Into<String>,
    japanese: Option<&str>,
    content: impl IntoIterator<Item = WidgetNode>,
    mut options: PopoverPanelOptions,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let trigger_label = trigger_label.into();
    let title = title.into();
    let border = visuals.accent.unwrap_or(theme.palette.live);
    let mut children = Vec::new();
    if let Some(mark) = japanese {
        let mut style = colored_style(theme, theme.palette.danger, Rgba::TRANSPARENT, border);
        style.set(
            UiStyleProperty::FontSize,
            UiStyleValue::Scalar(18.0 * theme.font_scale),
        );
        children.push(
            WidgetNode::label(mark)
                .with_key("popover-japanese")
                .with_style(style)
                .with_font_face(theme.typography.face(EvaFontRole::Mincho).clone())
                .with_label_horizontal_scale(0.78)
                .with_height(UiLength::Px(18.0 * theme.font_scale)),
        );
    }
    let mut title_style = colored_style(theme, border, Rgba::TRANSPARENT, border);
    title_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(15.0 * theme.font_scale),
    );
    children.push(
        WidgetNode::label(title.clone())
            .with_key("popover-title")
            .with_style(title_style)
            .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
            .with_letter_spacing(0.9 * theme.font_scale)
            .with_height(UiLength::Px(16.0 * theme.font_scale)),
    );
    children.extend(content);
    let mut panel = plate(theme, EvaTone::Live, children, visuals)
        .with_accessible_name(title)
        .with_padding(UiEdges {
            left: 14.0 * theme.density,
            right: 14.0 * theme.density,
            top: 12.0 * theme.density,
            bottom: 12.0 * theme.density,
        })
        .with_gap(6.0 * theme.density);
    let border_width = if theme.preset == EvaPreset::Original {
        2.0
    } else {
        1.0
    } * theme.density;
    if let Some(style) = panel.style.as_mut() {
        style.set(
            UiStyleProperty::BorderWidth,
            UiStyleValue::Scalar(border_width),
        );
    }
    let effects = panel
        .visual_effects
        .get_or_insert_with(UiVisualEffects::default);
    if let Some(outline) = effects.border.as_mut() {
        outline.width = border_width;
    }
    let glow_strength = visuals.glow_strength.unwrap_or_else(|| {
        if theme.preset == EvaPreset::Original {
            if theme.kind == ThemeKind::Dark {
                0.42
            } else {
                0.2
            }
        } else {
            0.0
        }
    });
    if glow_strength > 0.0 {
        effects.edge_glow = Some(UiEdgeGlow::solid(border, 12.0, 0.0).with_strength(glow_strength));
    }
    options.motion.get_or_insert(PopoverPanelMotion {
        duration: Duration::from_millis(130),
        curve: MotionCurve::cubic_bezier(0.23, 1.0, 0.32, 1.0).unwrap_or(MotionCurve::EaseOut),
        scale: 0.95,
    });
    WidgetNode::popover_panel(
        crate::controls::button(
            theme,
            trigger_label,
            crate::controls::ButtonVariant::Secondary,
            visuals,
        ),
        panel,
        options,
    )
}

pub fn tooltip(
    theme: &EvaTheme,
    text: impl Into<String>,
    child: WidgetNode,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let fui = theme.preset != EvaPreset::Original;
    let background = visuals.background.unwrap_or(if fui {
        theme.palette.raised
    } else {
        theme.palette.surface
    });
    let border = visuals.border.unwrap_or(if fui {
        theme.palette.border
    } else {
        theme.palette.live
    });
    let mut style = colored_style(theme, theme.palette.text, background, border);
    style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(if fui { 1.0 } else { 2.0 } * theme.density),
    );
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(11.5 * theme.font_scale),
    );
    let glow_strength = visuals.glow_strength.unwrap_or_else(|| {
        if theme.preset == EvaPreset::Original {
            if theme.kind == ThemeKind::Dark {
                0.42
            } else {
                0.2
            }
        } else {
            0.0
        }
    });
    let mut node = WidgetNode::tooltip_with_options(
        text,
        child,
        TooltipOptions {
            delay_millis: 300,
            side_offset_px: Some(8),
            padding_x_px: Some(10),
            padding_y_px: Some(7),
            max_width_px: Some(280),
            reveal_millis: 130,
        },
    )
    .with_style(style)
    .with_font_face(theme.typography.face(EvaFontRole::Mono).clone());
    if glow_strength > 0.0 {
        node = node.with_visual_effects(
            UiVisualEffects::default().with_edge_glow(
                UiEdgeGlow::solid(visuals.accent.unwrap_or(theme.palette.live), 12.0, 0.0)
                    .with_strength(glow_strength),
            ),
        );
    }
    node
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlarmLevel {
    Alert,
    Danger,
    Emergency,
}

impl AlarmLevel {
    pub fn tone(self) -> EvaTone {
        match self {
            Self::Alert => EvaTone::Caution,
            Self::Danger | Self::Emergency => EvaTone::Danger,
        }
    }
}

/// Host-controlled full-screen alert. Hosts may animate its entrance through BBUI motion.
pub fn alert_flash(
    theme: &EvaTheme,
    level: AlarmLevel,
    title: impl Into<String>,
    detail: impl Into<String>,
    visible: bool,
    visuals: &EvaVisuals,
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
    /// Optional shape-following GPU bloom, from 0 (off) to 1.
    pub bloom_strength: f32,
    pub decorative: bool,
    /// Host-provided 0..1 phase for an opt-in looping plate gradient.
    pub gradient_phase: Option<f32>,
}

impl Default for EmergencyHexOptions {
    fn default() -> Self {
        Self {
            tone: EmergencyHexTone::Red,
            size: 200.0,
            lit: false,
            strike_progress: None,
            grain: 0.0,
            bloom_strength: 0.0,
            decorative: false,
            gradient_phase: None,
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
    theme: &EvaTheme,
    word: impl Into<String>,
    options: EmergencyHexOptions,
    visuals: &EvaVisuals,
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
    let bloom_strength = if options.bloom_strength.is_finite() {
        options.bloom_strength.clamp(0.0, 1.0)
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
    // Each unchanged source role keeps its published color. Overriding another
    // palette role must not reset the tile's tone, ink, or strike color.
    let source_original = theme.preset == EvaPreset::Original && theme.kind == ThemeKind::Dark;
    let stock = EvaPalette::preset(theme.preset, theme.kind);
    let stock_tone = match options.tone {
        EmergencyHexTone::Red => theme.palette.danger == stock.danger,
        EmergencyHexTone::Amber => theme.palette.caution == stock.caution,
        EmergencyHexTone::Grey => theme.palette.muted == stock.muted,
    };
    let source_color = |hex: u32| {
        Rgba(
            ((hex >> 16) & 255) as f32 / 255.0,
            ((hex >> 8) & 255) as f32 / 255.0,
            (hex & 255) as f32 / 255.0,
            1.0,
        )
    };
    let tone = if source_original && stock_tone {
        source_color(match options.tone {
            EmergencyHexTone::Red => 0xff2214,
            EmergencyHexTone::Amber => 0xff9a1a,
            EmergencyHexTone::Grey => 0x9a9a9a,
        })
    } else {
        semantic_tone
    };
    let accent = visuals.accent.unwrap_or(tone).with_alpha(1.0);
    let fui = theme.preset != EvaPreset::Original;
    let fill = visuals.background.unwrap_or(if fui {
        accent.with_alpha(if options.lit { 0.72 } else { 0.18 })
    } else {
        accent
    });
    let fill_gradient =
        if visuals.gradient.len() >= 2 && visuals.gradient.iter().all(|color| color.is_finite()) {
            visuals
                .gradient
                .first()
                .zip(visuals.gradient.last())
                .map(|(first, last)| [*first, *last])
        } else {
            None
        };
    let gradient_phase = options
        .gradient_phase
        .filter(|phase| phase.is_finite())
        .map(|phase| phase.rem_euclid(1.0));
    let outline = visuals.border.unwrap_or(if fui {
        accent.with_alpha(if options.lit { 1.0 } else { 0.7 })
    } else {
        Rgba::TRANSPARENT
    });
    let ink = if source_original && theme.palette.background == stock.background {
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
        if source_original && theme.palette.text == stock.text {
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
        .with_component(bbui_widgets::CenteredTextFit {
            width_fraction: 0.82,
        })
        .with_width(UiLength::Px(size))
        .with_height(UiLength::Px(36.0 * size / 200.0 * theme.font_scale))
        .with_role("presentation")])
    .with_layout(layout)
    .with_width(UiLength::Px(size))
    .with_height(UiLength::Px(height))
    .with_paint(crate::gpu_paint::primitive(
        crate::gpu_paint::EvaGpuPaint::HexTile {
            rect: ClipRect {
                x: 0.0,
                y: 0.0,
                width: size,
                height,
            },
            fill,
            fill_gradient,
            gradient_phase,
            outline,
            mark_fill,
            mark_outline,
            strike,
            border_width: if fui { 1.0 } else { 0.0 },
            grain: if fui { grain * 0.6 } else { grain },
            bloom_strength,
            strike_progress: strike_progress.unwrap_or(1.0),
        },
    ))
    .with_component(crate::gpu_paint::EvaDirectPaint)
    .with_role(if options.decorative {
        "decorative"
    } else {
        "img"
    })
    .with_accessible_name(word)
}

/// Compatibility adapter from alarm level to the source tile tone.
pub fn emergency_hex(
    theme: &EvaTheme,
    code: impl Into<String>,
    level: AlarmLevel,
    visuals: &EvaVisuals,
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
    theme: &EvaTheme,
    title: impl Into<String>,
    codes: impl IntoIterator<Item = String>,
    level: AlarmLevel,
    visuals: &EvaVisuals,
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
    use crate::gpu_paint::{EvaGpuPaint, recipe};
    use bbui_style::ThemeKind;

    fn gpu(node: &WidgetNode) -> Option<EvaGpuPaint> {
        node.component::<bbui_render::UiPaint>()
            .and_then(|paint| recipe(&paint.0))
            .cloned()
    }

    #[test]
    fn source_tooltip_uses_published_delay_offset_and_padding() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let node = tooltip(
            &theme,
            "A.T. FIELD",
            WidgetNode::button("FIELD"),
            &EvaVisuals::default(),
        );
        assert!(
            matches!(node.spec, bbui_widgets::WidgetSpec::Tooltip { options, .. }
            if options.delay_millis == 300
                && options.side_offset_px == Some(8)
                && options.padding_x_px == Some(10)
                && options.padding_y_px == Some(7)
                && options.max_width_px == Some(280))
        );
    }
    use crate::EvaPreset;

    #[test]
    fn source_toast_preserves_native_dismiss_key_and_live_message() {
        use bbui::toasts::ToastLifetime;
        use bevy::ecs::world::World;
        let mut world = World::new();
        let window = world.spawn_empty().id();
        let mut center = ToastCenter::default();
        let id = center.post(
            window,
            ToastSeverity::Error,
            None,
            "Evacuate the unit",
            ToastLifetime::Persistent,
        );
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let stack = toast_view(&center, window, &theme, &EvaVisuals::default());
        let card = &stack.children[0];
        assert_eq!(card.role.as_deref(), Some("alert"));
        assert_eq!(
            card.layout.as_ref().unwrap().padding,
            UiEdges::horizontal_vertical(12.0, 10.0)
        );
        assert_eq!(
            card.style
                .as_ref()
                .unwrap()
                .0
                .get(&UiStyleProperty::BorderWidth),
            Some(&UiStyleValue::Scalar(2.0))
        );
        assert_eq!(card.children[0].key.as_deref(), Some("toast:jp:1"));
        assert_eq!(
            card.children[1].children[0].live_region,
            Some(UiLiveRegion::assertive().atomic())
        );
        assert_eq!(
            card.children[2].key.as_deref(),
            Some(format!("toast:dismiss:{id}").as_str())
        );
        let modern = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
        let stack = toast_view(&center, window, &modern, &EvaVisuals::default());
        assert_eq!(
            stack.children[0]
                .style
                .as_ref()
                .unwrap()
                .0
                .get(&UiStyleProperty::BorderWidth),
            Some(&UiStyleValue::Scalar(1.0))
        );
        assert_eq!(stack.children[0].role.as_deref(), Some("alert"));
        let stack = toast_view_with_marks(&center, window, &theme, &EvaVisuals::default(), |_| {
            Some("使徒識別".into())
        });
        let mark = &stack.children[0].children[0];
        assert!(matches!(
            &mark.spec,
            bbui_widgets::WidgetSpec::Label { text, .. } if text == "使徒識別"
        ));
        assert_eq!(mark.layout.as_ref().unwrap().size.width, UiLength::Auto);
        let mut success_center = ToastCenter::default();
        success_center.post(
            window,
            ToastSeverity::Success,
            None,
            "System nominal",
            ToastLifetime::Persistent,
        );
        let success = toast_view(&success_center, window, &theme, &EvaVisuals::default());
        assert_eq!(success.children[0].role.as_deref(), Some("status"));
        assert_eq!(
            success.children[0].children[1].children[0].live_region,
            Some(UiLiveRegion::polite().atomic())
        );
    }

    #[test]
    fn source_toast_motion_matches_published_entry_and_respects_host_override() {
        let source = toast_motion();
        assert_eq!(source.enter, Duration::from_millis(200));
        assert_eq!(source.travel, 8.0);
        assert!(source.enter_travel_curve.sample(0.5) > 0.5);
        let mut center = ToastCenter::default();
        center.set_motion(source);
        assert_eq!(center.motion(), source);
        let custom = ToastMotion {
            travel: 12.0,
            ..source
        };
        center.set_motion(custom);
        assert_eq!(center.motion(), custom);
    }

    #[test]
    fn emergency_wall_is_bounded_and_keyed() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let node = emergency(
            &theme,
            "EMERGENCY",
            (0..30).map(|index| format!("UNIT-{index}")),
            AlarmLevel::Emergency,
            &EvaVisuals::default(),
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
        let visuals = EvaVisuals::default();
        let original = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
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
        let Some(EvaGpuPaint::HexTile {
            rect,
            fill,
            mark_fill,
            strike_progress,
            ..
        }) = gpu(&tile)
        else {
            panic!("source tile must use one native GPU primitive");
        };
        assert_eq!(rect.width, 200.0);
        assert!((rect.height - 173.20508).abs() < 0.01);
        assert_eq!(fill, Rgba(1.0, 34.0 / 255.0, 20.0 / 255.0, 1.0));
        assert_eq!(fill.3, 1.0);
        assert_eq!(mark_fill.3, 1.0);
        assert_eq!(strike_progress, 0.0);

        let gradient_colors = [Rgba(1.0, 0.3, 0.1, 1.0), Rgba(1.0, 0.65, 0.1, 1.0)];
        let gradient_tile = emergency_hex_with(
            &original,
            "GRADIENT",
            EmergencyHexOptions {
                gradient_phase: Some(1.25),
                ..Default::default()
            },
            &EvaVisuals {
                gradient: gradient_colors.to_vec(),
                ..Default::default()
            },
        );
        assert!(matches!(
            gpu(&gradient_tile),
            Some(EvaGpuPaint::HexTile {
                fill_gradient: Some(colors),
                gradient_phase: Some(phase),
                ..
            }) if colors == gradient_colors && phase == 0.25
        ));

        let modern = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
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
            Some(EvaGpuPaint::HexTile {
                fill: outline_fill,
                mark_fill: outline_mark,
                grain: outline_grain,
                ..
            }),
            Some(EvaGpuPaint::HexTile {
                fill: lit_fill,
                mark_fill: lit_mark,
                ..
            }),
        ) = (gpu(&outline), gpu(&lit))
        else {
            panic!("FUI variants must use native GPU primitives");
        };
        assert_eq!(outline_fill.3, 0.18);
        assert_eq!(outline_mark.3, 0.0);
        assert_eq!(outline_grain, 0.0);
        assert_eq!(lit_fill.3, 0.72);
        assert_eq!(lit_mark.3, 0.85);
        let textured = emergency_hex_with(
            &original,
            "ALERT",
            EmergencyHexOptions {
                grain: 0.26,
                ..Default::default()
            },
            &visuals,
        );
        assert!(matches!(
            gpu(&textured),
            Some(EvaGpuPaint::HexTile { grain, .. }) if grain == 0.26
        ));

        let mut palette = original.palette;
        palette.danger = Rgba(0.2, 0.4, 0.6, 1.0);
        let recolored = emergency_hex_with(
            &original.with_palette(palette),
            "ALERT",
            EmergencyHexOptions::default(),
            &visuals,
        );
        assert!(
            matches!(gpu(&recolored), Some(EvaGpuPaint::HexTile { fill, .. })
            if fill == palette.danger)
        );
    }

    #[test]
    fn emergency_hex_palette_roles_override_independently() {
        let mut theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        theme.palette.focus = Rgba(0.1, 0.2, 0.3, 1.0);
        let stock = emergency_hex_with(
            &theme,
            "EMERGENCY",
            EmergencyHexOptions::default(),
            &EvaVisuals::default(),
        );
        assert!(matches!(
            gpu(&stock),
            Some(EvaGpuPaint::HexTile { fill, .. })
                if fill == Rgba(1.0, 34.0 / 255.0, 20.0 / 255.0, 1.0)
        ));
        theme.palette.danger = Rgba(0.2, 0.7, 0.8, 1.0);
        let custom = emergency_hex_with(
            &theme,
            "EMERGENCY",
            EmergencyHexOptions::default(),
            &EvaVisuals::default(),
        );
        assert!(matches!(
            gpu(&custom),
            Some(EvaGpuPaint::HexTile { fill, .. })
                if fill == theme.palette.danger
        ));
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
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let dialog = alert_dialog(
            &theme,
            "Stop?",
            "Disconnect this channel?",
            vec![
                ModalAction::new("cancel", "Cancel"),
                ModalAction::new("stop", "Stop"),
            ],
            &EvaVisuals::default(),
        );
        let content = dialog.content.as_ref().unwrap();
        assert_eq!(content.children[0].key.as_deref(), Some("modal:hazard"));
        assert_eq!(
            content.children[0]
                .style
                .as_ref()
                .and_then(|style| style.0.get(&UiStyleProperty::ZIndex)),
            Some(&UiStyleValue::Integer(10_003))
        );
        assert!(matches!(
            gpu(&content.children[0]),
            Some(EvaGpuPaint::AlarmTape {
                mode: AlarmTapeMode::HatchWide,
                ..
            })
        ));
        assert_eq!(
            content.children[1].children[0].key.as_deref(),
            Some("modal:jp")
        );
        let appearance = dialog.appearance.unwrap_or_default();
        assert!(!appearance.action_styles.contains_key("cancel"));
        assert!(appearance.action_styles.contains_key("stop"));
        assert!(appearance.action_effects.is_some());
        assert!(appearance.action_effects_by_id.contains_key("stop"));
    }

    #[test]
    fn source_dialogs_keep_interactive_body_keys_inside_the_focus_scope() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let body = || WidgetNode::button("CHOOSE UNIT").with_key("unit-choice");
        let dialog = dialog_with_content(
            &theme,
            "設定",
            "Entry plug configuration",
            "Select a unit",
            body(),
            vec![ModalAction::new("commit", "COMMIT")],
            &EvaVisuals::default(),
        );
        let inner = &dialog
            .content
            .as_ref()
            .expect("custom dialog body")
            .children[0];
        assert_eq!(inner.children[3].key.as_deref(), Some("modal:body"));
        assert_eq!(
            inner.children[3].children[0].key.as_deref(),
            Some("unit-choice")
        );
        let alert = alert_dialog_with_content(
            &theme,
            "Stop?",
            "Disconnect this channel?",
            body(),
            vec![ModalAction::new("stop", "STOP")],
            &EvaVisuals::default(),
        );
        let inner = &alert.content.as_ref().expect("custom alert body").children[1];
        assert_eq!(
            inner.children[3].children[0].key.as_deref(),
            Some("unit-choice")
        );
    }

    #[test]
    fn source_dialog_uses_distinct_title_and_description_roles() {
        let theme = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let appearance = dialog_appearance(&theme, EvaTone::Live, &EvaVisuals::default());
        assert_eq!(
            appearance.title_font_face,
            Some(theme.typography.face(EvaFontRole::Action).clone())
        );
        assert_eq!(
            appearance.message_font_face,
            Some(theme.typography.face(EvaFontRole::Mono).clone())
        );
        assert_eq!(
            appearance.title_style.0.get(&UiStyleProperty::FontSize),
            Some(&UiStyleValue::Scalar(22.0))
        );
        assert_eq!(
            appearance.message_style.0.get(&UiStyleProperty::FontSize),
            Some(&UiStyleValue::Scalar(12.5))
        );
        assert_eq!(appearance.title_letter_spacing, Some(1.1));
        assert_eq!(appearance.max_width, 480.0);
        let live_glow = appearance
            .card_effects
            .as_ref()
            .and_then(|effects| effects.edge_glow.as_ref())
            .expect("Original Dialog source glow");
        assert_eq!((live_glow.blur, live_glow.strength), (8.0, 0.25));
        assert_eq!(
            appearance.title_style.0.get(&UiStyleProperty::ZIndex),
            Some(&UiStyleValue::Integer(10_004))
        );
        let modern = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
        let modern_appearance = dialog_appearance(&modern, EvaTone::Live, &EvaVisuals::default());
        assert_eq!(
            modern_appearance
                .title_style
                .0
                .get(&UiStyleProperty::FontSize),
            Some(&UiStyleValue::Scalar(18.0))
        );
        assert_eq!(modern_appearance.title_letter_spacing, Some(0.9));
        assert!(
            modern_appearance
                .card_effects
                .as_ref()
                .is_some_and(|effects| effects.edge_glow.is_none())
        );
        let emergency = dialog_appearance(&theme, EvaTone::Danger, &EvaVisuals::default());
        let emergency_glow = emergency
            .card_effects
            .as_ref()
            .and_then(|effects| effects.edge_glow.as_ref())
            .expect("Original Alert Dialog source glow");
        assert_eq!((emergency_glow.blur, emergency_glow.strength), (9.0, 0.32));
        let disabled = dialog_appearance(
            &theme,
            EvaTone::Live,
            &EvaVisuals {
                glow_strength: Some(0.0),
                ..Default::default()
            },
        );
        assert!(
            disabled
                .card_effects
                .as_ref()
                .is_some_and(|effects| effects.edge_glow.is_none())
        );
    }
}
