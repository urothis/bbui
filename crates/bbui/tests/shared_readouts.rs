use bbui::prelude::{DataField, NumericGrid, StatusIndicator};
use bbui_eva::{EvaTheme, EvaTone, EvaVisuals, display};
use bbui_lcars::LcarsTheme;
use bbui_widgets::{AlertSeverity, WidgetSpec};

#[test]
fn both_themes_preserve_field_values_and_sample_order() {
    let eva = EvaTheme::default();
    let lcars = LcarsTheme::default();
    let field = DataField {
        label: "RANGE",
        value: "16.2",
        unit: Some("AU"),
    };
    for node in [
        lcars.data_field(field),
        display::data_field(&eva, field, None, EvaTone::Live, &EvaVisuals::default()),
    ] {
        assert_eq!(node.accessible_name.as_deref(), Some("RANGE: 16.2 AU"));
    }
    let grid = NumericGrid {
        banks: &[[[1, 20], [2, 30]], [[9, 0], [8, 1]]],
        widths: [3, 2],
    };
    for node in [
        lcars.numeric_grid(&grid),
        display::numeric_grid(&eva, &grid),
    ] {
        let rows: Vec<_> = node
            .children
            .iter()
            .flat_map(|bank| &bank.children)
            .map(|row| {
                let WidgetSpec::Label { text, .. } = &row.spec else {
                    panic!("expected a sample label")
                };
                text.split_whitespace().collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(
            rows,
            [["001", "20"], ["002", "30"], ["009", "00"], ["008", "01"]]
        );
    }
}

#[test]
fn both_themes_announce_live_status_by_severity() {
    for severity in [
        AlertSeverity::Info,
        AlertSeverity::Success,
        AlertSeverity::Warning,
        AlertSeverity::Error,
    ] {
        for live in [false, true] {
            let status = StatusIndicator {
                label: "BUS 07",
                severity,
                live,
            };
            for node in [
                LcarsTheme::default().status_indicator(status),
                display::status_indicator(&EvaTheme::default(), status, &EvaVisuals::default()),
            ] {
                assert_eq!(node.accessible_name.as_deref(), Some("BUS 07"));
                assert_eq!(node.live_region, live.then(|| severity.live_region()));
                assert_eq!(node.role.as_deref() == Some("status"), live);
            }
        }
    }
}
