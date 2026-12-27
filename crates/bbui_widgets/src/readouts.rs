//! Passive telemetry shared by themed views. Applications own the samples.
use crate::{AlertSeverity, WidgetNode};
use bbui_layout::UiLength;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataField<'a> {
    pub label: &'a str,
    pub value: &'a str,
    pub unit: Option<&'a str>,
}

impl DataField<'_> {
    pub fn readout(self) -> String {
        match self.unit {
            Some(unit) => format!("{} {unit}", self.value),
            None => self.value.to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusIndicator<'a> {
    pub label: &'a str,
    pub severity: AlertSeverity,
    pub live: bool,
}

impl StatusIndicator<'_> {
    pub fn apply(self, node: WidgetNode) -> WidgetNode {
        let node = node.with_accessible_name(self.label);
        if self.live {
            node.with_role("status")
                .with_live_region(self.severity.live_region())
        } else {
            node
        }
    }
}

/// Banks run left to right, samples top to bottom. Widths are minimum
/// decimal digit counts. Larger readings are never truncated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumericGrid<'a, const ROWS: usize, const FIELDS: usize> {
    pub banks: &'a [[[u32; FIELDS]; ROWS]],
    pub widths: [u8; FIELDS],
}

impl<const R: usize, const F: usize> NumericGrid<'_, R, F> {
    pub fn format_row(&self, values: &[u32; F], separator: &str) -> String {
        let mut line = String::new();
        for (i, (value, digits)) in values.iter().zip(self.widths).enumerate() {
            if i != 0 {
                line.push_str(separator);
            }
            let width = usize::from(digits);
            let _ = write!(line, "{value:0width$}");
        }
        line
    }

    /// One native label per sample keeps the row readable as a unit.
    pub fn view(
        &self,
        gap: f32,
        separator: &str,
        label: impl Fn(String) -> WidgetNode,
    ) -> WidgetNode {
        WidgetNode::row(self.banks.iter().map(|bank| {
            WidgetNode::column(
                bank.iter()
                    .map(|row| label(self.format_row(row, separator))),
            )
            .with_gap(0.)
            .with_width(UiLength::Fill(1.))
        }))
        .with_gap(gap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rows_preserve_zeroes_and_large_values() {
        let grid = NumericGrid {
            banks: &[[[0, 12345]], [[1, 2]]],
            widths: [3, 2],
        };
        assert_eq!(grid.format_row(&grid.banks[0][0], " / "), "000 / 12345");
        let node = grid.view(8., " ", WidgetNode::label);
        assert_eq!(node.children.len(), 2);
        assert_eq!(node.children[1].children.len(), 1);
        let empty = NumericGrid::<1, 2> {
            banks: &[],
            widths: [2, 2],
        };
        assert!(empty.view(0., "", WidgetNode::label).children.is_empty());
    }
}
