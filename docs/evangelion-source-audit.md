# Evangelion published-source parity audit

The 42-entry inventory is tracked against the published [registry base](https://www.ff.bio/r/eva-ui.json) and each component implementation. A draft adapter is not a completed source port. A row becomes verified only after its public options, state transitions, appearance rules, accessibility, tests, release benchmark, and dark/light plus 60 fps visual evidence have been checked against the source.

The base dark palette and square Modern corners have been compared with the source CSS. Licensed source font subsets are embedded and selected by Button, Badge, shared controls, Stat Tile, and Status Plate; other component font roles and full Japanese coverage remain open. The light palettes are BBUI adaptations because the reference ships dark presets.

The basic control registry entries contain no standalone component files: their implementation contract is the documented markup, shared `@ui-sdk/react` primitives, and `eva-ui` CSS. Entries with TSX/CSS files are compared against those files directly.

| Entry | Published registry entry | Audit status |
| --- | --- | --- |
| [Button](https://www.ff.bio/ui/evangelion/components/button) | [Registry](https://www.ff.bio/r/eva-button.json) | Source action font and uppercase display applied; remaining CSS and interaction audit pending |
| [Checkbox](https://www.ff.bio/ui/evangelion/components/checkbox) | [Registry](https://www.ff.bio/r/eva-checkbox.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Input & Textarea](https://www.ff.bio/ui/evangelion/components/input) | [Registry](https://www.ff.bio/r/eva-input.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Radio Group](https://www.ff.bio/ui/evangelion/components/radio) | [Registry](https://www.ff.bio/r/eva-radio.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Segmented Control](https://www.ff.bio/ui/evangelion/components/segmented-control) | [Registry](https://www.ff.bio/r/eva-segmented-control.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Select](https://www.ff.bio/ui/evangelion/components/select) | [Registry](https://www.ff.bio/r/eva-select.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Slider](https://www.ff.bio/ui/evangelion/components/slider) | [Registry](https://www.ff.bio/r/eva-slider.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Switch](https://www.ff.bio/ui/evangelion/components/switch) | [Registry](https://www.ff.bio/r/eva-switch.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Toggle Group](https://www.ff.bio/ui/evangelion/components/toggle-group) | [Registry](https://www.ff.bio/r/eva-toggle-group.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Accordion](https://www.ff.bio/ui/evangelion/components/accordion) | [Registry](https://www.ff.bio/r/eva-accordion.json) | Animated adapter gallery added and shared panel header spacing corrected; published CSS and interaction parity pending |
| [Alert](https://www.ff.bio/ui/evangelion/components/alert) | [Registry](https://www.ff.bio/r/eva-alert.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Badge](https://www.ff.bio/ui/evangelion/components/badge) | [Registry](https://www.ff.bio/r/eva-badge.json) | Published base and preset CSS compared: six Original badge treatments use one compact surface; Modern and Mono use unboxed FUI text. Source action faces are embedded; letter spacing remains open. Per-widget color and gradient overrides are retained. |
| [Card](https://www.ff.bio/ui/evangelion/components/card) | [Registry](https://www.ff.bio/r/eva-card.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Collapsible](https://www.ff.bio/ui/evangelion/components/collapsible) | [Registry](https://www.ff.bio/r/eva-collapsible.json) | Animated adapter gallery added and panel content no longer paints through its header; published CSS and interaction parity pending |
| [Stat Tile](https://www.ff.bio/ui/evangelion/components/stat-tile) | [Registry](https://www.ff.bio/r/eva-stat-tile.json) | Source optional fields, separate unit/Japanese styling, value tones, and font roles mapped; benchmarks and 60 fps capture verified. Exact letter spacing and full Japanese glyph coverage remain open. |
| [Status Plate](https://www.ff.bio/ui/evangelion/components/status-plate) | [Registry](https://www.ff.bio/r/eva-status-plate.json) | Source single-line tone/default text, optional Japanese label, opt-out polite live status, and font roles mapped; benchmarks and 60 fps capture verified. Exact letter spacing and full Japanese glyph coverage remain open. |
| [Alert Dialog](https://www.ff.bio/ui/evangelion/components/alert-dialog) | [Registry](https://www.ff.bio/r/eva-alert-dialog.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Alert Flash](https://www.ff.bio/ui/evangelion/components/alert-flash) | [Registry](https://www.ff.bio/r/eva-alert-flash.json) | Source compared: BBUI currently has a static alert plate; source `word`/`jp`/`tag` overrides, marquee/center alignment, speed, capped blink rate, duration/`onDone`, and contained presentation remain missing |
| [Dialog](https://www.ff.bio/ui/evangelion/components/dialog) | [Registry](https://www.ff.bio/r/eva-dialog.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Emergency Hex](https://www.ff.bio/ui/evangelion/components/emergency-hex) | [Registry](https://www.ff.bio/r/eva-emergency-hex.json) | Source compared: GPU flat-top 200×173.2 plate and triangle marks, exact Original dark red/amber/grey default tones, Modern/Mono lit/outline modes, host-clocked strike, grain strength and FUI reduction, SVG `textLength=164` horizontal stretch, hard-light blend, and decorative image semantics implemented. The 48-tile first-paint benchmark measured 3.74 ms in this worktree. Exact fractal-noise pattern and optional tile gradients remain open; the host passes reduced-motion state to the strike sampler. |
| [Emergency](https://www.ff.bio/ui/evangelion/components/emergency) | [Registry](https://www.ff.bio/r/eva-emergency.json) | Source compared: BBUI currently has a static grid; source controlled takeover and dismiss lifecycle, acknowledgement, seeded ignition, scatter/left/right/center fill, and strobe/steady/breathe/blink modes remain missing. Sound is intentionally deferred by user request. |
| [Popover](https://www.ff.bio/ui/evangelion/components/popover) | [Registry](https://www.ff.bio/r/eva-popover.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Toast](https://www.ff.bio/ui/evangelion/components/toast) | [Registry](https://www.ff.bio/r/eva-toast.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Tooltip](https://www.ff.bio/ui/evangelion/components/tooltip) | [Registry](https://www.ff.bio/r/eva-tooltip.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Tabs](https://www.ff.bio/ui/evangelion/components/tabs) | [Registry](https://www.ff.bio/r/eva-tabs.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Area Chart](https://www.ff.bio/ui/evangelion/components/area-chart) | [Registry](https://www.ff.bio/r/eva-area-chart.json) | Source fetched; detailed parity audit pending |
| [Bar Chart](https://www.ff.bio/ui/evangelion/components/bar-chart) | [Registry](https://www.ff.bio/r/eva-bar-chart.json) | Source fetched; detailed parity audit pending |
| [Line Chart](https://www.ff.bio/ui/evangelion/components/line-chart) | [Registry](https://www.ff.bio/r/eva-line-chart.json) | Source fetched; detailed parity audit pending |
| [Hex Field](https://www.ff.bio/ui/evangelion/components/hex-field) | [Registry](https://www.ff.bio/r/eva-hex-field.json) | Source fetched; detailed parity audit pending |
| [Connectors](https://www.ff.bio/ui/evangelion/components/connectors) | [Registry](https://www.ff.bio/r/eva-connectors.json) | Source fetched; detailed parity audit pending |
| [Countdown](https://www.ff.bio/ui/evangelion/components/countdown) | [Registry](https://www.ff.bio/r/eva-countdown.json) | Source compared: seven digit masks, exact beveled segment polygons, SVG positions, two colon sizes, and −5° skew now use one retained GPU draw. Host-owned centiseconds and power states remain; source typography and full interaction audit pending. |
| [Logic Flow](https://www.ff.bio/ui/evangelion/components/flow) | [Registry](https://www.ff.bio/r/eva-flow.json) | Source fetched; detailed parity audit pending |
| [Waveform](https://www.ff.bio/ui/evangelion/components/waveform) | [Registry](https://www.ff.bio/r/eva-waveform.json) | Source fetched; detailed parity audit pending |
| [Progress](https://www.ff.bio/ui/evangelion/components/progress) | [Registry](https://www.ff.bio/r/eva-progress.json) | Source behavior, variants, retained paint, benchmark, and 60 fps capture verified; source font parity remains open |
| [Meter](https://www.ff.bio/ui/evangelion/components/meter) | [Registry](https://www.ff.bio/r/eva-meter.json) | Source region rules, segments, ticks, marks, retained paint, benchmark, and 60 fps capture verified; source font parity remains open |
| [Level Bars](https://www.ff.bio/ui/evangelion/components/level-bars) | [Registry](https://www.ff.bio/r/eva-level-bars.json) | Compared and corrected in #52; variants, benchmark, and 60 fps capture verified |
| [Phase Plot](https://www.ff.bio/ui/evangelion/components/phase-plot) | [Registry](https://www.ff.bio/r/eva-phase-plot.json) | Source fetched; detailed parity audit pending |
| [Scope](https://www.ff.bio/ui/evangelion/components/scope) | [Registry](https://www.ff.bio/r/eva-scope.json) | Source fetched; detailed parity audit pending |
| [Offset Strips](https://www.ff.bio/ui/evangelion/components/offset-strips) | [Registry](https://www.ff.bio/r/eva-offset-strips.json) | Source fetched; detailed parity audit pending |
| [System Map](https://www.ff.bio/ui/evangelion/components/system-map) | [Registry](https://www.ff.bio/r/eva-system-map.json) | Source fetched; detailed parity audit pending |
| [Table](https://www.ff.bio/ui/evangelion/components/table) | [Registry](https://www.ff.bio/r/eva-table.json) | Registry and markup fetched; CSS and interaction audit pending |
| [Sync Block](https://www.ff.bio/ui/evangelion/blocks/sync-block) | [Registry](https://www.ff.bio/r/eva-sync-block.json) | Source fetched; detailed parity audit pending |

The source files are read for review, not vendored into BBUI. This table records the audit gate separately from the implementation status in [the namespace inventory](evangelion-widget-namespace.md).
