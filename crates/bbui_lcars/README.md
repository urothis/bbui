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

## Controls

Run `cargo run -p bbui_lcars --example console -- --controls` to try the [engineering panel](examples/console/controls.rs). The footer reports the latest command or selection. The buttons illustrate event routing with sample data.

[![LCARS controls](../../docs/lcars/controls.png)](../../docs/lcars/sharing.md#command-panel-comparison)

| LcarsTheme builder | Native behavior |
| --- | --- |
| `pill_button(label, fill)` | Momentary button with a lower-right caption and an activation event. Use a light fill for contrast with the background ink. |
| `button_bank(buttons)` | A row of independently focusable buttons. Add stable keys to the buttons before composing a bank. |
| `tabs(label, options, selected)` | Tab list with keyboard navigation. The host supplies the selected page's content. |
| `segmented_control(label, options, selected)` | Single mode selection with a filled segment. |
| `radio_group(label, options, selected)` | Stacked radio rows. Pass `None` for no initial selection. |
| `slider(label, model)` | A native `Slider` with shared numeric editing and stepping. |
| `range_slider(label, model)` | A native `RangeSlider` with ordered lower and upper handles. |

Choices take pairs of stable IDs and display labels. For example, `theme.tabs("Page", [("log", "LOG"), ("map", "NAVIGATION")], "log")` starts on LOG. The selected ID must exist and IDs must be unique. Labels may repeat. Resolve a `WidgetValue::Option` through the emitting entity's `OptionValues` before reordering the options. The [mixed-theme example](../bbui/examples/shared_selection.rs) shows how to keep two differently ordered controls synchronized.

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

## Sensor archive

![Sensor archive with filters, records, numeric keypad and event log](../../docs/lcars/archive.png)

The [interactive archive](examples/console/archive.rs) includes 48 sample records and a separate scrolling event log. Try filtering by `VEGA`, choosing `PROBE`, then entering `14` on the keypad. Enter selects record 0014 in the current sort order. Clearing or changing a filter clears the selection.

- `text_input(label, value)` uses the label as both the placeholder and accessible name. `dropdown(label, options, selected)` takes stable ID and caption pairs.
- `numeric_input(label, field)` accepts a configured `NumericField`. Each button in `keypad()` carries a `KeypadKey`. On activation, call `key.apply(world, field_entity)` with the intended numeric editor. DEL removes a digit and ENTER commits through the editor.
- `table(label, data)` and `scrolling_list(label, items)` take a `DataTable` and a `ListModel<String>` respectively. Override their height to fit the available viewport.

## Operations

![Operations with a system tree and diagnostic log](../../docs/lcars/operations.png)

In the [operations example](examples/console/operations.rs), expand a subsystem, collapse REPLICATION or drag the log scrollbar. Right-click LOG for the first and last pages. Hover over RESET VIEW to see its tooltip, then activate it to open the [confirmation prompt](../../docs/lcars/confirmation.png).

- `alert_banner(&alert)` retains BBUI severity announcements and optional actions. `progress(label, fraction)` accepts a normalized fraction. `loading(label)` uses BBUI's indeterminate animation.
- `dialog(title, message, actions)` and `confirmation(title, message, confirm_caption)` return a BBUI modal. Call `.show(world, window)` and handle `ModalEvent`. Confirmation starts on Cancel and uses the IDs `cancel` and `confirm`. Escape dismisses it.
- `tooltip(text, child)`, `context_menu(label, entries)`, `disclosure(title, expanded, children)` and `tree(label, model)` use native BBUI controls. Give each disclosure a stable key.
- `scrollbar(label, total, visible, offset)` is a horizontal slider with a proportional thumb. Offsets are zero-based and the viewport must contain at least one item. Apply live, committed and cancelled numeric events to the same window of data. The example uses whole pages as units.
- `pagination(pages)` attaches a `PageStep` to each button. Apply `pages.moved(step)` on activation and render the slice given by `pages.range()`. The first and last actions disable at the respective boundaries.

## Diagnostics

![Scanner, system bus, waveform, spectrum and animated diagnostic matrix](../../docs/lcars/diagnostics.png)

The [diagnostics example](examples/console/diagnostics.rs) uses simulated data. Choose a palette, switch to [red alert](../../docs/lcars/red-alert.png), select a branch of the sensor array or pause the display. The three palettes interpret the [reference frames](../../docs/lcars/across-series.md). Lighting and exposure vary across shots.

```rust
use bbui_lcars::{AlertMode, LcarsPreset, LcarsTheme};

let station = LcarsTheme::preset(LcarsPreset::Voyager);
let active = station.with_alert(AlertMode::Yellow);
```

Keep the station theme and derive each condition from it. Apply the resulting scope when reconciling. The other presets are `Ds9Federation` and `TngFilms`.

- `waveform(name, samples)` accepts signed amplitudes. `spectrum(name, bins)` expects precomputed nonnegative magnitudes ordered by frequency. Both accept 2–256 finite values and scale to the peak.
- `scanner(name, contacts, clock, diameter)` plots bearings clockwise from north, with range from zero to one. Set `selected` to bracket a target. Use `schematic(source, branches)` with keyed controls for the interactive regions. The bus and sweep are passive.
- Advance a `DiagnosticClock` with elapsed seconds and the reduced-motion flag. A full cycle lasts four seconds. `diagnostic_matrix(clock, frames)` steps through numeric grid snapshots. Use `clock.frame(count)` to synchronize diagnostic labels. Skip advancement while paused.

### Navigate the console

Run `cargo run -p bbui_lcars --example console` to start on Science. Each flag below opens a station in the same console. Use Tab or Shift+Tab to focus a station and Enter to switch. Choose a palette and alert level under SCAN. Both apply across stations, and returning to a station preserves its edits, selection and scroll position.

The rail moves above the content below 960 pixels. Narrow layouts stack columns and allow horizontal scrolling when the panel reaches its minimum width. See the [coverage and side-by-side review](../../docs/lcars/coverage.md).

![Science station](../../docs/lcars/deck-wide-science.png)

### Run in release mode

Use `cargo run --release --locked -p bbui_lcars --example console -- --diagnostics` for the animated console. For a 120 Hz display the frame budget is 8.33 ms. The [release benchmark](../../docs/lcars/sharing.md#release-benchmark) tests rendering, navigation and palette changes offscreen. The [live window benchmark](../../docs/lcars/sharing.md#live-window-resizing) covers continuous resizing and presentation requests. The Linux X11 galleries default to [pixel-level resizing](../../docs/lcars/sharing.md#free-resizing-on-x11) with a reusable presentation surface. Set `BBUI_RESIZE_MODE=direct` to compare direct rendering. Physical presentation also depends on display refresh and compositor settings.

### Capture at 60 fps

Run `python3 -B scripts/capture_lcars.py` from the workspace root with Pillow and a working GPU. Reserve about 2.4 GB of temporary space for raw frames. At 1120 × 720 the script renders the [four-second sweep](../../docs/lcars/diagnostics.webp) and [eight-second station sequence](../../docs/lcars/stations.webp) in steps of 1/60 second. It checks frame timing, rejects adjacent duplicates and verifies lossless decoding before replacing each WebP.

## Run from the workspace root

```sh
cargo run -p bbui_lcars --example console
cargo run -p bbui_lcars --example console -- --controls
cargo run -p bbui_lcars --example console -- --archive
cargo run -p bbui_lcars --example console -- --operations
cargo run -p bbui_lcars --example console -- --diagnostics
cargo run -p bbui_lcars --example console -- --geometry
cargo run -p bbui_lcars --example console -- --telemetry
cargo run -p bbui --example shared_selection
```

The crate embeds a font from the workspace assets directory. Keep that directory available when building from source. EVA and LCARS can be used independently or together. See the [sharing notes](../../docs/lcars/sharing.md).
