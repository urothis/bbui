# bbui_lcars

A reusable LCARS theme for BBUI. Add the workspace crate as a path dependency and register `app.add_plugins((BbuiPlugin, LcarsPlugin))` once. The plugin registers the bundled Barlow Condensed Medium face lazily. It leaves the global theme alone.

## Build a panel

```rust
use bbui_lcars::{LcarsGeometry, LcarsTheme, TextRole};
use bbui_widgets::WidgetNode;

fn station_plate() -> WidgetNode {
    let mut theme = LcarsTheme::default();
    theme.geometry = LcarsGeometry::new(66., 63., 9., 3.).unwrap();
    theme.palette.upper = theme.highlight;
    theme.plate(theme.label(TextRole::Plate, "STELLAR CARTOGRAPHY"))
        .with_theme_scope(theme.scope())
}
```

Use the same theme value for the builders and the subtree scope. The scope supplies semantic colors and typed tokens to descendants. The builders resolve paint and layout when creating nodes, so rebuild and reconcile the subtree after changing tokens. `theme.console(header, summary, rail, body)` installs the scope for you.

- `palette` sets the background, upper and lower rails, and accent. Match the background to the panel behind the elbow cutouts.
- `typography` holds the font and role sizes. Use `label` for the role color or `label_in` for a specific ink.
- `LcarsGeometry::new` takes rail width, turn height, rule thickness and gap in pixels. Invalid dimensions return `None`. Reserve at least `minimum_divider_width()` for the assembled divider.
- Combine `elbow`, `endcap`, `tee` and segmented `rail` for custom layouts. The [gallery source](examples/console/geometry.rs) shows all orientations and two token sets.
- Use `rail_key` and `channel_key` with BBUI selection state. The application owns the selected values.

![LCARS geometry gallery](../../docs/lcars/geometry.png)

## Display shared readings

The models are exported from the BBUI prelude. Each builder returns a native widget subtree.

```rust
use bbui::prelude::{DataField, NumericGrid, StatusIndicator};
use bbui_widgets::AlertSeverity;
use bbui_lcars::LcarsTheme;

let theme = LcarsTheme::default();
let range = theme.data_field(DataField {
    label: "RANGE", value: "16.2", unit: Some("AU"),
});
let samples = theme.numeric_grid(&NumericGrid {
    banks: &[[[83, 91], [38, 83]], [[8, 63], [3, 83]]],
    widths: [5, 4],
});
let signal = theme.status_indicator(StatusIndicator {
    label: "UPLINK STABLE", severity: AlertSeverity::Success, live: true,
});
```

Each bank is a column of unsigned integer samples. Widths set minimum digit counts. Values wider than their field remain intact, so allow space for the largest expected reading. Live warnings and errors use assertive announcements. Set `live` to false for static indicators.

## Telemetry

![Telemetry gallery](../../docs/lcars/telemetry.png)

Use the BBUI prelude types with either theme. The [gallery](examples/console/telemetry.rs) builds the full view from sample readings.

- `theme.meter(label, reading, unit)` shows a 16-segment track. A `MeterReading` carries the range, low and high limits, and optimum interval. A nonfinite value displays INVALID.
- `theme.level_bars(&channels, minimum)` renders 12 segments per `LevelChannel`. Both level and minimum are fractions from zero to one. A channel below the minimum gets the error color and an accessible warning.
- `theme.telemetry_chart(&labels, &series, points)` returns a stacked column chart or a `bbui_widgets::telemetry::SampleError`. Supply 2–256 labels and 1–4 series of matching length with finite nonnegative samples. The chart fills the available height. Use `None` for full history or `Some(n)` for the latest n samples, bounded to the available history with a two-sample minimum. The legend shows the latest values.

Use `ChartSeries::new(label, values, ())` for LCARS alone. The chart also accepts EVA series directly. LCARS uses palette order and honors solid color overrides. EVA controls its own gradients, alarm effects and axis headroom. Rebuild and reconcile the LCARS subtree when readings change.

## Run from the workspace root

```sh
cargo run -p bbui_lcars --example console
cargo run -p bbui_lcars --example console -- --geometry
cargo run -p bbui_lcars --example console -- --telemetry
cargo run -p bbui --example shared_selection
```

The crate embeds a font from the workspace assets directory. Keep that directory available when building from source. EVA and LCARS can be used independently or together. See the [sharing notes](../../docs/lcars/sharing.md).
