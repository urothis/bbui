# Evangelion component visual coverage

Every entry in the [42-component inventory](evangelion-widget-namespace.md) has a direct WebP link here. Each group clip is captured from a native BBUI example at 120 visual samples over two seconds. Visual coverage is separate from [published-source parity](evangelion-source-audit.md); several widgets shown here remain preliminary adapters. These clips do not measure hardware frame time.

| Component | Animation |
| --- | --- |
| Button | [core-controls](visuals/animations/evangelion-core-controls-gallery.webp) |
| Checkbox | [core-controls](visuals/animations/evangelion-core-controls-gallery.webp) |
| Input & Textarea | [core-controls](visuals/animations/evangelion-core-controls-gallery.webp) |
| Radio Group | [core-controls](visuals/animations/evangelion-core-controls-gallery.webp) |
| Segmented Control | [core-controls](visuals/animations/evangelion-core-controls-gallery.webp) |
| Select | [core-controls](visuals/animations/evangelion-core-controls-gallery.webp) |
| Slider | [core-controls](visuals/animations/evangelion-core-controls-gallery.webp) |
| Switch | [core-controls](visuals/animations/evangelion-core-controls-gallery.webp) |
| Toggle Group | [core-controls](visuals/animations/evangelion-core-controls-gallery.webp) |
| Accordion | [catalog](visuals/animations/evangelion-catalog-gallery.webp) |
| Alert | [catalog](visuals/animations/evangelion-catalog-gallery.webp) |
| Badge | [badges](visuals/animations/evangelion-badges-gallery.webp) |
| Card | [overview](visuals/animations/evangelion-gallery.webp) |
| Collapsible | [catalog](visuals/animations/evangelion-catalog-gallery.webp) |
| Stat Tile | [readouts](visuals/animations/evangelion-readouts-gallery.webp) |
| Status Plate | [readouts](visuals/animations/evangelion-readouts-gallery.webp) |
| Alert Dialog | [modals](visuals/animations/evangelion-modal-gallery.webp) |
| Alert Flash | [overlays](visuals/animations/evangelion-overlay-gallery.webp) |
| Dialog | [modals](visuals/animations/evangelion-modal-gallery.webp) |
| Emergency Hex | [overlays](visuals/animations/evangelion-overlay-gallery.webp) |
| Emergency | [modals](visuals/animations/evangelion-modal-gallery.webp) |
| Popover | [overlays](visuals/animations/evangelion-overlay-gallery.webp) |
| Toast | [overlays](visuals/animations/evangelion-overlay-gallery.webp) |
| Tooltip | [overlays](visuals/animations/evangelion-overlay-gallery.webp) |
| Tabs | [catalog](visuals/animations/evangelion-catalog-gallery.webp) |
| Area Chart | [charts](visuals/animations/evangelion-chart-gallery.webp) |
| Bar Chart | [charts](visuals/animations/evangelion-chart-gallery.webp) |
| Line Chart | [charts](visuals/animations/evangelion-chart-gallery.webp) |
| Hex Field | [hex-field](visuals/animations/evangelion-hex-field-gallery.webp) |
| Connectors | [connectors](visuals/animations/evangelion-connectors-gallery.webp) |
| Countdown | [telemetry](visuals/animations/evangelion-telemetry-gallery.webp) |
| Logic Flow | [logic-flow](visuals/animations/evangelion-logic-flow-gallery.webp) |
| Waveform | [waveform](visuals/animations/evangelion-waveform-gallery.webp) |
| Progress | [gauges](visuals/animations/evangelion-gauges-gallery.webp) |
| Meter | [gauges](visuals/animations/evangelion-gauges-gallery.webp) |
| Level Bars | [telemetry](visuals/animations/evangelion-telemetry-gallery.webp) |
| Phase Plot | [signals](visuals/animations/evangelion-signal-gallery.webp) |
| Scope | [sync-block](visuals/animations/evangelion-sync-block-gallery.webp) |
| Offset Strips | [signals](visuals/animations/evangelion-signal-gallery.webp) |
| System Map | [system-map](visuals/animations/evangelion-system-map-gallery.webp) |
| Table | [catalog](visuals/animations/evangelion-catalog-gallery.webp) |
| Sync Block | [sync-block](visuals/animations/evangelion-sync-block-gallery.webp) |

Dark and light screenshots for each clip are indexed in [the visuals catalog](visuals/README.md). Regenerate a clip with `python3 scripts/capture_evangelion_animations.py --<gallery>` using the gallery name shown in the animation link; use no flag for the overview.
