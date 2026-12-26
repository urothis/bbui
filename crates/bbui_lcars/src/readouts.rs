use crate::{LcarsTheme, TextRole};
use bbui_layout::UiLength::{Fill, Px};
use bbui_style::Rgba;
use bbui_widgets::{AlertSeverity, DataField, NumericGrid, StatusIndicator, WidgetNode};

impl LcarsTheme {
    pub fn data_field(&self, field: DataField<'_>) -> WidgetNode {
        let value = field.readout();
        self.label(TextRole::Report, format!("{}   -   {value}", field.label))
            .with_accessible_name(format!("{}: {value}", field.label))
    }

    pub fn numeric_grid<const R: usize, const F: usize>(
        &self,
        grid: &NumericGrid<'_, R, F>,
    ) -> WidgetNode {
        grid.view(8., "   ", |text| self.label(TextRole::Numeric, text))
    }

    pub(crate) fn severity_color(&self, severity: AlertSeverity) -> Rgba {
        match severity {
            AlertSeverity::Info => self.readout,
            AlertSeverity::Success => self.highlight,
            AlertSeverity::Warning => self.selected,
            AlertSeverity::Error => self.error,
        }
    }

    pub fn status_indicator(&self, status: StatusIndicator<'_>) -> WidgetNode {
        let color = self.severity_color(status.severity);
        status.apply(self.label_in(TextRole::Status, status.label, color))
    }

    /// Reserve a fixed width for a readout at the trailing edge of a row.
    pub fn trailing_readout(&self, text: &str, ink: Rgba, width: f32) -> WidgetNode {
        WidgetNode::row([
            WidgetNode::column([]).with_width(Fill(1.)),
            self.label_in(TextRole::Readout, text, ink)
                .with_width(Px(width)),
        ])
        .with_gap(0.)
        .with_height(Px(self.typography.readout * 1.2))
    }
}
