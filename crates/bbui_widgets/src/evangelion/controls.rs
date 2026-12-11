//! Controls reuse BBUI input models and event routing with scoped visuals.

use super::{EvangelionTheme, EvangelionTone, EvangelionVisuals};
use crate::{
    ChoiceTabs, ChoiceTabsCorners, ChoiceTabsVariant, DataTable, InputGroup, RadioGroup,
    UiBorderEffect, UiEdgeGlow, UiVisualEffects, WidgetNode,
};
use bbui_layout::{UiEdges, UiLength};
use bbui_style::{UiInlineStyle, UiStyleProperty, UiStyleValue};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
    Ghost,
    Alarm,
}

fn styled(
    theme: &EvangelionTheme,
    node: WidgetNode,
    tone: EvangelionTone,
    visuals: &EvangelionVisuals,
    filled: bool,
) -> WidgetNode {
    let accent = visuals.accent.unwrap_or(theme.palette.tone(tone));
    let mut style = UiInlineStyle::default();
    style.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(visuals.foreground.unwrap_or(if filled {
            theme.palette.background
        } else {
            theme.palette.text
        })),
    );
    style.set(
        UiStyleProperty::Background,
        UiStyleValue::Color(visuals.background.unwrap_or(if filled {
            accent
        } else {
            theme.palette.surface
        })),
    );
    style.set(
        UiStyleProperty::BorderColor,
        UiStyleValue::Color(visuals.border.unwrap_or(accent)),
    );
    style.set(
        UiStyleProperty::FocusColor,
        UiStyleValue::Color(theme.palette.focus),
    );
    style.set(UiStyleProperty::AccentColor, UiStyleValue::Color(accent));
    style.set(
        UiStyleProperty::MutedForeground,
        UiStyleValue::Color(theme.palette.muted),
    );
    style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(theme.border_width),
    );
    style.set(
        UiStyleProperty::CornerRadius,
        UiStyleValue::Scalar(theme.corner_radius),
    );
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(13.0 * theme.font_scale),
    );
    let mut node = node.with_style(style);
    if !visuals.gradient.is_empty() || visuals.glow_strength.is_some() {
        let mut effects = UiVisualEffects::default();
        if !visuals.gradient.is_empty() {
            effects.border = Some(UiBorderEffect::gradient(
                visuals.gradient.iter().copied(),
                theme.border_width,
                theme.corner_radius,
            ));
        }
        if let Some(strength) = visuals.glow_strength.filter(|value| *value > 0.0) {
            effects.edge_glow =
                Some(UiEdgeGlow::solid(accent, 8.0, 1.0).with_strength(strength.clamp(0.0, 1.0)));
        }
        node = node.with_visual_effects(effects);
    }
    node
}

pub fn button(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    variant: ButtonVariant,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let (tone, filled) = match variant {
        ButtonVariant::Primary => (EvangelionTone::Live, true),
        ButtonVariant::Secondary => (EvangelionTone::Secondary, false),
        ButtonVariant::Ghost => (EvangelionTone::Neutral, false),
        ButtonVariant::Alarm => (EvangelionTone::Danger, true),
    };
    styled(theme, WidgetNode::button(label), tone, visuals, filled)
        .with_height(UiLength::Px(32.0 * theme.density))
}

pub fn checkbox(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    checked: bool,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    styled(
        theme,
        WidgetNode::checkbox(label, checked),
        EvangelionTone::Live,
        visuals,
        false,
    )
}

pub fn input(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    value: impl Into<String>,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    styled(
        theme,
        WidgetNode::text_field(label, value),
        EvangelionTone::Live,
        visuals,
        false,
    )
}

pub fn search_input(
    theme: &EvangelionTheme,
    value: impl Into<String>,
    placeholder: impl Into<String>,
    shortcut_hint: Option<&str>,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let mut group = InputGroup::search();
    if let Some(hint) = shortcut_hint {
        group = group.with_shortcut(hint);
    }
    styled(
        theme,
        WidgetNode::input_group(value, placeholder, group),
        EvangelionTone::Live,
        visuals,
        false,
    )
}

pub fn textarea(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    value: impl Into<String>,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    styled(
        theme,
        WidgetNode::text_area(label, value),
        EvangelionTone::Live,
        visuals,
        false,
    )
}

pub fn radio_group(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    options: impl IntoIterator<Item = impl Into<String>>,
    selected: Option<usize>,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    styled(
        theme,
        WidgetNode::radio_group(label, RadioGroup::new(options, selected)),
        EvangelionTone::Live,
        visuals,
        false,
    )
}

pub fn segmented_control(
    theme: &EvangelionTheme,
    options: impl IntoIterator<Item = impl Into<String>>,
    selected: usize,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let tabs = ChoiceTabs::new(options, selected)
        .with_variant(ChoiceTabsVariant::Outline)
        .with_corners(if theme.corner_radius == 0.0 {
            ChoiceTabsCorners::Square
        } else {
            ChoiceTabsCorners::Rounded
        });
    styled(
        theme,
        WidgetNode::choice_tabs(tabs),
        EvangelionTone::Live,
        visuals,
        false,
    )
}

pub fn select(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    options: impl IntoIterator<Item = impl Into<String>>,
    selected: Option<usize>,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    styled(
        theme,
        WidgetNode::dropdown(label, options, selected),
        EvangelionTone::Live,
        visuals,
        false,
    )
}

pub fn slider(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    styled(
        theme,
        WidgetNode::slider_range(label, value, min, max, step),
        EvangelionTone::Live,
        visuals,
        false,
    )
}

/// One toggle per stable ID. BBUI button events carry the key back to the host.
pub fn toggle_group(
    theme: &EvangelionTheme,
    options: impl IntoIterator<Item = (String, String, bool)>,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let children = options.into_iter().map(|(id, label, selected)| {
        styled(
            theme,
            WidgetNode::button(label.clone()).with_key(id),
            EvangelionTone::Live,
            visuals,
            selected,
        )
        .with_accessible_name(format!("{label}, {}", if selected { "on" } else { "off" }))
    });
    WidgetNode::row(children)
        .with_role("group")
        .with_gap(4.0 * theme.density)
        .with_padding(UiEdges::all(2.0 * theme.density))
}

pub fn tabs(
    theme: &EvangelionTheme,
    options: impl IntoIterator<Item = impl Into<String>>,
    selected: usize,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let tabs = ChoiceTabs::new(options, selected)
        .with_variant(ChoiceTabsVariant::Underline)
        .with_corners(ChoiceTabsCorners::Square);
    styled(
        theme,
        WidgetNode::choice_tabs(tabs),
        EvangelionTone::Live,
        visuals,
        false,
    )
}

pub fn table(
    theme: &EvangelionTheme,
    label: impl Into<String>,
    mut data: DataTable,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    data.row_height = (26.0 * theme.density).round() as u32;
    styled(
        theme,
        WidgetNode::data_table(label, data),
        EvangelionTone::Live,
        visuals,
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_ids_and_selection_are_stable() {
        let node = toggle_group(
            &EvangelionTheme::default(),
            [
                ("a".into(), "Alpha".into(), true),
                ("b".into(), "Beta".into(), false),
            ],
            &EvangelionVisuals::default(),
        );
        assert_eq!(node.children[0].key.as_deref(), Some("a"));
        assert_eq!(node.children[1].key.as_deref(), Some("b"));
        assert_eq!(
            node.children[0].accessible_name.as_deref(),
            Some("Alpha, on")
        );
    }
}
