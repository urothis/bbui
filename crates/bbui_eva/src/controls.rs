//! Controls reuse BBUI input models and event routing with scoped visuals.

use super::{EvaFontRole, EvaPreset, EvaTheme, EvaTone, EvaVisuals};
use bbui_layout::{UiAlign, UiEdges, UiFlexDirection, UiJustify, UiLayoutNode, UiLength};
use bbui_style::{UiInlineStyle, UiStyleProperty, UiStyleValue};
use bbui_widgets::{
    Checkbox, CheckboxTreatment, ChoiceTabSemantics, ChoiceTabs, ChoiceTabsCorners,
    ChoiceTabsTreatment, ChoiceTabsVariant, ControlFrameTreatment, DataTable, Dropdown,
    DropdownPopupMetrics, DropdownTreatment, InputGroup, Label, PressVisualScale, RadioGroup,
    RadioRowMetrics, RangeSlider, UiBorderEffect, UiEdgeGlow, UiVisualEffects, WidgetNode,
    WidgetSpec,
};
use bevy_ecs::component::Component;
use std::collections::HashSet;

fn rgb(hex: u32) -> bbui_style::Rgba {
    bbui_style::Rgba(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
        1.0,
    )
}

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
    theme: &EvaTheme,
    node: WidgetNode,
    tone: EvaTone,
    visuals: &EvaVisuals,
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
        .with_font_face(theme.typography.face(EvaFontRole::Body).clone());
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
    theme: &EvaTheme,
    label: impl Into<String>,
    variant: ButtonVariant,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let fui = theme.preset != EvaPreset::Original;
    let (tone, filled) = match variant {
        ButtonVariant::Primary => (EvaTone::Live, true),
        ButtonVariant::Secondary => (EvaTone::Live, false),
        ButtonVariant::Nominal => (EvaTone::Nominal, false),
        ButtonVariant::Emergency | ButtonVariant::Alarm => (EvaTone::Danger, !fui),
        ButtonVariant::Monolith => (EvaTone::Neutral, !fui),
        ButtonVariant::Ghost => (EvaTone::Neutral, false),
    };
    let mut appearance = visuals.clone();
    let (background, foreground, border) = match (fui, variant) {
        (false, ButtonVariant::Primary) => (
            theme.palette.live,
            theme.palette.background,
            theme.palette.live,
        ),
        (false, ButtonVariant::Secondary) => (
            theme.palette.surface,
            theme.palette.live,
            theme.palette.live,
        ),
        (false, ButtonVariant::Nominal) => (
            theme.palette.surface,
            theme.palette.nominal,
            theme.palette.nominal,
        ),
        (false, ButtonVariant::Emergency | ButtonVariant::Alarm) => (
            theme.palette.danger,
            if theme.kind == bbui_style::ThemeKind::Dark {
                rgb(0x4a0700)
            } else {
                theme.palette.background
            },
            theme.palette.danger,
        ),
        (false, ButtonVariant::Monolith) => (rgb(0x050505), rgb(0xf4f1ea), rgb(0xf4f1ea)),
        (true, ButtonVariant::Primary) => (
            theme.palette.live,
            theme.palette.background,
            theme.palette.live,
        ),
        (true, ButtonVariant::Secondary) => (
            theme.palette.raised,
            theme.palette.text,
            theme.palette.raised,
        ),
        (true, ButtonVariant::Nominal | ButtonVariant::Monolith) => (
            theme.palette.surface.with_alpha(0.0),
            theme.palette.text,
            theme.palette.border,
        ),
        (true, ButtonVariant::Emergency | ButtonVariant::Alarm) => (
            theme.palette.danger.with_alpha(0.2),
            theme.palette.danger,
            theme.palette.danger.with_alpha(0.0),
        ),
        (_, ButtonVariant::Ghost) => (
            theme.palette.surface.with_alpha(0.0),
            theme.palette.text,
            theme.palette.border,
        ),
    };
    appearance.background.get_or_insert(background);
    appearance.foreground.get_or_insert(foreground);
    appearance.border.get_or_insert(border);
    let label = label.into();
    let mut node = styled(
        theme,
        WidgetNode::button(label.to_uppercase()).with_accessible_name(label),
        tone,
        &appearance,
        filled,
    )
    .with_font_face(
        theme
            .typography
            .face(if variant == ButtonVariant::Monolith {
                if fui {
                    EvaFontRole::Wide
                } else {
                    EvaFontRole::Serif
                }
            } else {
                EvaFontRole::Action
            })
            .clone(),
    )
    .with_letter_spacing(if fui { 1.2 } else { 1.04 } * theme.font_scale)
    .with_height(UiLength::Px(if fui { 40.0 } else { 32.0 } * theme.density))
    .with_component(PressVisualScale(0.97));
    let border_width = if fui
        && appearance.gradient.is_empty()
        && matches!(
            variant,
            ButtonVariant::Primary
                | ButtonVariant::Secondary
                | ButtonVariant::Emergency
                | ButtonVariant::Alarm
        ) {
        0.0
    } else if fui {
        1.5
    } else {
        2.0
    } * theme.border_width
        * theme.density;
    if let Some(style) = node.style.as_mut() {
        style.set(
            UiStyleProperty::BorderWidth,
            UiStyleValue::Scalar(border_width),
        );
        style.set(
            UiStyleProperty::FontSize,
            UiStyleValue::Scalar(if fui { 12.0 } else { 13.0 } * theme.font_scale),
        );
    }
    let mut effects = node.visual_effects.take().unwrap_or_default();
    if border_width > 0.0 {
        effects.border = Some(if appearance.gradient.is_empty() {
            UiBorderEffect::solid(
                appearance.border.unwrap_or(border),
                border_width,
                theme.corner_radius,
            )
        } else {
            UiBorderEffect::gradient(
                appearance.gradient.iter().copied(),
                border_width,
                theme.corner_radius,
            )
        });
    } else {
        effects.border = None;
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

    pub fn view(&self, theme: &EvaTheme, visuals: &EvaVisuals) -> WidgetNode {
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
    theme: &EvaTheme,
    label: impl Into<String>,
    checked: bool,
    visuals: &EvaVisuals,
) -> WidgetNode {
    styled(
        theme,
        WidgetNode::checkbox(label, checked),
        EvaTone::Live,
        visuals,
        false,
    )
}

/// Source checkbox row with one native hit target and an optional Japanese mark.
pub fn checkbox_row(
    theme: &EvaTheme,
    label: impl Into<String>,
    japanese: Option<&str>,
    checked: bool,
    visuals: &EvaVisuals,
) -> WidgetNode {
    checkbox_row_enabled(theme, label, japanese, checked, true, visuals)
}

/// A source checkbox row with a host-controlled disabled state.
pub fn checkbox_row_enabled(
    theme: &EvaTheme,
    label: impl Into<String>,
    japanese: Option<&str>,
    checked: bool,
    enabled: bool,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let label = label.into();
    let fui = theme.preset != EvaPreset::Original;
    let mut checkbox =
        Checkbox::new(label.clone(), checked).with_treatment(CheckboxTreatment::FramedRow);
    checkbox.enabled = enabled;
    let mut node = styled(
        theme,
        WidgetNode::widget(checkbox).with_accessible_name(
            japanese.map_or_else(|| label.clone(), |mark| format!("{label} {mark}")),
        ),
        EvaTone::Live,
        visuals,
        false,
    );
    let mut layout = UiLayoutNode::row(0.0);
    layout.align_items = UiAlign::Center;
    layout.justify_content = UiJustify::End;
    layout.padding = UiEdges {
        right: 12.0 * theme.density,
        ..UiEdges::ZERO
    };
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
            theme.palette.border.with_alpha(0.0)
        } else {
            theme.palette.border
        })),
    );
    style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(if fui { 0.0 } else { 1.5 } * theme.border_width),
    );
    style.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(visuals.foreground.unwrap_or(theme.palette.text)),
    );
    style.set(
        UiStyleProperty::AccentColor,
        UiStyleValue::Color(visuals.accent.unwrap_or(theme.palette.live)),
    );
    style.set(
        UiStyleProperty::SelectionColor,
        UiStyleValue::Color(if fui {
            theme.palette.live
        } else {
            theme.palette.nominal
        }),
    );
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(14.0 * theme.font_scale),
    );
    node = node
        .with_role("eva-checkbox-row")
        .with_layout(layout)
        .with_style(style)
        .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
        .with_letter_spacing(0.56 * theme.font_scale)
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(41.0 * theme.density));
    if let Some(mark) = japanese {
        let mut mark_style = UiInlineStyle::default();
        mark_style.set(
            UiStyleProperty::Foreground,
            UiStyleValue::Color(if fui {
                theme.palette.live
            } else {
                theme.palette.muted
            }),
        );
        mark_style.set(
            UiStyleProperty::FontSize,
            UiStyleValue::Scalar(13.0 * theme.font_scale),
        );
        node = node.with_child(
            WidgetNode::label(mark)
                .with_role("presentation")
                .with_style(mark_style)
                .with_font_face(theme.typography.face(EvaFontRole::Mincho).clone())
                .with_label_horizontal_scale(0.8)
                .with_hit_test_excluded()
                .with_height(UiLength::Px(18.0 * theme.density)),
        );
    }
    node
}

/// A controlled set of native checkboxes keyed by stable source IDs.
pub fn checkbox_group(
    theme: &EvaTheme,
    options: impl IntoIterator<Item = (String, String, bool)>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    checkbox_group_with_japanese(
        theme,
        options
            .into_iter()
            .map(|(id, label, checked)| (id, label, None, checked)),
        visuals,
    )
}

/// Source checkbox group with stable IDs and optional Japanese marks per row.
pub fn checkbox_group_with_japanese(
    theme: &EvaTheme,
    options: impl IntoIterator<Item = (String, String, Option<String>, bool)>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    checkbox_group_with_japanese_enabled(theme, options, true, visuals)
}

/// A controlled source checklist with a disabled state for the entire group.
pub fn checkbox_group_with_japanese_enabled(
    theme: &EvaTheme,
    options: impl IntoIterator<Item = (String, String, Option<String>, bool)>,
    enabled: bool,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let mut layout = UiLayoutNode::column(8.0 * theme.density);
    layout.max_size[0] = Some(460.0 * theme.density);
    WidgetNode::column(options.into_iter().map(|(id, label, mark, checked)| {
        checkbox_row_enabled(theme, label, mark.as_deref(), checked, enabled, visuals).with_key(id)
    }))
    .with_layout(layout)
    .with_role("group")
    .with_width(UiLength::Fill(1.0))
}

/// Host-owned checked values for a source-style checkbox group.
///
/// The host applies the returned array after handling a checkbox event, then
/// rebuilds the keyed view. A repeated event before reconciliation leaves the
/// model unchanged, as in a controlled checkbox group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckboxGroupModel {
    options: Vec<(String, String, Option<String>)>,
    checked: Vec<String>,
    enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckboxGroupError {
    DuplicateId,
    DuplicateCheckedId,
    UnknownId,
    Disabled,
}

impl CheckboxGroupModel {
    pub fn new(
        options: impl IntoIterator<Item = (String, String, Option<String>)>,
        checked: impl IntoIterator<Item = String>,
    ) -> Result<Self, CheckboxGroupError> {
        let options: Vec<_> = options.into_iter().collect();
        let mut ids = HashSet::with_capacity(options.len());
        if options.iter().any(|(id, _, _)| !ids.insert(id)) {
            return Err(CheckboxGroupError::DuplicateId);
        }
        let checked: Vec<_> = checked.into_iter().collect();
        let mut selected = HashSet::with_capacity(checked.len());
        for id in &checked {
            if !ids.contains(id) {
                return Err(CheckboxGroupError::UnknownId);
            }
            if !selected.insert(id) {
                return Err(CheckboxGroupError::DuplicateCheckedId);
            }
        }
        Ok(Self {
            options,
            checked,
            enabled: true,
        })
    }

    pub fn checked(&self) -> &[String] {
        &self.checked
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Applies one row's native checkbox event to the controlled value array.
    pub fn set_checked(
        &mut self,
        id: &str,
        checked: bool,
    ) -> Result<&[String], CheckboxGroupError> {
        if !self.enabled {
            return Err(CheckboxGroupError::Disabled);
        }
        if !self.options.iter().any(|(candidate, _, _)| candidate == id) {
            return Err(CheckboxGroupError::UnknownId);
        }
        if let Some(index) = self.checked.iter().position(|candidate| candidate == id) {
            if !checked {
                self.checked.remove(index);
            }
        } else if checked {
            self.checked.push(id.to_owned());
        }
        Ok(&self.checked)
    }

    pub fn view(&self, theme: &EvaTheme, visuals: &EvaVisuals) -> WidgetNode {
        checkbox_group_with_japanese_enabled(
            theme,
            self.options.iter().map(|(id, label, mark)| {
                (
                    id.clone(),
                    label.clone(),
                    mark.clone(),
                    self.checked.iter().any(|value| value == id),
                )
            }),
            self.enabled,
            visuals,
        )
    }
}

pub fn input(
    theme: &EvaTheme,
    label: impl Into<String>,
    value: impl Into<String>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let label = label.into();
    source_labeled_field(
        theme,
        &label,
        source_field(
            theme,
            styled(
                theme,
                WidgetNode::text_field("", value).with_accessible_name(label.clone()),
                EvaTone::Live,
                visuals,
                false,
            ),
            visuals,
        )
        .with_height(UiLength::Px(36.0 * theme.density)),
        visuals,
    )
}

fn source_labeled_field(
    theme: &EvaTheme,
    label: &str,
    field: WidgetNode,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let mut label_style = UiInlineStyle::default();
    label_style.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(visuals.accent.unwrap_or(theme.palette.live)),
    );
    label_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(12.0 * theme.font_scale),
    );
    label_style.set(UiStyleProperty::LineHeight, UiStyleValue::Scalar(1.0));
    WidgetNode::column([
        WidgetNode::label(label.to_uppercase())
            .with_style(label_style)
            .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
            .with_letter_spacing(0.96 * theme.font_scale)
            .with_height(UiLength::Px(12.0 * theme.font_scale)),
        field,
    ])
    .with_gap(6.0 * theme.density)
    .with_width(UiLength::Fill(1.0))
    .with_role("group")
}

fn source_field(theme: &EvaTheme, mut node: WidgetNode, visuals: &EvaVisuals) -> WidgetNode {
    let fui = theme.preset != EvaPreset::Original;
    let mut style = node.style.take().unwrap_or_default();
    style.set(
        UiStyleProperty::Background,
        UiStyleValue::Color(visuals.background.unwrap_or(if fui {
            theme.palette.background.with_alpha(0.0)
        } else {
            theme.palette.background
        })),
    );
    style.set(
        UiStyleProperty::BorderColor,
        UiStyleValue::Color(visuals.border.unwrap_or(theme.palette.border)),
    );
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(13.0 * theme.font_scale),
    );
    style.set(UiStyleProperty::LineHeight, UiStyleValue::Scalar(1.4));
    let node = node
        .with_component(if fui {
            ControlFrameTreatment::Underlined
        } else {
            ControlFrameTreatment::Framed
        })
        .with_style(style)
        .with_font_face(theme.typography.face(EvaFontRole::Mono).clone())
        .with_width(UiLength::Fill(1.0));
    if matches!(
        &node.spec,
        WidgetSpec::TextField { .. } | WidgetSpec::TextArea { .. }
    ) || matches!(&node.spec, WidgetSpec::InputGroup { group, .. } if group.leading_icon.is_none())
    {
        node.with_text_inset(10.0 * theme.density, 8.0 * theme.density)
    } else {
        node
    }
}

pub fn search_input(
    theme: &EvaTheme,
    value: impl Into<String>,
    placeholder: impl Into<String>,
    shortcut_hint: Option<&str>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let mut group = InputGroup::search();
    if let Some(hint) = shortcut_hint {
        group = group.with_shortcut(hint);
    }
    source_field(
        theme,
        styled(
            theme,
            WidgetNode::input_group(value, placeholder, group),
            EvaTone::Live,
            visuals,
            false,
        ),
        visuals,
    )
}

/// Text field with a shared focus frame and the source's clear affordance.
pub fn input_with_clear(
    theme: &EvaTheme,
    value: impl Into<String>,
    placeholder: impl Into<String>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    source_field(
        theme,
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
            EvaTone::Live,
            visuals,
            false,
        ),
        visuals,
    )
}

/// Source field label above a clearable input group; the editor keeps one shared frame.
pub fn input_with_clear_labeled(
    theme: &EvaTheme,
    label: impl Into<String>,
    value: impl Into<String>,
    placeholder: impl Into<String>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let label = label.into();
    source_labeled_field(
        theme,
        &label,
        input_with_clear(theme, value, placeholder, visuals)
            .with_accessible_name(label.clone())
            .with_height(UiLength::Px(36.0 * theme.density)),
        visuals,
    )
}

pub fn textarea(
    theme: &EvaTheme,
    label: impl Into<String>,
    value: impl Into<String>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    textarea_with_placeholder(theme, label, value, "", visuals)
}

/// Source textarea with a host-provided placeholder.
pub fn textarea_with_placeholder(
    theme: &EvaTheme,
    label: impl Into<String>,
    value: impl Into<String>,
    placeholder: impl Into<String>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let label = label.into();
    source_labeled_field(
        theme,
        &label,
        source_field(
            theme,
            styled(
                theme,
                WidgetNode::text_area_with_placeholder("", value, placeholder)
                    .with_accessible_name(label.clone()),
                EvaTone::Live,
                visuals,
                false,
            ),
            visuals,
        )
        .with_height(UiLength::Px(80.0 * theme.density)),
        visuals,
    )
}

pub fn radio_group(
    theme: &EvaTheme,
    label: impl Into<String>,
    options: impl IntoIterator<Item = impl Into<String>>,
    selected: Option<usize>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    radio_group_with_japanese(
        theme,
        label,
        options.into_iter().map(|option| (option.into(), None)),
        selected,
        visuals,
    )
}

/// Source radio rows with optional Japanese marks per option and native selection.
pub fn radio_group_with_japanese(
    theme: &EvaTheme,
    label: impl Into<String>,
    options: impl IntoIterator<Item = (String, Option<String>)>,
    selected: Option<usize>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let options: Vec<_> = options.into_iter().collect();
    let mut group = RadioGroup::new(options.iter().map(|(label, _)| label.clone()), selected);
    group.row_metrics = Some(RadioRowMetrics::new(20, 41, 8));
    for (option, (_, mark)) in group.options.iter_mut().zip(&options) {
        option.trailing_label = mark.clone();
    }
    let fui = theme.preset != EvaPreset::Original;
    let mut node = styled(
        theme,
        WidgetNode::radio_group(label, group),
        EvaTone::Live,
        visuals,
        false,
    );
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
            theme.palette.border.with_alpha(0.0)
        } else {
            theme.palette.border
        })),
    );
    style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(if fui { 0.0 } else { 1.5 } * theme.border_width),
    );
    style.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(visuals.foreground.unwrap_or(theme.palette.text)),
    );
    style.set(
        UiStyleProperty::AccentColor,
        UiStyleValue::Color(visuals.accent.unwrap_or(theme.palette.live)),
    );
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(14.0 * theme.font_scale),
    );
    style.set(UiStyleProperty::LineHeight, UiStyleValue::Scalar(1.1));
    let mut layout = UiLayoutNode::column(8.0 * theme.density);
    layout.padding.top = 20.0 * theme.density;
    layout.max_size[0] = Some(460.0 * theme.density);
    let count = options.len() as f32;
    node = node
        .with_role("eva-radio-group")
        .with_layout(layout)
        .with_style(style)
        .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
        .with_letter_spacing(0.56 * theme.font_scale)
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(
            (20.0 + count * 41.0 + (count - 1.0).max(0.0) * 8.0) * theme.density,
        ));
    for (_, mark) in options {
        let mut row_layout = UiLayoutNode::row(0.0);
        row_layout.align_items = UiAlign::Center;
        row_layout.justify_content = UiJustify::End;
        row_layout.padding.right = 12.0 * theme.density;
        let mut row = WidgetNode::row([])
            .with_layout(row_layout)
            .with_width(UiLength::Fill(1.0))
            .with_height(UiLength::Px(41.0 * theme.density));
        if let Some(mark) = mark {
            let mut mark_layout =
                UiLayoutNode::leaf(UiLength::Auto, UiLength::Px(18.0 * theme.density));
            mark_layout.z_index = 20;
            let mut mark_style = UiInlineStyle::default();
            mark_style.set(
                UiStyleProperty::Foreground,
                UiStyleValue::Color(if fui {
                    theme.palette.live
                } else {
                    theme.palette.muted
                }),
            );
            mark_style.set(
                UiStyleProperty::FontSize,
                UiStyleValue::Scalar(13.0 * theme.font_scale),
            );
            row = row.with_child(
                WidgetNode::label(mark)
                    .with_role("presentation")
                    .with_hit_test_excluded()
                    .with_style(mark_style)
                    .with_font_face(theme.typography.face(EvaFontRole::Mincho).clone())
                    .with_layout(mark_layout),
            );
        }
        node = node.with_child(row.with_role("presentation").with_hit_test_excluded());
    }
    node
}

/// Source-style Radio Group with stable values separate from display labels.
/// The host maps native `WidgetValue::Option` indices through `EvaOptionValues`.
pub fn radio_group_by_value(
    theme: &EvaTheme,
    label: impl Into<String>,
    options: impl IntoIterator<Item = (String, String, Option<String>)>,
    selected_value: Option<&str>,
    visuals: &EvaVisuals,
) -> Result<WidgetNode, EvaOptionError> {
    let mut values = Vec::new();
    let mut labels = Vec::new();
    for (value, label, mark) in options {
        values.push(value);
        labels.push((label, mark));
    }
    let (values, selected) = option_values(values, selected_value)?;
    Ok(radio_group_with_japanese(theme, label, labels, selected, visuals).with_component(values))
}

pub fn segmented_control(
    theme: &EvaTheme,
    options: impl IntoIterator<Item = impl Into<String>>,
    selected: usize,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let tabs = ChoiceTabs::new(options, selected);
    let count = tabs.options.len();
    let mut tabs = tabs
        .with_variant(ChoiceTabsVariant::Outline)
        .with_treatment(ChoiceTabsTreatment::Segmented {
            subtle: theme.preset != EvaPreset::Original,
        })
        .with_corners(if theme.corner_radius == 0.0 {
            ChoiceTabsCorners::Square
        } else {
            ChoiceTabsCorners::Rounded
        });
    if theme.preset == EvaPreset::Original {
        tabs = tabs
            .with_selected_foregrounds(std::iter::repeat_n(Some(theme.palette.background), count));
    }
    let mut node = styled(
        theme,
        WidgetNode::choice_tabs(tabs),
        EvaTone::Live,
        visuals,
        false,
    )
    .with_role(if theme.preset == EvaPreset::Original {
        "eva-segmented"
    } else {
        "eva-segmented-fui"
    })
    .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
    .with_letter_spacing(
        if theme.preset == EvaPreset::Original {
            0.72
        } else {
            0.6
        } * theme.font_scale,
    );
    apply_segmented_visuals(theme, &mut node, visuals);
    let style = node.style.get_or_insert_with(UiInlineStyle::default);
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(12.0 * theme.font_scale),
    );
    style.set(UiStyleProperty::LineHeight, UiStyleValue::Scalar(1.0));
    node
}

/// Segments may override the selected fill with semantic colors such as mint or alert.
pub fn segmented_control_with_tones(
    theme: &EvaTheme,
    options: impl IntoIterator<Item = (String, EvaTone)>,
    selected: usize,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let options: Vec<_> = options.into_iter().collect();
    let fui = theme.preset != EvaPreset::Original;
    let colors = options.iter().map(|(_, tone)| match tone {
        EvaTone::Neutral | EvaTone::Live => None,
        EvaTone::Nominal if fui => Some(theme.palette.muted.with_alpha(0.08)),
        EvaTone::Danger if fui => Some(theme.palette.danger.with_alpha(0.26)),
        tone if fui => Some(theme.palette.tone(*tone).with_alpha(0.12)),
        tone => Some(theme.palette.tone(*tone)),
    });
    let selected_foregrounds = options.iter().map(|(_, tone)| {
        Some(if fui {
            if *tone == EvaTone::Danger {
                theme.palette.danger
            } else {
                theme.palette.text
            }
        } else {
            match (theme.kind, tone) {
                (bbui_style::ThemeKind::Dark, EvaTone::Nominal) => rgb(0x050a07),
                (bbui_style::ThemeKind::Dark, EvaTone::Danger) => rgb(0x4a0700),
                _ => theme.palette.background,
            }
        })
    });
    let mut tabs = ChoiceTabs::new(options.iter().map(|(label, _)| label.clone()), selected)
        .with_variant(ChoiceTabsVariant::Outline)
        .with_treatment(ChoiceTabsTreatment::Segmented {
            subtle: theme.preset != EvaPreset::Original,
        })
        .with_corners(if theme.corner_radius == 0.0 {
            ChoiceTabsCorners::Square
        } else {
            ChoiceTabsCorners::Rounded
        })
        .with_selected_colors(colors);
    tabs = tabs.with_selected_foregrounds(selected_foregrounds);
    let mut node = styled(
        theme,
        WidgetNode::choice_tabs(tabs),
        EvaTone::Live,
        visuals,
        false,
    )
    .with_role(if theme.preset == EvaPreset::Original {
        "eva-segmented"
    } else {
        "eva-segmented-fui"
    })
    .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
    .with_letter_spacing(
        if theme.preset == EvaPreset::Original {
            0.72
        } else {
            0.6
        } * theme.font_scale,
    );
    apply_segmented_visuals(theme, &mut node, visuals);
    let style = node.style.get_or_insert_with(UiInlineStyle::default);
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(12.0 * theme.font_scale),
    );
    style.set(UiStyleProperty::LineHeight, UiStyleValue::Scalar(1.0));
    node
}

fn apply_segmented_visuals(theme: &EvaTheme, node: &mut WidgetNode, visuals: &EvaVisuals) {
    if theme.preset != EvaPreset::Original {
        let style = node.style.get_or_insert_with(UiInlineStyle::default);
        if visuals.background.is_none() {
            style.set(
                UiStyleProperty::Background,
                UiStyleValue::Color(match (theme.preset, theme.kind) {
                    (EvaPreset::Modern, bbui_style::ThemeKind::Dark) => rgb(0x27272a),
                    (EvaPreset::Mono, bbui_style::ThemeKind::Dark) => rgb(0x212121),
                    _ => theme.palette.raised,
                }),
            );
        }
        if visuals.border.is_none() {
            style.set(
                UiStyleProperty::BorderColor,
                UiStyleValue::Color(theme.palette.border),
            );
        }
    }
}

/// Stable source values attached to a native option control for host event mapping.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct EvaOptionValues(Vec<String>);

impl EvaOptionValues {
    pub fn values(&self) -> &[String] {
        &self.0
    }

    pub fn value_at(&self, index: Option<usize>) -> Option<&str> {
        index.and_then(|index| self.0.get(index).map(String::as_str))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvaOptionError {
    DuplicateValue(String),
    UnknownSelection(String),
}

impl std::fmt::Display for EvaOptionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateValue(value) => write!(f, "duplicate option value: {value}"),
            Self::UnknownSelection(value) => write!(f, "unknown option value: {value}"),
        }
    }
}

impl std::error::Error for EvaOptionError {}

fn option_values(
    values: Vec<String>,
    selected_value: Option<&str>,
) -> Result<(EvaOptionValues, Option<usize>), EvaOptionError> {
    let mut seen = HashSet::with_capacity(values.len());
    for value in &values {
        if !seen.insert(value.as_str()) {
            return Err(EvaOptionError::DuplicateValue(value.clone()));
        }
    }
    let selected = match selected_value {
        Some(value) => Some(
            values
                .iter()
                .position(|candidate| candidate == value)
                .ok_or_else(|| EvaOptionError::UnknownSelection(value.to_owned()))?,
        ),
        None => None,
    };
    Ok((EvaOptionValues(values), selected))
}

/// Source-style Select with stable option values separate from display labels.
/// The host maps native `WidgetValue::Option` indices through `EvaOptionValues`.
pub fn select_by_value(
    theme: &EvaTheme,
    label: impl Into<String>,
    options: impl IntoIterator<Item = (String, String)>,
    selected_value: Option<&str>,
    visuals: &EvaVisuals,
) -> Result<WidgetNode, EvaOptionError> {
    let mut values = Vec::new();
    let mut labels = Vec::new();
    for (value, label) in options {
        values.push(value);
        labels.push(label);
    }
    let (values, selected) = option_values(values, selected_value)?;
    Ok(select(theme, label, labels, selected, visuals).with_component(values))
}

pub fn select(
    theme: &EvaTheme,
    label: impl Into<String>,
    options: impl IntoIterator<Item = impl Into<String>>,
    selected: Option<usize>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let fui = theme.preset != EvaPreset::Original;
    let mut node = styled(
        theme,
        WidgetNode::widget(
            Dropdown::new(options, selected)
                .with_treatment(DropdownTreatment::Framed { subtle: fui }),
        )
        .with_component(Label::new(label)),
        EvaTone::Live,
        visuals,
        false,
    );
    let mut style = node.style.take().unwrap_or_default();
    style.set(
        UiStyleProperty::Background,
        UiStyleValue::Color(visuals.background.unwrap_or(if fui {
            theme.palette.surface.with_alpha(0.0)
        } else {
            theme.palette.surface
        })),
    );
    style.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(visuals.foreground.unwrap_or(theme.palette.text)),
    );
    style.set(
        UiStyleProperty::BorderColor,
        UiStyleValue::Color(visuals.border.unwrap_or(if fui {
            theme.palette.border
        } else {
            theme.palette.live
        })),
    );
    style.set(
        UiStyleProperty::AccentColor,
        UiStyleValue::Color(visuals.accent.unwrap_or(theme.palette.live)),
    );
    style.set(
        UiStyleProperty::SelectionColor,
        UiStyleValue::Color(theme.palette.raised),
    );
    style.set(
        UiStyleProperty::BorderWidth,
        UiStyleValue::Scalar(1.5 * theme.border_width),
    );
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(14.0 * theme.font_scale),
    );
    node.with_role(if fui { "eva-select-fui" } else { "eva-select" })
        .with_component(DropdownPopupMetrics::new(30.0, 2.0, 4.0, 230.0))
        .with_style(style)
        .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
        .with_letter_spacing(0.84 * theme.font_scale)
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(36.0 * theme.density))
}

pub fn slider(
    theme: &EvaTheme,
    label: impl Into<String>,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let fui = theme.preset != EvaPreset::Original;
    let mut node = styled(
        theme,
        WidgetNode::slider_range(label.into().to_uppercase(), value, min, max, step),
        EvaTone::Live,
        visuals,
        false,
    );
    let mut style = node.style.take().unwrap_or_default();
    style.set(
        UiStyleProperty::Background,
        UiStyleValue::Color(visuals.background.unwrap_or(theme.palette.background)),
    );
    style.set(
        UiStyleProperty::BorderColor,
        UiStyleValue::Color(visuals.border.unwrap_or(theme.palette.border)),
    );
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(12.0 * theme.font_scale),
    );
    node.with_component(if fui {
        ControlFrameTreatment::Underlined
    } else {
        ControlFrameTreatment::Framed
    })
    .with_style(style)
    .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
    .with_slider_value_face(theme.typography.face(EvaFontRole::Mono).clone())
    .with_letter_spacing(0.96 * theme.font_scale)
    .with_width(UiLength::Fill(1.0))
    .with_height(UiLength::Px(36.0 * theme.density))
}

/// Two-thumb source slider. The host owns the selected pair and receives
/// continuous `RangeChanged` events during pointer or keyboard interaction.
pub fn range_slider(
    theme: &EvaTheme,
    label: impl Into<String>,
    values: [f64; 2],
    min: f64,
    max: f64,
    step: f64,
    visuals: &EvaVisuals,
) -> Result<WidgetNode, &'static str> {
    let fui = theme.preset != EvaPreset::Original;
    let mut range =
        RangeSlider::new(values, min, max, step)?.with_label(label.into().to_uppercase());
    range.value_face = Some(theme.typography.face(EvaFontRole::Mono).clone());
    let mut node = styled(
        theme,
        WidgetNode::widget(range),
        EvaTone::Live,
        visuals,
        false,
    );
    let mut style = node.style.take().unwrap_or_default();
    style.set(
        UiStyleProperty::Background,
        UiStyleValue::Color(visuals.background.unwrap_or(theme.palette.background)),
    );
    style.set(
        UiStyleProperty::BorderColor,
        UiStyleValue::Color(visuals.border.unwrap_or(theme.palette.border)),
    );
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(12.0 * theme.font_scale),
    );
    Ok(node
        .with_component(if fui {
            ControlFrameTreatment::Underlined
        } else {
            ControlFrameTreatment::Framed
        })
        .with_style(style)
        .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
        .with_letter_spacing(0.96 * theme.font_scale)
        .with_width(UiLength::Fill(1.0))
        .with_height(UiLength::Px(36.0 * theme.density)))
}

/// One toggle per stable ID. BBUI button events carry the key back to the host.
pub fn toggle_group(
    theme: &EvaTheme,
    options: impl IntoIterator<Item = (String, String, bool)>,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let fui = theme.preset != EvaPreset::Original;
    let children = options.into_iter().map(|(id, label, selected)| {
        let mut node = styled(
            theme,
            WidgetNode::button(label.clone()).with_key(id),
            EvaTone::Live,
            visuals,
            false,
        );
        let mut style = node.style.take().unwrap_or_default();
        let background = if fui {
            if selected {
                theme.palette.live.with_alpha(0.08)
            } else {
                theme.palette.background.with_alpha(0.0)
            }
        } else if selected {
            theme.palette.nominal
        } else {
            theme.palette.surface
        };
        let foreground = if fui {
            if selected {
                theme.palette.live
            } else {
                theme.palette.live.mix(theme.palette.muted, 0.35)
            }
        } else if selected {
            theme.palette.background
        } else {
            theme.palette.live
        };
        let border = if fui && selected {
            theme.palette.live.with_alpha(0.38)
        } else if selected {
            theme.palette.nominal
        } else {
            theme.palette.border
        };
        style.set(
            UiStyleProperty::Background,
            UiStyleValue::Color(visuals.background.unwrap_or(background)),
        );
        style.set(
            UiStyleProperty::Foreground,
            UiStyleValue::Color(visuals.foreground.unwrap_or(foreground)),
        );
        style.set(
            UiStyleProperty::BorderColor,
            UiStyleValue::Color(visuals.border.unwrap_or(border)),
        );
        style.set(
            UiStyleProperty::FontSize,
            UiStyleValue::Scalar(12.0 * theme.font_scale),
        );
        let mut effects = node.visual_effects.take().unwrap_or_default();
        if effects.border.is_none() {
            effects.border = Some(UiBorderEffect::solid(
                visuals.border.unwrap_or(border),
                theme.border_width.max(1.5),
                theme.corner_radius,
            ));
        }
        node.with_visual_effects(effects)
            .with_style(style)
            .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
            .with_letter_spacing(0.72 * theme.font_scale)
            .with_height(UiLength::Px(30.0 * theme.density))
            .with_toggle_pressed(selected)
    });
    let mut group = WidgetNode::flex(UiFlexDirection::Row, true, children)
        .with_role("group")
        .with_gap(6.0 * theme.density);
    let mut layout = group
        .layout
        .take()
        .unwrap_or_else(|| UiLayoutNode::row(6.0));
    layout.justify_content = UiJustify::Center;
    group.with_layout(layout)
}

pub fn tabs(
    theme: &EvaTheme,
    options: impl IntoIterator<Item = impl Into<String>>,
    selected: usize,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let tabs = ChoiceTabs::new(options, selected)
        .with_variant(ChoiceTabsVariant::Underline)
        .with_corners(ChoiceTabsCorners::Square)
        .with_semantics(ChoiceTabSemantics::Tabs)
        .with_treatment(ChoiceTabsTreatment::Rail {
            subtle: theme.preset != EvaPreset::Original,
        });
    let mut node = styled(
        theme,
        WidgetNode::choice_tabs(tabs),
        EvaTone::Live,
        visuals,
        false,
    );
    let mut style = node.style.take().unwrap_or_default();
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(13.0 * theme.font_scale),
    );
    style.set(
        UiStyleProperty::Background,
        UiStyleValue::Color(
            visuals
                .background
                .unwrap_or(if theme.preset == EvaPreset::Original {
                    theme.palette.raised
                } else {
                    theme.palette.surface
                }),
        ),
    );
    node.with_role(if theme.preset == EvaPreset::Original {
        "eva-tabs"
    } else {
        "eva-tabs-fui"
    })
    .with_tab_list()
    .with_style(style)
    .with_font_face(theme.typography.face(EvaFontRole::Action).clone())
    .with_letter_spacing(0.78 * theme.font_scale)
    .with_width(UiLength::Fill(1.0))
    .with_height(UiLength::Px(32.0 * theme.density))
}

/// Source tab rail and selected panel; the host owns the selected index and panel content.
pub fn tabs_with_panel(
    theme: &EvaTheme,
    options: impl IntoIterator<Item = impl Into<String>>,
    selected: usize,
    panel: WidgetNode,
    visuals: &EvaVisuals,
) -> WidgetNode {
    let options: Vec<String> = options.into_iter().map(Into::into).collect();
    let selected_label = options.get(selected).cloned();
    let rail = tabs(theme, options, selected, visuals);
    let mut panel_style = UiInlineStyle::default();
    panel_style.set(
        UiStyleProperty::Foreground,
        UiStyleValue::Color(visuals.foreground.unwrap_or(theme.palette.text)),
    );
    panel_style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(12.5 * theme.font_scale),
    );
    let mut panel = WidgetNode::column([panel])
        .with_role("tabpanel")
        .with_style(panel_style)
        .with_font_face(theme.typography.face(EvaFontRole::Mono).clone())
        .with_padding(UiEdges::all(16.0 * theme.density));
    if let Some(label) = selected_label {
        panel = panel.with_accessible_name(format!("{label} panel"));
    }
    let mut wrapper = styled(
        theme,
        WidgetNode::column([rail, panel]).with_gap(0.0),
        EvaTone::Live,
        visuals,
        false,
    );
    let mut effects = wrapper.visual_effects.take().unwrap_or_default();
    if effects.border.is_none() {
        effects.border = Some(UiBorderEffect::solid(
            visuals.border.unwrap_or(theme.palette.border),
            theme.border_width.max(1.0),
            theme.corner_radius,
        ));
    }
    wrapper
        .with_role("eva-tabs-container")
        .with_visual_effects(effects)
        .with_width(UiLength::Fill(1.0))
}

pub fn table(
    theme: &EvaTheme,
    label: impl Into<String>,
    mut data: DataTable,
    visuals: &EvaVisuals,
) -> WidgetNode {
    data.row_height = (36.0 * theme.density).round() as u32;
    data.treatment = if theme.preset == EvaPreset::Original {
        bbui_widgets::DataTableTreatment::Framed
    } else {
        bbui_widgets::DataTableTreatment::Underlined
    };
    let mut node = styled(
        theme,
        WidgetNode::data_table(label, data),
        EvaTone::Live,
        visuals,
        false,
    );
    let mut style = node.style.take().unwrap_or_default();
    style.set(
        UiStyleProperty::FontSize,
        UiStyleValue::Scalar(12.5 * theme.font_scale),
    );
    style.set(
        UiStyleProperty::Background,
        UiStyleValue::Color(visuals.background.unwrap_or(theme.palette.surface)),
    );
    style.set(
        UiStyleProperty::BorderColor,
        UiStyleValue::Color(visuals.border.unwrap_or(theme.palette.border)),
    );
    node.with_style(style)
        .with_font_face(theme.typography.face(EvaFontRole::Mono).clone())
        .with_table_header_face(theme.typography.face(EvaFontRole::Action).clone())
        .with_role(if theme.preset == EvaPreset::Original {
            "eva-table"
        } else {
            "eva-table-fui"
        })
        .with_width(UiLength::Fill(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_tabs_replace_controlled_panel_without_replacing_its_semantic_node() {
        use bbui_core::{UiAccessibleName, UiChildren, UiTabList};
        use bbui_style::Theme;
        use bevy_ecs::world::World;

        let mut world = World::new();
        world.init_resource::<Theme>();
        let theme = EvaTheme::default();
        let visuals = EvaVisuals::default();
        let view = |selected, text| {
            tabs_with_panel(
                &theme,
                ["01 ANATOMY", "02 HARMONICS"],
                selected,
                WidgetNode::label(text),
                &visuals,
            )
        };
        let root = bbui_widgets::WidgetTree::new(view(0, "ANATOMY PANEL"))
            .spawn(&mut world, None)
            .unwrap();
        let children = world.get::<UiChildren>(root).unwrap().0.clone();
        let rail = children[0];
        let panel = children[1];
        assert!(world.get::<UiTabList>(rail).is_some());
        assert_eq!(
            world.get::<UiAccessibleName>(panel).unwrap().0,
            "01 ANATOMY panel"
        );
        bbui_widgets::WidgetTree::new(view(1, "HARMONICS PANEL"))
            .reconcile(&mut world, root)
            .unwrap();
        assert_eq!(world.get::<UiChildren>(root).unwrap().0, children);
        assert_eq!(
            world.get::<UiAccessibleName>(panel).unwrap().0,
            "02 HARMONICS panel"
        );
        let content = world.get::<UiChildren>(panel).unwrap().0[0];
        assert!(matches!(
            world.get::<bbui_widgets::Label>(content),
            Some(label) if label.text == "HARMONICS PANEL"
        ));
    }

    #[test]
    fn toggle_ids_and_selection_are_stable() {
        let node = toggle_group(
            &EvaTheme::default(),
            [
                ("a".into(), "Alpha".into(), true),
                ("b".into(), "Beta".into(), false),
            ],
            &EvaVisuals::default(),
        );
        assert_eq!(node.children[0].key.as_deref(), Some("a"));
        assert_eq!(node.children[1].key.as_deref(), Some("b"));
        assert_eq!(node.children[0].toggle_pressed, Some(true));
        assert_eq!(node.children[0].accessible_name, None);
    }

    #[test]
    fn source_toggle_presets_keep_pressed_state_and_color_overrides() {
        use bbui_style::ThemeKind;

        let options = || [("01".into(), "AMYGDALA".into(), true)];
        let original = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let node = toggle_group(&original, options(), &EvaVisuals::default());
        let child = &node.children[0];
        assert_eq!(child.toggle_pressed, Some(true));
        assert_eq!(
            child.layout.as_ref().unwrap().size.height,
            UiLength::Px(30.0)
        );
        assert_eq!(
            child
                .style
                .as_ref()
                .unwrap()
                .0
                .get(&UiStyleProperty::Background),
            Some(&UiStyleValue::Color(original.palette.nominal))
        );
        let modern = EvaTheme::new(EvaPreset::Modern, ThemeKind::Dark);
        let custom = EvaVisuals {
            background: Some(rgb(0x123456)),
            ..Default::default()
        };
        let node = toggle_group(&modern, options(), &custom);
        assert_eq!(
            node.children[0]
                .style
                .as_ref()
                .unwrap()
                .0
                .get(&UiStyleProperty::Background),
            Some(&UiStyleValue::Color(rgb(0x123456)))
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
    fn source_select_values_remain_stable_when_labels_change() {
        use bbui_style::Theme;
        use bevy_ecs::world::World;

        let theme = EvaTheme::default();
        let options = [
            ("kestrel-04".into(), "UNIT KESTREL-04".into()),
            ("falcon-07".into(), "UNIT FALCON-07".into()),
        ];
        let node = select_by_value(
            &theme,
            "ASSIGNMENT",
            options.clone(),
            Some("falcon-07"),
            &EvaVisuals::default(),
        )
        .unwrap();
        let values = node.component::<EvaOptionValues>().unwrap();
        assert_eq!(values.value_at(Some(1)), Some("falcon-07"));
        assert_eq!(values.value_at(None), None);
        let WidgetSpec::Registered(model) = &node.spec else {
            panic!("native dropdown expected");
        };
        assert_eq!(model.get::<Dropdown>().unwrap().selected, Some(1));
        let cleared = select_by_value(
            &theme,
            "ASSIGNMENT",
            options.clone(),
            None,
            &EvaVisuals::default(),
        )
        .unwrap();
        let WidgetSpec::Registered(cleared_model) = &cleared.spec else {
            panic!("native dropdown expected");
        };
        assert_eq!(cleared_model.get::<Dropdown>().unwrap().selected, None);
        let relabeled = select_by_value(
            &theme,
            "ASSIGNMENT",
            [("kestrel-04".into(), "KESTREL".into()), options[1].clone()],
            Some("falcon-07"),
            &EvaVisuals::default(),
        )
        .unwrap();
        let WidgetSpec::Registered(model) = &relabeled.spec else {
            panic!("native dropdown expected");
        };
        assert_eq!(model.get::<Dropdown>().unwrap().selected, Some(1));
        let mut world = World::new();
        world.init_resource::<Theme>();
        let root = bbui_widgets::WidgetTree::new(node)
            .spawn(&mut world, None)
            .unwrap();
        bbui_widgets::WidgetTree::new(relabeled)
            .reconcile(&mut world, root)
            .unwrap();
        assert_eq!(world.get::<Dropdown>(root).unwrap().selected, Some(1));
        assert_eq!(
            world
                .get::<EvaOptionValues>(root)
                .unwrap()
                .value_at(Some(1)),
            Some("falcon-07")
        );
        assert_eq!(
            select_by_value(
                &theme,
                "ASSIGNMENT",
                options.clone(),
                Some("missing"),
                &EvaVisuals::default(),
            )
            .unwrap_err(),
            EvaOptionError::UnknownSelection("missing".into())
        );
        assert_eq!(
            select_by_value(
                &theme,
                "ASSIGNMENT",
                [("same".into(), "ONE".into()), ("same".into(), "TWO".into())],
                None,
                &EvaVisuals::default(),
            )
            .unwrap_err(),
            EvaOptionError::DuplicateValue("same".into())
        );
    }

    #[test]
    fn source_radio_values_map_native_option_events_to_stable_ids() {
        let theme = EvaTheme::default();
        let node = radio_group_by_value(
            &theme,
            "POWER",
            [
                ("internal".into(), "INTERNAL".into(), Some("内部".into())),
                ("external".into(), "EXTERNAL".into(), Some("外部".into())),
            ],
            Some("external"),
            &EvaVisuals::default(),
        )
        .unwrap();
        assert_eq!(
            node.component::<EvaOptionValues>()
                .unwrap()
                .value_at(Some(1)),
            Some("external")
        );
        let WidgetSpec::RadioGroup { group, .. } = &node.spec else {
            panic!("native radio group expected");
        };
        assert_eq!(group.selected, Some(1));
        assert_eq!(group.options[1].trailing_label.as_deref(), Some("外部"));
        let cleared = radio_group_by_value(
            &theme,
            "POWER",
            [("internal".into(), "INTERNAL".into(), None)],
            None,
            &EvaVisuals::default(),
        )
        .unwrap();
        let WidgetSpec::RadioGroup { group, .. } = &cleared.spec else {
            panic!("native radio group expected");
        };
        assert_eq!(group.selected, None);
        assert_eq!(
            radio_group_by_value(
                &theme,
                "POWER",
                [("internal".into(), "INTERNAL".into(), None)],
                Some("external"),
                &EvaVisuals::default(),
            )
            .unwrap_err(),
            EvaOptionError::UnknownSelection("external".into())
        );
    }

    #[test]
    fn all_five_source_button_variants_keep_native_button_semantics() {
        let theme = EvaTheme::default();
        for variant in [
            ButtonVariant::Primary,
            ButtonVariant::Secondary,
            ButtonVariant::Nominal,
            ButtonVariant::Emergency,
            ButtonVariant::Monolith,
        ] {
            let node = button(&theme, "EXECUTE", variant, &EvaVisuals::default());
            assert!(matches!(node.spec, bbui_widgets::WidgetSpec::Button { .. }));
            assert!(node.enabled);
        }
    }

    #[test]
    fn source_fields_keep_labels_above_editable_values() {
        let theme = EvaTheme::default();
        let visuals = EvaVisuals::default();
        let field = input(&theme, "PILOT NAME", "Shinji", &visuals);
        assert_eq!(field.children.len(), 2);
        assert!(matches!(
            &field.children[0].spec,
            bbui_widgets::WidgetSpec::Label { text, .. } if text == "PILOT NAME"
        ));
        assert!(matches!(
            &field.children[1].spec,
            bbui_widgets::WidgetSpec::TextField { label, value, .. }
                if label.is_empty() && value == "Shinji"
        ));
        assert_eq!(
            field.children[1].accessible_name.as_deref(),
            Some("PILOT NAME")
        );
        assert_eq!(field.children[1].text_inset, Some([10.0, 8.0]));

        let area = textarea(&theme, "REPORT", "Ready", &visuals);
        assert!(matches!(
            &area.children[1].spec,
            bbui_widgets::WidgetSpec::TextArea { label, value, .. }
                if label.is_empty() && value == "Ready"
        ));
        assert_eq!(area.children[1].accessible_name.as_deref(), Some("REPORT"));
        assert_eq!(area.children[1].text_inset, Some([10.0, 8.0]));

        let grouped = input_with_clear_labeled(&theme, "DIRECTIVE", "", "Search", &visuals);
        assert!(matches!(
            &grouped.children[1].spec,
            bbui_widgets::WidgetSpec::InputGroup { .. }
        ));
        assert_eq!(
            grouped.children[1].accessible_name.as_deref(),
            Some("DIRECTIVE")
        );
        assert_eq!(grouped.children[1].text_inset, Some([10.0, 8.0]));

        let placeholder_area = textarea_with_placeholder(&theme, "LOG", "", "Enter log", &visuals);
        assert!(matches!(
            &placeholder_area.children[1].spec,
            WidgetSpec::TextArea { placeholder, .. } if placeholder == "Enter log"
        ));
    }

    #[test]
    fn disabled_labeled_fields_disable_the_native_editor() {
        use bbui_core::{UiChildren, is_interactable};
        use bbui_style::Theme;
        use bbui_widgets::WidgetTree;
        use bevy_ecs::world::World;

        let mut world = World::new();
        world.init_resource::<Theme>();
        let theme = EvaTheme::default();
        let visuals = EvaVisuals::default();
        for field in [
            input_with_clear_labeled(&theme, "CODE", "", "Enter code", &visuals),
            textarea_with_placeholder(&theme, "LOG", "", "Enter log", &visuals),
        ] {
            let root = WidgetTree::new(field.with_enabled(false))
                .spawn(&mut world, None)
                .unwrap();
            let editor = world.get::<UiChildren>(root).unwrap().0[1];
            assert!(!is_interactable(&world, editor));
        }
    }

    #[test]
    fn button_presets_use_source_geometry_and_treatments() {
        use bbui_style::ThemeKind;

        let visuals = EvaVisuals::default();
        let original = EvaTheme::new(EvaPreset::Original, ThemeKind::Dark);
        let emergency = button(&original, "STOP", ButtonVariant::Emergency, &visuals);
        assert_eq!(emergency.layout.unwrap().size.height, UiLength::Px(32.0));
        assert_eq!(
            emergency
                .style
                .as_ref()
                .unwrap()
                .0
                .get(&UiStyleProperty::Foreground),
            Some(&UiStyleValue::Color(rgb(0x4a0700)))
        );
        let monolith = button(&original, "MAGI", ButtonVariant::Monolith, &visuals);
        assert_eq!(monolith.font_face, Some(original.typography.serif.clone()));
        assert_eq!(
            monolith
                .style
                .as_ref()
                .unwrap()
                .0
                .get(&UiStyleProperty::Background),
            Some(&UiStyleValue::Color(rgb(0x050505)))
        );

        for preset in [EvaPreset::Modern, EvaPreset::Mono] {
            let theme = EvaTheme::new(preset, ThemeKind::Dark);
            let secondary = button(&theme, "OPEN", ButtonVariant::Secondary, &visuals);
            assert_eq!(secondary.layout.unwrap().size.height, UiLength::Px(40.0));
            assert_eq!(
                secondary
                    .style
                    .as_ref()
                    .unwrap()
                    .0
                    .get(&UiStyleProperty::Background),
                Some(&UiStyleValue::Color(theme.palette.raised))
            );
            let danger = button(&theme, "STOP", ButtonVariant::Emergency, &visuals);
            assert_eq!(
                danger
                    .style
                    .as_ref()
                    .unwrap()
                    .0
                    .get(&UiStyleProperty::Foreground),
                Some(&UiStyleValue::Color(theme.palette.danger))
            );
            let monolith = button(&theme, "MAGI", ButtonVariant::Monolith, &visuals);
            assert_eq!(monolith.font_face, Some(theme.typography.wide.clone()));
        }
    }

    #[test]
    fn checkbox_row_keeps_native_state_and_separate_japanese_label() {
        let theme = EvaTheme::default();
        let node = checkbox_row(&theme, "ENGINE", Some("機関"), true, &EvaVisuals::default());
        let bbui_widgets::WidgetSpec::Registered(model) = &node.spec else {
            panic!("native checkbox expected");
        };
        assert!(
            model
                .get::<Checkbox>()
                .is_some_and(|checkbox| checkbox.is_checked()
                    && checkbox.treatment == CheckboxTreatment::FramedRow)
        );
        assert_eq!(node.role.as_deref(), Some("eva-checkbox-row"));
        assert_eq!(node.accessible_name.as_deref(), Some("ENGINE 機関"));
        assert_eq!(node.children.len(), 1);
        assert_eq!(
            node.children[0].font_face,
            Some(theme.typography.mincho.clone())
        );
        assert_eq!(node.children[0].label_horizontal_scale, Some(0.8));
        let disabled = checkbox_group_with_japanese_enabled(
            &theme,
            [("engine".into(), "ENGINE".into(), Some("機関".into()), true)],
            false,
            &EvaVisuals::default(),
        );
        let bbui_widgets::WidgetSpec::Registered(model) = &disabled.children[0].spec else {
            panic!("native checkbox expected");
        };
        assert!(
            model
                .get::<Checkbox>()
                .is_some_and(|checkbox| !checkbox.enabled)
        );
    }

    #[test]
    fn checkbox_group_maps_native_row_events_to_controlled_value_arrays() {
        let options = || {
            [
                ("lcl".into(), "LCL".into(), Some("注水".into())),
                ("bridge".into(), "BRIDGE".into(), None),
            ]
        };
        let mut model = CheckboxGroupModel::new(options(), ["lcl".into()]).unwrap();
        assert_eq!(
            model.set_checked("bridge", true).unwrap(),
            ["lcl", "bridge"]
        );
        assert_eq!(
            model.set_checked("bridge", true).unwrap(),
            ["lcl", "bridge"]
        );
        let view = model.view(&EvaTheme::default(), &EvaVisuals::default());
        assert_eq!(view.children.len(), 2);
        assert_eq!(view.children[0].key.as_deref(), Some("lcl"));
        assert_eq!(view.children[1].key.as_deref(), Some("bridge"));
        for child in &view.children {
            let WidgetSpec::Registered(widget) = &child.spec else {
                panic!("native checkbox expected");
            };
            assert!(widget.get::<Checkbox>().is_some_and(Checkbox::is_checked));
        }
        assert_eq!(model.set_checked("lcl", false).unwrap(), ["bridge"]);
        assert_eq!(
            model.set_checked("missing", true),
            Err(CheckboxGroupError::UnknownId)
        );
        let mut disabled = model.with_enabled(false);
        assert_eq!(
            disabled.set_checked("bridge", false),
            Err(CheckboxGroupError::Disabled)
        );
        let view = disabled.view(&EvaTheme::default(), &EvaVisuals::default());
        let WidgetSpec::Registered(widget) = &view.children[0].spec else {
            panic!("native checkbox expected");
        };
        assert!(
            widget
                .get::<Checkbox>()
                .is_some_and(|checkbox| !checkbox.enabled)
        );
        assert_eq!(
            CheckboxGroupModel::new(options(), ["lcl".into(), "lcl".into()]),
            Err(CheckboxGroupError::DuplicateCheckedId)
        );
        assert_eq!(
            CheckboxGroupModel::new(options(), ["unknown".into()]),
            Err(CheckboxGroupError::UnknownId)
        );
    }

    #[test]
    fn radio_rows_share_geometry_with_virtual_option_targets() {
        let theme = EvaTheme::default();
        let node = radio_group_with_japanese(
            &theme,
            "POWER",
            [
                ("INTERNAL".into(), Some("内部".into())),
                ("EXTERNAL".into(), Some("外部".into())),
            ],
            Some(0),
            &EvaVisuals::default(),
        );
        assert_eq!(node.role.as_deref(), Some("eva-radio-group"));
        assert_eq!(node.layout.unwrap().size.height, UiLength::Px(110.0));
        assert_eq!(node.children.len(), 2);
        assert!(node.children.iter().all(|child| child.hit_test_exclude));
        let bbui_widgets::WidgetSpec::RadioGroup { group, .. } = node.spec else {
            panic!("native radio group expected");
        };
        assert_eq!(group.options[0].trailing_label.as_deref(), Some("内部"));
        let first = RadioRowMetrics::new(20, 41, 8).rect(
            bbui_layout::Rect::new(0.0, 0.0, 300.0, 110.0),
            0,
            2,
        );
        let second = RadioRowMetrics::new(20, 41, 8).rect(
            bbui_layout::Rect::new(0.0, 0.0, 300.0, 110.0),
            1,
            2,
        );
        assert_eq!(first.y, 20.0);
        assert_eq!(first.height, 41.0);
        assert_eq!(second.y, 69.0);
    }
}
