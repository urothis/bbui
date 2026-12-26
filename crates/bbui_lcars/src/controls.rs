//! LCARS controls use BBUI's native event, focus and accessibility models.
use crate::LcarsTheme;
use bbui_layout::UiLength::{Fill, Px};
use bbui_style::{Rgba, UiInlineStyle, UiStyleProperty as Prop, UiStyleValue as Value};
use bbui_widgets::{
    ChoiceTabSemantics, ChoiceTabs, ChoiceTabsCorners, ChoiceTabsVariant, ControlFrameTreatment,
    OptionError, OptionValues, RadioGroup, RadioRowMetrics, RangeSlider, Slider, WidgetNode,
};

impl LcarsTheme {
    pub(crate) fn control(
        &self,
        node: WidgetNode,
        fill: Rgba,
        ink: Rgba,
        radius: f32,
    ) -> WidgetNode {
        let mut style = UiInlineStyle::default();
        style.set(Prop::Background, Value::Color(fill));
        style.set(Prop::Foreground, Value::Color(ink));
        style.set(Prop::AccentColor, Value::Color(self.selected));
        style.set(Prop::BorderColor, Value::Color(self.palette.upper));
        style.set(Prop::BorderWidth, Value::Scalar(0.));
        style.set(Prop::CornerRadius, Value::Scalar(radius));
        let size = if node
            .component::<bbui_widgets::TrailingButtonCaption>()
            .is_some()
        {
            self.typography.key * 0.83
        } else {
            self.typography.key
        };
        style.set(Prop::FontSize, Value::Scalar(size));
        node.with_style(style)
            .with_font_face(self.typography.face.clone())
            .with_height(Px(self.geometry.key_height()))
            .with_width(Fill(1.))
    }

    /// Straight edges for a stacked station rail, rounded ends for a top strip.
    pub fn station_button(&self, label: &str, selected: bool, stacked: bool) -> WidgetNode {
        let color = if selected {
            self.selected
        } else {
            self.palette.lower
        };
        let button = WidgetNode::button(label).with_component(bbui_widgets::TrailingButtonCaption);
        self.control(
            button,
            color,
            self.palette.background,
            if stacked {
                0.
            } else {
                self.geometry.key_height() / 2.
            },
        )
        .with_toggle_pressed(selected)
    }

    /// A momentary command. Attach keys and host components to the returned button.
    pub fn pill_button(&self, label: impl Into<String>, fill: Rgba) -> WidgetNode {
        self.control(
            WidgetNode::button(label).with_component(bbui_widgets::TrailingButtonCaption),
            fill,
            self.palette.background,
            self.geometry.key_height() / 2.,
        )
    }

    /// Preserve each button's key, enabled state and action target.
    pub fn button_bank(&self, buttons: impl IntoIterator<Item = WidgetNode>) -> WidgetNode {
        WidgetNode::row(buttons)
            .with_gap(self.geometry.gap())
            .with_height(Px(self.geometry.key_height()))
    }

    fn choices(
        &self,
        label: &str,
        options: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
        selected: &str,
        semantics: ChoiceTabSemantics,
    ) -> Result<WidgetNode, OptionError> {
        let (ids, labels) = OptionValues::from_pairs(options)?;
        let tabs = semantics == ChoiceTabSemantics::Tabs;
        let model = ChoiceTabs::new(labels, ids.index_of(selected)?)
            .with_semantics(semantics)
            .with_variant(if tabs {
                ChoiceTabsVariant::Underline
            } else {
                ChoiceTabsVariant::Pill
            })
            .with_corners(if tabs {
                ChoiceTabsCorners::Square
            } else {
                ChoiceTabsCorners::Rounded
            })
            .with_selected_foregrounds(vec![
                Some(if tabs {
                    self.selected
                } else {
                    self.palette.background
                });
                ids.values().len()
            ]);
        let node = WidgetNode::choice_tabs(model)
            .with_component(ids)
            .with_accessible_name(label);
        Ok(self.control(
            node,
            self.surface,
            self.highlight,
            if tabs {
                0.
            } else {
                self.geometry.key_height() / 2.
            },
        ))
    }

    /// Page navigation, with native tab list and tab semantics.
    pub fn tabs(
        &self,
        label: &str,
        options: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
        selected: &str,
    ) -> Result<WidgetNode, OptionError> {
        self.choices(label, options, selected, ChoiceTabSemantics::Tabs)
    }

    /// A single mode choice. Resolve emitted indices through OptionValues.
    pub fn segmented_control(
        &self,
        label: &str,
        options: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
        selected: &str,
    ) -> Result<WidgetNode, OptionError> {
        self.choices(label, options, selected, ChoiceTabSemantics::Selection)
    }

    pub fn radio_group(
        &self,
        label: &str,
        options: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
        selected: Option<&str>,
    ) -> Result<WidgetNode, OptionError> {
        OptionValues::bind_optional(options, selected, |labels, selected| {
            let row = self.geometry.key_height().round() as u16;
            let gap = self.geometry.gap().round() as u16;
            let header = (self.typography.key.ceil() + 4.) as u16;
            let metrics = RadioRowMetrics::new(header, row, gap);
            let height = metrics.height(labels.len());
            let group = RadioGroup::new(labels, selected).with_row_metrics(metrics);
            self.control(
                WidgetNode::radio_group(label, group),
                self.surface,
                self.highlight,
                0.,
            )
            .with_height(Px(height))
        })
    }

    /// Use the native model to preserve units, precision, stepping and defaults.
    pub fn slider(&self, label: impl Into<String>, model: Slider) -> WidgetNode {
        self.control(
            WidgetNode::slider(label, model).with_component(ControlFrameTreatment::Framed),
            self.surface,
            self.highlight,
            0.,
        )
        .with_slider_value_face(self.typography.face.clone())
    }

    pub fn range_slider(&self, label: impl Into<String>, mut model: RangeSlider) -> WidgetNode {
        model.value_face = Some(self.typography.face.clone());
        self.control(
            WidgetNode::widget(model.with_label(label))
                .with_component(ControlFrameTreatment::Framed),
            self.surface,
            self.highlight,
            0.,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn options_reject_stale_ids_and_preserve_no_selection() -> Result<(), OptionError> {
        let theme = LcarsTheme::default();
        let options = [("x", "ONE"), ("y", "TWO")];
        assert!(matches!(
            theme.tabs("Page", options, "z"),
            Err(OptionError::UnknownSelection(_))
        ));
        assert!(matches!(
            theme.segmented_control("Mode", [options[0]; 2], "x"),
            Err(OptionError::DuplicateValue(_))
        ));
        let radio = theme.radio_group("Channel", options, None)?;
        assert!(matches!(
            radio.spec,
            bbui_widgets::WidgetSpec::RadioGroup {
                group: RadioGroup { selected: None, .. },
                ..
            }
        ));
        Ok(())
    }
}
