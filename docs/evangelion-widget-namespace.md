# Evangelion widget namespace: source inventory and scope

This is the scope draft for a public `bbui::evangelion` widget namespace, based on the [Evangelion UI overview](https://www.ff.bio/ui/evangelion), its [component index](https://www.ff.bio/ui/evangelion/components), [block index](https://www.ff.bio/ui/evangelion/blocks), and [published registry](https://www.ff.bio/r/eva-all.json), inspected on 11 December 2026. The site lists **41 components in five categories and one composed block**. Its aggregate registry lists specialized packages; the component index is the complete source for the conventional controls too. Of the 42 individual registry entries, 21 include source files and 21 point to base styling and documentation markup. The source states an [MIT license](https://www.ff.bio/ui/evangelion/docs/installation).

The inventory is a delivery checklist, not a claim that source parity is complete. “Restyle” means use an existing BBUI behavior model with a scoped Evangelion appearance. “Compose” means build a new public widget from existing BBUI parts. “Build” means add a new behavior, data model, or drawing path.

## Implementation status

`bbui::evangelion` and `bbui_widgets::evangelion` now expose native adapters for the 41 published components and the Sync Block, with scoped Original, Modern, and Mono palettes in dark and light contexts. The adapters use host-owned state and existing BBUI input, focus, accessibility, and retained drawing paths. The [component visual coverage](evangelion-visual-coverage.md) maps all 42 entries to native 60 Hz gallery captures. Coverage does not establish exact source parity; the [source audit](evangelion-source-audit.md) records the remaining behavior, typography, visual effect, and performance gaps.

The dark preset tokens and square Modern corners now follow the published [Evangelion base registry](https://www.ff.bio/r/eva-ui.json), including Original amber/mint/red and Modern amber/vermilion/blue. The source has no light presets; BBUI's light palettes remain explicit adaptations. BBUI embeds licensed source font subsets of Barlow Condensed, Shippori Mincho, League Gothic, Newsreader, Share Tech Mono, Archivo, Courier Prime, Geist, and Geist Mono. The Mincho subset includes Japanese glyphs used by BBUI source examples in all three presets. Their registration happens when a widget first mounts a source face, with no idle-frame font scan or asset-root requirement. Button, Badge, shared controls, Stat Tile, and Status Plate select source font roles. `EvangelionTheme::with_typography` accepts a per-role `UiFontFace` family and weight override. [Font provenance and regeneration](../assets/fonts/evangelion/README.md) are documented separately. Other components still need their role-specific typography audit; hosts displaying arbitrary Japanese text can override the Mincho role with a full font.

The [42-entry source audit](evangelion-source-audit.md) records which implementations have actually been compared with the published registry. The remaining source reviews are completion work even where a native adapter already exists.

The core controls parity slice adds the source's Primary, Secondary, Nominal, Emergency, and Monolith button variants, plus explicit disabled behavior through native BBUI button state. A validated, host-owned `ToggleGroupModel` supports single or multiple pressed IDs, and keyed toggle buttons expose pressed state to AccessKit. Selected segmented items may use per-option semantic colors without losing BBUI's native keyboard and transition behavior. Clearable input and keyed checkbox-group composition reuse existing BBUI controls. The [core controls gallery](../crates/bbui/examples/evangelion_core_controls_gallery.rs) shows all three presets in dark and light contexts with a 120-frame controlled-circuit and gradient cycle.

The overlay widgets add native modal and toast appearance adapters, a host-controlled content Popover, tooltip views, and host-controlled Alert Flash, Emergency Hex, and Emergency compositions. They preserve modal focus/action routing and toast queue behavior. `overlays::popover_panel` accepts arbitrary BBUI child widgets, a title, optional Japanese mark, and `PopoverPanelOptions { open, trigger_size, content_size, side_offset }`. The host publishes `open` snapshots and handles `WidgetEvent::PopoverOpenRequested` from trigger activation, outside press, and Escape. The [overlay gallery](../crates/bbui/examples/evangelion_overlay_gallery.rs) shows the appearances. Emergency Hex has the source's flat-top GPU geometry and tone/mode choices; `EvangelionVisuals.gradient` adds a GPU-masked static plate gradient and `EmergencyHexOptions.gradient_phase` opts into a host-driven cycle. [Alert Flash](evangelion-alert-flash.md) has three source compositions, a native full-window modal lifecycle, a retained host-clock update API, and optional GPU glyph gradients. The [Emergency takeover](evangelion-emergency.md) adds the source's seeded ignition and pulse behavior, native full-window modal, retained host-clock updates, and opt-in GPU CRT and tile-grain layers plus radial haze. Bloom, exact noise, and final interaction review remain completion work. The 60 Hz gallery captures are indexed in [visual coverage](evangelion-visual-coverage.md).

The telemetry readouts slice adds a host-fed seven-segment Countdown with centiseconds, internal/external/off power states, a final-seconds label, and a pure tempo helper; threshold-aware Meter; and Level Bars in all three presets and light/dark contexts. Their values only change when the host supplies a snapshot; they have no internal timer or every-frame work. The [telemetry gallery](../crates/bbui/examples/evangelion_telemetry_gallery.rs) includes a deterministic 120-sample animation with a paused power-off interval. The [full countdown console](../crates/bbui/examples/evangelion_countdown_console_gallery.rs) composes the source bilingual chassis, five native radio tempo options, and two keyed power controls around the same retained digits. The host chooses `CountdownConsoleLayout::for_width(available_width)` when its container resizes; narrow layouts stack the panels without idle breakpoint work. Its example host owns the clock, selection, and fractional centiseconds; normal clock ticks change only the digit component and accessible value. Countdown draws its five digits and separators in one retained fragment, with opt-in GPU glow that follows lit segment shapes through the shared theme or per-widget effect strength. Level Bars draws up to 16 columns and 24 segments in one retained fragment, with source-style low-threshold danger, optional threshold line and labels, per-column max/tone/color, and a reusable AccessKit meter value for each column.

The Progress and Meter parity slice uses the published [Progress implementation](https://www.ff.bio/r/eva-progress.json), [Meter implementation](https://www.ff.bio/r/eva-meter.json), and shared stylesheet as its behavior and geometry reference. It adds validated options for bare/framed layouts, custom readouts, three source sizes, indeterminate sweep with the existing BBUI cubic Bezier curve, segmented bars with rounded whole-cell fill counts, ticks, threshold marks, and the source's exact low/high/optimum region algorithm. The generic BBUI Progress painter draws track patterns, borders, inactive segment cells, ticks, and marks in its retained fragment. A host can provide gradient palette and indeterminate sweep phases for deterministic captures; the gallery documents a full two-second, 120-frame cycle with a change at every frame. Normal determinate gauges have no clock. Existing BBUI indeterminate progress motion remains available for live views and skips caller-owned phases and directly hidden bars.

The Stat Tile and Status Plate source pass uses the published [Stat Tile](https://www.ff.bio/r/eva-stat-tile.json), [Status Plate](https://www.ff.bio/r/eva-status-plate.json), and shared Sync stylesheet. Stat Tile accepts independent optional label, Japanese label, formatted value, unit, caption, and semantic value tone. The unit has its own type treatment, and no unsolicited live announcement is attached to frequently changing readings. Status Plate renders a single line with source default words for each tone, optional Japanese text, alert fill, and a polite live status that callers can disable. BBUI's existing GPU glyph gradient is an opt-in extension for the value; its animation is opt-in. The [readout gallery](../crates/bbui/examples/evangelion_readouts_gallery.rs) includes dark and light screenshots of all three presets and a 120-frame host-owned value and gradient cycle. This pass also fixes plain labels being duplicated as text-editor prefixes during intrinsic measurement; editor prefixes remain intact. Source font families are still open across the namespace.

```rust
use bbui::evangelion::{EvangelionPreset, EvangelionTheme, EvangelionVisuals, telemetry};
use bbui_style::ThemeKind;

let theme = EvangelionTheme::new(EvangelionPreset::Modern, ThemeKind::Dark);
let visuals = EvangelionVisuals::default();
let progress = telemetry::progress_with(&theme, &telemetry::ProgressGaugeOptions {
    value: None,
    label: Some("SYNCING".into()),
    size: telemetry::GaugeSize::Small,
    ..Default::default()
}, &visuals)?;
let meter = telemetry::meter_with(&theme, &telemetry::MeterGaugeOptions {
    value: 28.0,
    low: Some(20.0),
    high: Some(80.0),
    optimum: Some(90.0),
    segments: Some(16),
    label: Some("BATTERY".into()),
    show_value: true,
    ..Default::default()
}, &visuals)?;
```

Set `indeterminate_phase: Some(frame as f32 / 120.0)` when the host owns the sweep; omit it to use BBUI's existing motion. Set `palette_phase` alongside `visuals.gradient` to rotate a gauge gradient. Meter options default to marks when `low` or `high` is supplied; `tone` overrides the display color while `meter_level` still reports the semantic region.

The charts slice adds a retained, host-fed chart model and native GPU line, bar, and filled area paths. It supports up to four series and 256 samples, linear/step/monotone curves, stacked and 100% expanded areas, limits, warn/alert thresholds, highlighted bars, range slicing, axes, legends, and per-series colors or gradients. Pointer hover selects a sample only when its index changes, then paints a ruler and per-series tooltip. Axis and hover values use the published compact-number defaults or an optional shared `ChartValueFormatter`; expanded Area uses percentages. The formatter runs only when the retained chart fragment changes, and hosts should reuse the same formatter instance across unchanged snapshots. Bounded range buttons accept clicks and arrow, Home, or End keys and emit `ChartRangeChanged`; the chart is focusable when those controls are present. Line charts also support retained point markers, status header lines, and configurable limit-triggered alarm boxes. Source-shaped chart annotations provide title, Japanese subtitle, description, footer and note; Bar adds status, tags, and an optional host-sampled spike state. The [chart gallery](../crates/bbui/examples/evangelion_chart_gallery.rs) exercises Original, Modern, and Mono in dark and light contexts. For Bar spike motion, the host calls `BarSpikePhase::sample_source(elapsed_ms, column_count, reduced_motion)` and publishes the returned phase; it starts with a linear cascade, holds a 40 ms strike per column, then advances live jitter every 83 ms. Settled charts still schedule no clock. Original alarm blink motion and exact source typography remain completion work.

The signals slice adds a bounded host-owned `SyncModel` shared by Phase Plot and Offset Strips. It accepts up to six uniquely identified channels with 240 history samples each, signed offsets, threshold/range limits, optional per-channel color or gradient, and a pure status classifier with hysteresis. A snapshot change repaints only the affected retained view; idle data does not drive a frame loop. The [signal gallery](../crates/bbui/examples/evangelion_signal_gallery.rs) shows both views in Original, Modern, and Mono, with dark/light screenshots and a 120-frame data cycle.

The Sync Block slice adds Reference Scope to the shared model, with optional reference trace, 8×4 grid, phase scale, bilingual caption/alarm defaults, per-channel amplitude and frequency, and a threshold alarm plate. Hosts can supply stepped per-channel status for consistent strip tags and aggregate state. `EvangelionSyncBlock` composes a responsive bilingual header, native status plate, four source-shaped readouts, Phase Plot, Scope, and Offset Strips from the same `Arc<SyncModel>`. The host chooses the meta line with `SyncMeta::{Default, Hidden, Custom}` and can override the scope alarm's Japanese mark. Individual signal parts expose `SyncUnit::{Default, Hidden, Custom}` so the default Offset Strips unit follows changed range/history snapshots. Hosts reconcile the keyed block when they publish a new snapshot; there is no internal animation clock or idle redraw. The [Sync Block gallery](../crates/bbui/examples/evangelion_sync_block_gallery.rs) shows a full Original dashboard and minimal Modern/Mono variants in dark and light contexts. The [signal source notes](evangelion-signals.md) describe exact coverage and limits.

The Waveform slice adds a retained host-clocked dual-phase tube view with a still-reference mode, phase/tolerance alert, amplitude/cycles, configurable axis ticks and labels, header/readout/legend, and per-part color overrides. The published five-strand carrier, eleven-strand signal, six-strand offset, ten-strand reference, and tube ring marks are each drawn through one GPU material rather than one node per curve segment. `advance` applies the source's base angular speed with caller-supplied speed and pause to a host-owned clock; BBUI schedules no internal animation while idle. Hosts stop publishing clock positions when the view is hidden, offscreen, or reduced motion is active. The [Waveform gallery](../crates/bbui/examples/evangelion_waveform_gallery.rs) shows the three presets and visual variants; its 60 Hz animation was recaptured after the source tube pass.

The Hex Field slice adds a single GPU material for its hex lattice, with operation, breach, and spread modes; labels, bands, frame, tags, per-part colors, and active-cell gradient overrides. Its source-shaped overlay places the nameplate in the top caution band, tags and alarm at opposite top corners of the field, and the double-framed label plate near the bottom. `EvangelionHexField` accepts progress and optional ripple position from the host. Native pointer routing snaps hover to cells and emits a normalized click event; the host can animate the ripple without an idle clock. `spread_progress` matches the source's linear, exponential, logistic, and cubic ease-out curves, including the 1.6-second covered hold before an optional loop; callers may also pass a `MotionCurve` or publish custom progress. The [Hex Field gallery](../crates/bbui/examples/evangelion_hex_field_gallery.rs) compares all three presets in dark and light contexts.

The Connectors slice adds all 95 source-ordered bars and IDs, Standby/Contact/Critical/Berserk seating presets, slab and coupling variants, optional traces/border/absolute lines/labels, and a controlled `ConnectorSeating` bitset. Hosts may set IDs directly, advance the pure source-timed sweep, or sample `ConnectorSeating::autoplay` for the published seated hold, sever, severed hold, reseat cycle. Click routing and Space/Enter on the keyboard-selected link emit `WidgetEvent::ConnectorChanged`; arrows and Home/End move selection. Original bars use a GPU square-ended slab, while Modern and Mono use the source's rounded treatment. The wall scales into its assigned bounds and may be placed in BBUI's horizontal scroll container when a fixed source-size view is preferred. Gradient and semantic part colors are configurable, and the original source geometry is shared by paint and hit testing. The [Connectors gallery](../crates/bbui/examples/evangelion_connectors_gallery.rs) shows Original, Modern, and Mono in dark and light contexts; its 60 Hz animation was recaptured after the source parity pass.

The Logic Flow slice adds indexed, host-owned register-stack and listing nodes, named cell and port endpoints, straight weighted or doubled links, three edge breach rules, native cell toggles, drag-to-pan, node movement, Ctrl/Cmd-wheel zoom, and square zoom/fit controls. `FlowIntrusion` computes a seeded, bounded cascade once; the host publishes breached IDs and optional packet positions as time advances. Painting and hit testing share the same graph transform, while idle graphs do no work. `FlowColors` accepts semantic and per-widget color and gradient overrides. The [Logic Flow gallery](../crates/bbui/examples/evangelion_logic_flow_gallery.rs) shows all presets on light/dark surfaces and a 120-frame cascade.

The System Map slice adds a validated, indexed topology of nodes, weighted links, groups, center, and plate, with retained triad, cluster, and ring geometry. `MapState` carries host-owned statuses, verdicts, selection, optional packet phase and stepped flicker. `MapCascade` computes a bounded failure schedule once; the host publishes snapshots as its clock advances. Node and link colors have semantic and gradient overrides, and link status derives from endpoints. Native pointer and keyboard selection emits `SystemMapSelected`. Use `scroll_view` when the map needs its minimum width in a narrow parent. The [System Map gallery](../crates/bbui/examples/evangelion_system_map_gallery.rs) shows Original, Modern, and Mono in light and dark contexts, plus a 120-frame deterministic cascade.

Construct a `FlowGraph` with unique node, cell/port and link IDs, then hold it in an `Arc` and pass it to `EvangelionLogicFlow::new(theme, graph)`. The host owns `breached`, `pulses`, pan/zoom and any saved node positions; BBUI emits `LogicFlowBreached`, `LogicFlowSelected`, `LogicFlowNodeMoved`, and `LogicFlowViewportChanged` events. `set_graph` replaces topology and clears stale position overrides; `fit_view` frames the graph on desktop and `phone_fit` frames the leftmost stack below 600 px. To animate, create `FlowIntrusion::new(&graph, &options)` once, then publish `intrusion.breached_at(elapsed_ms)` when `step(elapsed_ms)` changes. Optional per-link `pulses` in `0..=1` animate packets without rebuilding the graph model. Stop publishing time while hidden or reduced motion is active.

For a controlled wall, publish `ConnectorSeating::from_ids(ids)` or a named preset when host data changes. To animate a transition, calculate `ConnectorSeating::sweep(target, progress)` and set `sweep_front` from a host clock; stop updates when hidden or reduced motion is active. The wall itself schedules no timer. Use `ConnectorLabels::Codes` or `None` at smaller sizes.

For a spreading field, set `mode = HexFieldMode::Spread` and publish `progress` in `0..=1` when the source changes. `spread_progress(elapsed, duration, looped, curve)` is a pure helper for a host clock; omit those updates while hidden or when reduced motion is active. For a click ripple, handle `WidgetEvent::HexFieldClicked { target, position }`, store the normalized `position` as `HexRipple::origin`, and publish `HexRipple::progress` until it reaches one. Set `active_gradient` to two colors to tint the cells horizontally; `colors.accent` independently tints outlines and the ripple. `interactive = false` disables BBUI pointer updates while retaining host-supplied display state. `accessible_name` overrides the default title-based accessible label.

Chart release CPU measurements on the same host: construct a 24-point, two-series chart model **325 ns**; idle app update with 48 mounted charts **15.9 µs**; change one 24-point chart and update the app **20.6 µs**; change one 256-point chart and update the app **32.2 µs**. The painter publishes one fragment on a changed chart and skips rebuilding on idle frames, as tested with 48 mounted charts. These are CPU measurements and do not include GPU presentation time.

Interaction release CPU measurements with 48 mounted 24-point charts: change one hovered sample and update the app **21.42 µs**; change one visible range and update the app **20.94 µs**; update one chart with 24 GPU point markers **21.59 µs**. Pointer motion within the same sample leaves the chart component unchanged and skips a fragment rebuild. A same-run current-branch comparison of one hover change among 48 charts measured **25.911 µs** with source default labels and **25.907 µs** with a custom Y formatter; settled charts do not call the formatter. These costs include one chart repaint, not GPU presentation.

Area chart release CPU measurements: construct a 64-point, two-series model **1.32 µs**; idle app update with 12 mounted area charts **15.49 µs**; change one 64-point chart and update the app **24.99 µs**. The GPU fill shader uses direct interpolation across evenly spaced x controls, avoiding a per-pixel search. The chart WebP contains 120 changing samples encoded at 60 fps; software GPU capture time does not measure hardware presentation frame rate.

After the source chart pass, release CPU measurements with explicit 360×240 layouts were: 64-point two-series Area model build **2.203 µs**, 12 Area charts idle **16.202 µs**, one Area data change **24.144 µs**; 12-point two-series Bar model build **410.61 ns**, 12 Bar charts idle **16.266 µs**, one Bar data change **21.389 µs**, and one host-sampled Bar spike change **21.633 µs**. Changing one 24-point Line chart among 48 measured **23.759 µs**. The retained paint-cache regression checks that a settled Bar performs no repaint and a changed Bar rebuilds one fragment. The refreshed chart WebP covers the source pass and is indexed in [visual coverage](evangelion-visual-coverage.md).

Signal view release CPU measurements: construct a six-channel, 240-sample model **4.67 µs**; idle app update with 48 mounted views **16.36 µs**; replace one offset-history snapshot and update the app among 48 views **25.96 µs** for 32 samples or **56.05 µs** for 240 samples. Snapshot validation uses bounded scans without allocating a channel-ID set. Each changed view publishes one retained fragment; unchanged views have no per-frame geometry work. These timings exclude GPU submission and presentation.

Sync Block release CPU measurements after the source composition pass: compose the full keyed dashboard from one snapshot **15.249 µs**; idle app update with four mounted full blocks **24.660 µs**; replace one six-channel block snapshot and update the app among four **225.43 µs**. The existing twelve-scope idle/change measurements were **15.53 µs** and **26.87 µs**. A separate corrected Phase Plot snapshot change among 48 six-channel, 240-history views measured **23.026 µs**. The source-shaped readouts increase block construction work, while settled views have no clock. These numbers exclude GPU submission and presentation; the changed-block benchmark uses precomputed host snapshots.

Waveform release CPU measurements after the final curve geometry: construct one model **52.57 ns**; idle app update with 48 mounted live views **15.65 µs** (still-reference views **15.73 µs**); change the clock position of one live waveform and update the app among 48 **21.28 µs**. The host drives the animated capture; these costs exclude GPU presentation and host data acquisition.

After the source multi-strand GPU pass, release CPU measurements with explicit 360×240 layouts were **127.00 ns** to build a model, **17.367 µs** for 48 live views idle (**17.309 µs** for reference), **21.951 µs** for one live clock change, and **21.772 µs** for one reference clock change. A paint-cache regression checks three live tube primitives, two reference primitives, zero idle rebuilds, and one changed fragment. These CPU results exclude shader execution and GPU presentation; the refreshed waveform WebP is indexed in [visual coverage](evangelion-visual-coverage.md).

Hex Field release CPU measurements: construct one model **64.23 ns**; idle app update with 48 mounted operation fields **15.92 µs** (spread fields **16.30 µs**); change one field's progress and update the app among 48 **20.88 µs**. The changed-field target is asserted to exist in the benchmark scene. The GPU hex material updates in place, and the shader checks three nearby hex centers per pixel. These CPU figures cover widget model and paint work; they exclude renderer material upload, GPU presentation, and host data acquisition.

After the source overlay pass, release CPU measurements were **111.23 ns** to construct a field, **16.225 µs** for 48 operation fields idle (**16.213 µs** for spread), **19.623 µs** for one changed field among 48, and **21.238 µs** with wrapped source callouts. The overlay source adds text and GPU tape primitives only to a changed field; the paint-cache regression checks zero settled rebuilds and one changed fragment. The refreshed gallery capture is indexed in [visual coverage](evangelion-visual-coverage.md).

Connectors release CPU measurements: construct one full wall model **266.83 ns**; compute one 95-link sweep state **76.84 ns**; idle app update with 12 mounted labelled walls **16.32 µs** (without labels **16.20 µs**); update one labelled wall's sweep state among 12 **45.88 µs**. The changed view rebuilds its bounded paint fragment; idle views do no geometry work. These CPU figures exclude GPU submission and presentation.

After the source square-slab and autoplay pass, release CPU measurements were **365.84 ns** to build the wall model, **76.899 ns** for one sweep state, **50.404 ns** for one autoplay state, **16.592 µs** for 12 labelled walls idle (**16.544 µs** without text), and **46.330 µs** for one changed wall among 12. The square slab uses the existing retained material path with a cheaper fragment branch than a cubic stroke. The refreshed gallery capture is indexed in [visual coverage](evangelion-visual-coverage.md).

Logic Flow release CPU measurements: build and index a five-node, 40-cell graph **5.30 µs** or a 32-node, 256-cell graph **60.56 µs**; construct a deterministic intrusion schedule in **1.53 µs** or **11.02 µs** respectively; produce a half-complete 256-cell breached snapshot in **4.10 µs**; idle app update with 12 mounted graphs **16.44 µs**; update one graph's packet/breach state among 12 **25.56 µs** (with per-cell gradient fills **26.39 µs**). The example caches its intrusion schedule and only publishes a new breached set when the step changes. These CPU numbers exclude renderer submission and GPU presentation.

After the source geometry and listing pass, a seeded 64-line listing builds in **6.237 µs**. Twelve mixed graph/listing views idle in **16.531 µs**, and changing one mixed view costs **31.315 µs**. Twelve stack-only views idle in **16.403 µs**; changing one costs **26.558 µs**, or **26.884 µs** with gradient fills. Source-sized cell rectangles are shared with pointer hit testing. The published 16/19 px stack pitch, 10 px listing rows, external labels, weighted links, and fixed breaches are mapped. The completed 60 Hz capture is indexed in [visual coverage](evangelion-visual-coverage.md).

System Map release CPU measurements: build and index the triad **1.05 µs** or a generated 200-unit fleet **95.60 µs**; build retained geometry **96.52 ns** or **8.72 µs** respectively; construct the fleet failure schedule **984.71 ns** and publish a stepped snapshot **298.42 ns**. Idle app update with 12 triads costs **16.46 µs**; changing one triad among 12 costs **21.14 µs**; changing one 200-unit fleet among four costs **54.64 µs**. Link endpoints and node placements are indexed once, so status and paint updates avoid string lookups and temporary placement tables. These CPU numbers exclude host data acquisition, renderer submission, and GPU presentation.

After the source slab and link pass, triad geometry builds in **99.148 ns**, a 200-node fleet layout in **9.410 µs**, twelve triads idle in **17.469 µs**, one triad change among twelve costs **22.395 µs**, and one 200-node fleet change among four costs **56.890 µs**. The source's individually cut slab corners use one retained GPU material per slab, including optional fill gradient. Wide severed gaps, source-weighted bars, center plate styling, verdict plaques and deterministic failure marks are mapped. A settled map does no paint work; changed states rebuild only their own view fragment. These CPU measurements exclude GPU presentation.

Core control release CPU measurements: construct all five Button variants **2.525 µs**; build a five-option validated Toggle Group model **334.69 ns**; press one ID in place with the resulting set observed **12.63 ns**; build its five-button keyed view **2.517 µs**. Idle app update with 48 mounted groups (240 buttons) costs **18.855 µs**; build, reconcile, and update one changed group among 48 costs **60.075 µs**. The group has no timer or idle selection work. These CPU figures exclude host event processing outside the group, renderer submission, and GPU presentation.

Latest isolated release CPU measurements: build the compact five-digit readout **1.806 µs**, idle app update with 12 compact countdowns **22.301 µs**, and build/reconcile/update one changed compact countdown **30.996 µs**. Build the full source console **8.399 µs**, idle update with six consoles **32.309 µs**, direct digit and accessible-value update plus app update for one of six **34.569 µs** (**33.690 µs** with opt-in segment glow), or full control/snapshot reconciliation plus app update **124.55 µs**. The first segment-node implementation, before the retained painter, took **19.97 µs** to build and **135.62 µs** to change one of 12. Fragment regressions verify zero idle repaint and one changed digit fragment on a direct tick. These CPU measurements exclude GPU presentation.

Level Bars release CPU measurements on the same host after the published-source parity pass: build eight 12-segment bars **9.53 µs** (down from **43.8 µs** with per-cell nodes), build the maximum 16-column, 24-segment source-style view **14.84 µs**, idle app update with 12 mounted views **27.34 µs**, and build/reconcile/update one changed view among 12 **118.31 µs**. The chart geometry is one retained fragment per view; a focused paint-cache regression verifies zero idle rebuilds and one changed fragment. The changed-view cost includes reconciliation of the compatibility view's heading and eight visible value labels and merits further optimization for high-frequency streams. These CPU measurements exclude GPU submission and presentation.

Progress and Meter source-parity release CPU measurements: build one framed Progress **1.185 µs**; build one segmented, ticked Meter **1.342 µs**; classify a Meter region **2.596 ns**; idle app update with 48 mounted Meters **19.922 µs**; build/reconcile/update one changed Meter among 48 **102.00 µs**. Building a host-phased indeterminate snapshot costs **673 ns**; an idle update with 12 mounted, manually phased Progress views costs **19.144 µs**, and changing one among 12 costs **29.144 µs** in Original or **31.556 µs** in Modern. The changed-Meter benchmark includes its label and readout reconciliation. These numbers exclude GPU submission and presentation; the WebP measures visual samples at 60 fps, not hardware frame rate.

Stat Tile and Status Plate source-parity release CPU measurements on the same host: build a fully populated Stat Tile **1.709 µs** or a live Status Plate with Japanese label **1.389 µs**; idle app update with 48 mounted tiles **20.161 µs** or 48 plates **20.087 µs**; build/reconcile/update one changed tile among 48 **74.467 µs** or one changed plate among 48 **93.572 µs**. The changed-plate case switches tone and default word with live semantics. Neither widget schedules an idle clock. The opt-in gradient animation runs in the GPU effect path; these CPU measurements exclude GPU submission, presentation, and the capture harness.

Badge release CPU measurements on this host with Criterion's quick mode: build all six source variants **3.007 µs**; idle app update with 48 mounted gradient-ready badges **17.086 µs**; build/reconcile/update one badge with a new border phase among 48 **22.002 µs**. Static badges schedule no clock or per-frame rebuild. The one-change case advances a host-owned phase, while the dark WebP records 120 visual samples over two seconds. These CPU measurements exclude GPU submission and presentation.

Overlay release CPU measurements on the same host: build dialog appearance **707 ns**, compose a 24-cell emergency wall **31.86 µs**, and build a three-entry toast view **10.63 µs**. These are construction costs; `ToastCenter::generation()` allows hosts to reconcile only when its visible state changes. The animated capture measures visual output, not GPU frame time.

Emergency Hex release Criterion measurements (`cargo bench -p bbui --bench performance --locked -- 'evangelion_overlays/hex_' --noplot`): build the red, amber, and grey variants **2.178 µs**; idle app update with 48 mounted tiles **18.871 µs**; build/reconcile/update one host-clocked strike among 48 **21.236 µs**. The tile is one retained shader material; a renderer regression verifies the material and node are reused when strike progress changes, with zero idle render entries updated. CPU measurements exclude GPU submission and presentation. The overlay WebP contains 120 frames over 2.000 seconds, with 119 changing transitions.

The host can start one strike when an alarm arrives, sample the source curve during its 220 ms life, then stop publishing changes. Pass `reduced_motion` to settle immediately:

```rust
use bbui::evangelion::overlays::{
    EmergencyHexOptions, EmergencyHexTone, emergency_hex_strike_progress, emergency_hex_with,
};

let tile = emergency_hex_with(
    &theme,
    "EMERGENCY",
    EmergencyHexOptions {
        tone: EmergencyHexTone::Red,
        strike_progress: Some(emergency_hex_strike_progress(elapsed_seconds, reduced_motion)),
        ..Default::default()
    },
    &visuals,
);
```

Catalog and modal release CPU measurements (`cargo bench -p bbui --bench performance --locked -- 'evangelion/catalog|evangelion_overlays/(dialog_build|alert_dialog_build)'`): build a five-component catalog with an eight-row Table **4.826 µs**; idle app update **29.70 µs**; rebuild/reconcile/update all five components after changing disclosure, severity, tab, and table data **200.83 µs** (previously **408.76 µs**); construct a Dialog **691 ns** and an Alert Dialog **973 ns**. One changed table cell through declarative reconciliation and update takes **31.04 µs** (previously **187.62 µs**); direct model mutation and update takes **27.11 µs**. A disclosure toggle takes **33.80 µs**. The all-component change is a deliberately broad upper bound. These figures include native layout, text, and data-table work, but exclude GPU submission and presentation. The reduction comes from retaining the Table's unchanged label, role, key, parent links, and layout when its model changes.

Release-mode Criterion measurements on the current 20-CPU ARM host, using `cargo bench -p bbui --bench performance --locked -- evangelion/ --noplot`:

| CPU path | Estimate |
| --- | ---: |
| Construct source-mapped Original dark theme | 13.61 ns |
| Construct source-mapped Modern dark theme | 12.25 ns |
| Construct source-mapped Mono dark theme | 12.55 ns |
| Build one status plate | 745 ns |
| Build one representative card | 1.44 µs |
| Idle app update with 100 mounted status plates | 18.37 µs |
| App update after changing one of 100 plates | 23.66 µs |

The mounted cases include BBUI's normal update systems, not GPU submission or presentation. Later telemetry PRs need separate UI/GPU frame measurements and larger streaming workloads.

## Inputs (9)

| Source widget | BBUI starting point | Work |
| --- | --- | --- |
| [Button](https://www.ff.bio/ui/evangelion/components/button) | Native `Button` and scoped border effects | Implemented: Primary, Secondary, Nominal, Emergency, Monolith, and disabled action states. |
| [Checkbox](https://www.ff.bio/ui/evangelion/components/checkbox) | Native `Checkbox` | Keyed checked group composition; native mixed and disabled states remain available. |
| [Input & Textarea](https://www.ff.bio/ui/evangelion/components/input) | `TextField`, `TextArea`, `InputGroup` | Implemented: separately rendered source labels above native single-line and multiline editors, a labeled clearable input group with one shared focus frame, source text padding, and accessible editor names. |
| [Radio Group](https://www.ff.bio/ui/evangelion/components/radio) | `RadioGroup` | Restyle: single selection and keyboard focus. |
| [Segmented Control](https://www.ff.bio/ui/evangelion/components/segmented-control) | `ChoiceTabs` | Implemented: exclusive selection, native keyboard and transition, per-option mint or alert fill. |
| [Select](https://www.ff.bio/ui/evangelion/components/select) | `Dropdown`, `Combobox` | Restyle: trigger, list, selected and disabled states. |
| [Slider](https://www.ff.bio/ui/evangelion/components/slider) | `Slider` | Restyle: track, ticks, thumb and readout. |
| [Switch](https://www.ff.bio/ui/evangelion/components/switch) | `WidgetNode::switch`, `SwitchVisuals` | Source 44×22 on/off track, square Original or rounded override, state-aware outline/glow/gradient, and a full-row native target with an optional Japanese subtitle. |
| [Toggle Group](https://www.ff.bio/ui/evangelion/components/toggle-group) | Native buttons with pressed AccessKit state | Implemented: validated host-owned single or multiple selection, stable keyed events, and wrapped layout. |

## Display (7)

| Source widget | BBUI starting point | Work |
| --- | --- | --- |
| [Accordion](https://www.ff.bio/ui/evangelion/components/accordion) | `display::accordion_with_japanese`, native `Panel` | Numbered source rows, optional Japanese marks, single/multiple expansion, native reveal and accessibility. |
| [Alert](https://www.ff.bio/ui/evangelion/components/alert) | `Alert`, `AlertAppearance` | Restyle severity banners; keep semantic severity. |
| [Badge](https://www.ff.bio/ui/evangelion/components/badge) | `Badge`, `Tag` | Six published treatments, boxed in Original and bare in Modern/Mono, with semantic palette and per-widget color/gradient overrides. Published Original and FUI type sizes and tracking are implemented and GPU reviewed. |
| [Card](https://www.ff.bio/ui/evangelion/components/card) | `EvangelionShowCard`, native `Button` for Chamber | Typed Episode, Monolith, and Chamber card archetypes with host-owned vote state, glyph outline, and optional GPU gradient border. See [card API and benchmarks](evangelion-cards.md). |
| [Collapsible](https://www.ff.bio/ui/evangelion/components/collapsible) | `display::collapsible_with_japanese`, native `Panel` | File eyebrow, title, separate action target, native animated reveal and persistent state. |
| [Stat Tile](https://www.ff.bio/ui/evangelion/components/stat-tile) | `Label`, `Panel` | Compose key, value, unit and caption; all optional. |
| [Status Plate](https://www.ff.bio/ui/evangelion/components/status-plate) | `Badge`, `Alert`, live-region support | Build a state plate with polite announcements and text/shape state cues. |

## Overlay (8)

| Source widget | BBUI starting point | Work |
| --- | --- | --- |
| [Alert Dialog](https://www.ff.bio/ui/evangelion/components/alert-dialog) | `bbui::modal::ModalDialog` | Restyle destructive confirmation and focus handling. |
| [Alert Flash](https://www.ff.bio/ui/evangelion/components/alert-flash) | Overlay, `bbui_motion` | Build full-screen emergency, danger and alert presentations. |
| [Dialog](https://www.ff.bio/ui/evangelion/components/dialog) | `bbui::modal::ModalDialog` | Restyle standard modal and its actions. |
| [Emergency Hex](https://www.ff.bio/ui/evangelion/components/emergency-hex) | GPU hex tile and source font role | Implemented: 200:173.2 flat-top polygon, triangle marks, red/amber/grey tones, Original fill, Modern/Mono outline and lit, opt-in grain strength with hard-light blend, source-width text stretch, host-clocked one-shot strike, decorative image semantics. Exact fractal-noise pattern remains open; optional tile gradients use the retained GPU mask. |
| [Emergency](https://www.ff.bio/ui/evangelion/components/emergency) | Overlay plus Emergency Hex | Compose a sweeping full-screen alarm wall. |
| [Popover](https://www.ff.bio/ui/evangelion/components/popover) | `WidgetNode::popover_panel`, content overlay | Host-controlled anchored panel with arbitrary child widgets, source gap, viewport flip, and open-change events. Entry/exit motion remains. |
| [Toast](https://www.ff.bio/ui/evangelion/components/toast) | `bbui::toasts::Toast` | Restyle existing toast lifecycle and actions. |
| [Tooltip](https://www.ff.bio/ui/evangelion/components/tooltip) | `Tooltip` | Restyle focus and hover hint. |

## Navigation (1)

| Source widget | BBUI starting point | Work |
| --- | --- | --- |
| [Tabs](https://www.ff.bio/ui/evangelion/components/tabs) | `ChoiceTabs`, workspace tabs | Restyle content tabs without duplicating navigation state. |

## Telemetry (16)

| Source widget | BBUI starting point | Work |
| --- | --- | --- |
| [Area Chart](https://www.ff.bio/ui/evangelion/components/area-chart) | Canvas and GPU path primitives | Build axes, series, stacking, 100% expansion, legend, tooltip and range selection. |
| [Bar Chart](https://www.ff.bio/ui/evangelion/components/bar-chart) | Canvas and GPU path primitives | Build stacked bars, thresholds, highlights, optional spike and ranges. |
| [Line Chart](https://www.ff.bio/ui/evangelion/components/line-chart) | Canvas and GPU path primitives | Build curves, dots, ruler, limit, alarm and series controls. |
| [Hex Field](https://www.ff.bio/ui/evangelion/components/hex-field) | GPU hex geometry, input and motion | Build operation, breach and spread modes with external progress, pointer interaction and labels. |
| [Connectors](https://www.ff.bio/ui/evangelion/components/connectors) | Native wall, pointer events and host motion | Implemented: 95 controlled IDs, slab/coupling, source-timed sweep, labels, traces and fit/overflow options. |
| [Countdown](https://www.ff.bio/ui/evangelion/components/countdown) | Native seven-segment display, source console, and host clock | Implemented: source beveled digit geometry in one retained GPU draw, centiseconds, internal/external/off power states, final-seconds label, pure tempo helper, and the bilingual console with host-controlled radio tempo options and keyed power buttons. |
| [Logic Flow](https://www.ff.bio/ui/evangelion/components/flow) | Indexed native graph and GPU links | Implemented: stacks/listings, breached ports, pan/zoom/drag, edge rules and host-owned intrusion. |
| [Waveform](https://www.ff.bio/ui/evangelion/components/waveform) | GPU curves and motion | Build dual phase/reference traces, threshold, axis, readout and pause rules. |
| [Progress](https://www.ff.bio/ui/evangelion/components/progress) | `Progress`, `ProgressStyle` | Implemented: bare/framed, determinate/indeterminate, 3 sizes, 4 semantic tones, optional label/readout, custom bounds and readout, and AccessKit progress semantics. |
| [Meter](https://www.ff.bio/ui/evangelion/components/meter) | `Progress` geometry plus meter semantics | Implemented: min/max/low/high/optimum regions, fixed tone, ticks, marks, segments, 3 sizes, custom readout, framed layout, and AccessKit meter semantics. |
| [Level Bars](https://www.ff.bio/ui/evangelion/components/level-bars) | One retained fragment and reusable meter semantics | Implemented: source-default bare and framed layouts without numeric headers; optional BBUI numeric headers, 1–24 segments, per-column max/tone/color, normalized low threshold with optional line, optional heading and column labels, and AccessKit meter values. |
| [Phase Plot](https://www.ff.bio/ui/evangelion/components/phase-plot) | Shared sync model and GPU curves | Build channel lead convergence and limit band. |
| [Scope](https://www.ff.bio/ui/evangelion/components/scope) | Shared sync model and GPU curves | Build reference traces, grid, phase drift and alarm plate. |
| [Offset Strips](https://www.ff.bio/ui/evangelion/components/offset-strips) | Shared sync model and GPU curves | Build per-channel history strips, current values and stepped status tags. |
| [System Map](https://www.ff.bio/ui/evangelion/components/system-map) | Indexed native topology and retained GPU paint | Implemented: triad, Kubernetes, and fleet presets; groups, status, selection, packet phase, and host-owned failure cascade. |
| [Table](https://www.ff.bio/ui/evangelion/components/table) | `DataTable` | Restyle tabular telemetry, headers, selection and overflow. |

## Composed block (1)

| Source block | BBUI starting point | Work |
| --- | --- | --- |
| [Sync Block](https://www.ff.bio/ui/evangelion/blocks/sync-block) | Stat Tile, Status Plate, Phase Plot, Scope, Offset Strips | Compose the synchronized dashboard from one shared channel model and host-owned readings. |

## Shared contract before implementation

1. **Namespace and themes.** The public namespace is `bbui::evangelion`. Lower-level controls can live in `bbui_widgets::evangelion`, while modal and toast adapters stay in `bbui`, which already owns those plugins; this follows the existing crate dependency direction. All entries reuse BBUI input routing, layout and motion. One component tree accepts Original, Modern or Mono appearances via scoped semantic tokens. The source [themes](https://www.ff.bio/ui/evangelion/docs/theming) change color, typography and finish without forking behavior. The facade exposes one coherent namespace once the first real widget is implemented.
2. **Data and events.** Hosts own telemetry values, graph topology, countdown time and actions. Widgets accept typed snapshots and ordered updates where streaming matters. Shared sync readings feed Phase Plot, Scope, Offset Strips and Sync Block without each widget running a separate simulation. Local deterministic simulators are examples only.
3. **GPU work.** Animated chart, field, scope, waveform and map geometry uses retained GPU drawing and bounded buffers. Layout and data changes may rebuild geometry; a steady animation must not reshape text, rebuild a mask or upload a whole model every frame. Benchmarks cover cold, one-change, idle and animated paths at multiple data sizes.
4. **Motion and access.** The source uses a shared 500 ms alert beat, short ease-out moves and no more than three flashes per second; every looping effect needs reduced-motion and offscreen behavior ([motion rules](https://www.ff.bio/ui/evangelion/docs/motion-and-sound)). State must remain legible without color or motion. Controls retain keyboard/focus behavior and changing status uses appropriate live regions.
5. **Presentation evidence.** Each implemented family needs dark/light or theme captures, a full-cycle 60 Hz animation where motion matters, responsive layouts, and API examples. UI-pass timing and CPU update timing are reported separately. Optional sound and page-wide bloom are supporting effects, not hidden prerequisites for widgets.

## Proposed delivery order

- **Foundation:** scoped theme tokens, typography, alarm beat, common plate/frame/hazard motifs and a native gallery. Settle the public appearance and host-event APIs first.
- **Core UI skin:** the 21 source entries without standalone registry files, backed by existing BBUI controls where possible. Include keyboard and accessibility parity.
- **Readouts and alarms:** Stat Tile, Status Plate, Progress, Meter, Level Bars, Countdown, Emergency Hex, Alert Flash and Emergency.
- **Live telemetry:** charts, Hex Field, Connectors, Waveform, Logic Flow, System Map, then the shared sync model with Phase Plot, Scope and Offset Strips.
- **Assembly:** Sync Block, with the same host-owned readings and no duplicate clocks.

This document records the full source inventory and the namespace boundary. Completion means every listed entry has its documented native variants, interactions, visual evidence, tests, and performance measurements; an initial adapter alone does not satisfy that gate.
