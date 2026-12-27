//! Information entry and virtualized data views, composed from BBUI controls.
use crate::LcarsTheme;
use bbui_layout::UiLength::Px;
use bbui_widgets::{
    ControlFrameTreatment, DataTable, DataTableTreatment, DropdownPopupMetrics, KeypadKey,
    ListModel, NumericField, OptionError, OptionValues, WidgetNode,
};

impl LcarsTheme {
    fn field(&self, node: WidgetNode) -> WidgetNode {
        self.control(node, self.surface, self.highlight, 0.)
    }

    pub fn text_input(&self, label: &str, value: impl Into<String>) -> WidgetNode {
        self.field(
            WidgetNode::text_field_with_placeholder(label, value)
                .with_accessible_name(label)
                .with_component(ControlFrameTreatment::Framed)
                .with_text_inset(10., 6.),
        )
    }

    pub fn numeric_input(&self, label: &str, field: NumericField) -> WidgetNode {
        self.field(WidgetNode::numeric_field(label, field).with_accessible_name(label))
    }

    pub fn dropdown(
        &self,
        label: &str,
        options: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
        selected: Option<&str>,
    ) -> Result<WidgetNode, OptionError> {
        OptionValues::bind_optional(options, selected, |labels, index| {
            self.field(
                WidgetNode::framed_dropdown(label, labels, index, false)
                    .with_accessible_name(label)
                    .with_component(DropdownPopupMetrics::new(
                        self.geometry.key_height(),
                        2.,
                        4.,
                        230.,
                    )),
            )
        })
    }

    /// The viewport height is independent of the number of records.
    pub fn table(&self, label: &str, mut data: DataTable) -> WidgetNode {
        data.treatment = DataTableTreatment::Underlined;
        data.row_height = self.geometry.key_height().round() as u32;
        self.field(WidgetNode::data_table(label, data).with_accessible_name(label))
            .with_table_header_face(self.typography.face.clone())
            .with_height(Px(self.geometry.key_height() * 6.))
    }

    pub fn scrolling_list(&self, label: &str, mut data: ListModel<String>) -> WidgetNode {
        data.row_height = self.geometry.key_height() - self.geometry.gap();
        self.field(WidgetNode::list(label, data).with_accessible_name(label))
            .with_height(Px(self.geometry.key_height() * 5.))
    }

    /// Route each activated button's KeypadKey to the chosen numeric input.
    pub fn keypad(&self) -> WidgetNode {
        let rows = KeypadKey::ROWS.map(|row| {
            self.button_bank(row.map(|key| {
                let (caption, ink) = match key {
                    KeypadKey::Digit(d) => (d.to_string(), self.palette.lower),
                    KeypadKey::Backspace => ("DEL".into(), self.palette.accent),
                    KeypadKey::Enter => ("ENTER".into(), self.selected),
                };
                let button = self
                    .pill_button(&caption, ink)
                    .with_key(&caption)
                    .with_component(key);
                if key == KeypadKey::Backspace {
                    button.with_accessible_name("Backspace")
                } else {
                    button
                }
            }))
        });
        WidgetNode::column(rows)
            .with_gap(self.geometry.gap())
            .with_height(Px(
                self.geometry.key_height() * 4. + self.geometry.gap() * 3.
            ))
    }
}
