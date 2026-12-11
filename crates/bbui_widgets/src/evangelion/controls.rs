//! Controls reuse BBUI input models and event routing with scoped visuals.

use super::{EvangelionFontRole, EvangelionTheme, EvangelionTone, EvangelionVisuals, rgb};
use crate::{
    ChoiceTabs, ChoiceTabsCorners, ChoiceTabsVariant, DataTable, InputGroup, RadioGroup,
    UiBorderEffect, UiEdgeGlow, UiVisualEffects, WidgetNode,
};
use bbui_layout::{UiEdges, UiFlexDirection, UiLength};
use bbui_style::{UiInlineStyle, UiStyleProperty, UiStyleValue};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
    Nominal,
    Emergency,
    Monolith,
    /// Extra BBUI treatment outside the source's five variants.
    Ghost,
    /// Legacy alias for `Emergency`.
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
    let mut node = node
        .with_style(style)
        .with_font_face(theme.typography.face(EvangelionFontRole::Body).clone());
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
        ButtonVariant::Secondary => (EvangelionTone::Live, false),
        ButtonVariant::Nominal => (EvangelionTone::Nominal, false),
        ButtonVariant::Emergency | ButtonVariant::Alarm => (EvangelionTone::Danger, true),
        ButtonVariant::Monolith => (EvangelionTone::Neutral, true),
        ButtonVariant::Ghost => (EvangelionTone::Neutral, false),
    };
    let mut appearance = visuals.clone();
    if variant == ButtonVariant::Monolith {
        appearance.background.get_or_insert(rgb(0x050505));
        appearance.foreground.get_or_insert(rgb(0xf4f1ea));
        appearance.border.get_or_insert(rgb(0xf4f1ea));
    }
    let label = label.into();
    let mut node = styled(
        theme,
        WidgetNode::button(label.to_uppercase()).with_accessible_name(label),
        tone,
        &appearance,
        filled,
    )
    .with_font_face(theme.typography.face(EvangelionFontRole::Action).clone())
    .with_height(UiLength::Px(32.0 * theme.density));
    let mut effects = node.visual_effects.take().unwrap_or_default();
    if effects.border.is_none() {
        effects.border = Some(UiBorderEffect::solid(
            appearance.border.unwrap_or(theme.palette.tone(tone)),
            theme.border_width.max(1.5),
            theme.corner_radius,
        ));
    }
    node.with_visual_effects(effects)
}

/// Validated, host-owned pressed values for a native button group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToggleGroupModel {
    options: Vec<(String, String)>,
    pressed: Vec<String>,
    multiple: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToggleGroupError {
    DuplicateId,
    UnknownId,
    MultipleValuesInSingleMode,
}

impl ToggleGroupModel {
    pub fn new(
        options: impl IntoIterator<Item = (String, String)>,
        pressed: impl IntoIterator<Item = String>,
        multiple: bool,
    ) -> Result<Self, ToggleGroupError> {
        let options: Vec<_> = options.into_iter().collect();
        let mut ids = HashSet::with_capacity(options.len());
        if options
            .iter()
            .any(|(id, _)| id.is_empty() || !ids.insert(id))
        {
            return Err(ToggleGroupError::DuplicateId);
        }
        let pressed: Vec<_> = pressed.into_iter().collect();
        if !multiple && pressed.len() > 1 {
            return Err(ToggleGroupError::MultipleValuesInSingleMode);
        }
        let mut selected = HashSet::with_capacity(pressed.len());
        if pressed
            .iter()
            .any(|id| !ids.contains(id) || !selected.insert(id))
        {
            return Err(ToggleGroupError::UnknownId);
        }
        Ok(Self {
            options,
            pressed,
            multiple,
        })
    }

    pub fn pressed(&self) -> &[String] {
        &self.pressed
    }

    pub fn multiple(&self) -> bool {
        self.multiple
    }

    /// Apply the ID from a BBUI button event and return the new controlled values.
    pub fn press(&mut self, id: &str) -> Result<&[String], ToggleGroupError> {
        if !self.options.iter().any(|(candidate, _)| candidate == id) {
            return Err(ToggleGroupError::UnknownId);
        }
        if let Some(at) = self.pressed.iter().position(|candidate| candidate == id) {
            self.pressed.remove(at);
        } else {
            if !self.multiple {
                self.pressed.clear();
            }
            self.pressed.push(id.to_owned());
        }
        Ok(&self.pressed)
    }

    pub fn view(&self, theme: &EvangelionTheme, visuals: &EvangelionVisuals) -> WidgetNode {
        toggle_group(
            theme,
            self.options.iter().map(|(id, label)| {
                (
                    id.clone(),
                    label.clone(),
                    self.pressed.iter().any(|value| value == id),
                )
            }),
            visuals,
        )
    }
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

/// A controlled set of native checkboxes keyed by stable source IDs.
pub fn checkbox_group(
    theme: &EvangelionTheme,
    options: impl IntoIterator<Item = (String, String, bool)>,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    WidgetNode::column(
        options
            .into_iter()
            .map(|(id, label, checked)| checkbox(theme, label, checked, visuals).with_key(id)),
    )
    .with_role("group")
    .with_gap(7.0 * theme.density)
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

/// Text field with a shared focus frame and the source's clear affordance.
pub fn input_with_clear(
    theme: &EvangelionTheme,
    value: impl Into<String>,
    placeholder: impl Into<String>,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    styled(
        theme,
        WidgetNode::input_group(
            value,
            placeholder,
            InputGroup {
                leading_icon: None,
                clearable: true,
                clear_label: Some("CLR".into()),
                shortcut_hint: None,
            },
        ),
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

/// Segments may override the selected fill with semantic colors such as mint or alert.
pub fn segmented_control_with_tones(
    theme: &EvangelionTheme,
    options: impl IntoIterator<Item = (String, EvangelionTone)>,
    selected: usize,
    visuals: &EvangelionVisuals,
) -> WidgetNode {
    let options: Vec<_> = options.into_iter().collect();
    let colors = options.iter().map(|(_, tone)| match tone {
        EvangelionTone::Neutral | EvangelionTone::Live => None,
        tone => Some(theme.palette.tone(*tone)),
    });
    let tabs = ChoiceTabs::new(options.iter().map(|(label, _)| label.clone()), selected)
        .with_variant(ChoiceTabsVariant::Outline)
        .with_corners(if theme.corner_radius == 0.0 {
            ChoiceTabsCorners::Square
        } else {
            ChoiceTabsCorners::Rounded
        })
        .with_selected_colors(colors);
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
        let mut appearance = visuals.clone();
        if !selected {
            appearance.foreground.get_or_insert(theme.palette.live);
        }
        let mut node = styled(
            theme,
            WidgetNode::button(label.clone()).with_key(id),
            if selected {
                EvangelionTone::Nominal
            } else {
                EvangelionTone::Live
            },
            &appearance,
            selected,
        );
        let mut effects = node.visual_effects.take().unwrap_or_default();
        if effects.border.is_none() {
            effects.border = Some(UiBorderEffect::solid(
                if selected {
                    theme.palette.nominal
                } else {
                    theme.palette.border
                },
                theme.border_width.max(1.5),
                theme.corner_radius,
            ));
        }
        node.with_visual_effects(effects)
            .with_toggle_pressed(selected)
            .with_accessible_name(format!("{label}, {}", if selected { "on" } else { "off" }))
    });
    WidgetNode::flex(UiFlexDirection::Row, true, children)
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

    #[test]
    fn controlled_toggle_group_enforces_single_and_multiple_selection() {
        let options = || {
            [
                ("01".into(), "Amygdala".into()),
                ("02".into(), "Hippocampus".into()),
                ("05".into(), "A10 synapse".into()),
            ]
        };
        let Ok(mut single) = ToggleGroupModel::new(options(), ["01".into()], false) else {
            panic!("valid single group");
        };
        assert!(single.press("05").is_ok());
        assert_eq!(single.pressed(), &["05"]);
        assert!(single.press("05").is_ok());
        assert!(single.pressed().is_empty());
        assert_eq!(single.press("missing"), Err(ToggleGroupError::UnknownId));
        assert!(matches!(
            ToggleGroupModel::new(options(), ["01".into(), "02".into()], false),
            Err(ToggleGroupError::MultipleValuesInSingleMode)
        ));
        let Ok(mut multiple) = ToggleGroupModel::new(options(), ["01".into()], true) else {
            panic!("valid multiple group");
        };
        assert!(multiple.press("05").is_ok());
        assert_eq!(multiple.pressed(), &["01", "05"]);
    }

    #[test]
    fn all_five_source_button_variants_keep_native_button_semantics() {
        let theme = EvangelionTheme::default();
        for variant in [
            ButtonVariant::Primary,
            ButtonVariant::Secondary,
            ButtonVariant::Nominal,
            ButtonVariant::Emergency,
            ButtonVariant::Monolith,
        ] {
            let node = button(&theme, "EXECUTE", variant, &EvangelionVisuals::default());
            assert!(matches!(node.spec, crate::WidgetSpec::Button { .. }));
            assert!(node.enabled);
        }
    }
}
