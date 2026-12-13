# Eva component visual coverage

This table tracks animation evidence for the [42-component inventory](eva-widget-namespace.md). The group clips use native BBUI examples at 60 visual samples per second: 120 frames over two seconds, except the 180-frame Connectors sweep over three seconds and the 240-frame Emergency takeover over four seconds. Visual coverage is separate from [published-source parity](eva-source-audit.md); several widgets shown here remain preliminary adapters. These clips verify visual timing and changing frames, not hardware GPU frame time.

The 42 rows reference 21 distinct WebP files, and the foundation gallery adds a 22nd clip. Each standard clip has 120 samples over two seconds; Connectors has 180 over three seconds, and Emergency takeover has 240 over four seconds. Individual frame delays are 16 or 17 ms. Every referenced clip changes on at least one frame transition; shared gallery motion does not prove that every static component within it animates.

Run `python3 scripts/check_eva_coverage.py` before publishing media. It checks the 42-row mapping, every referenced WebP and dark/light screenshot, decoded frame count, and encoded 60 Hz durations against the capture script.

| Component | Animation |
| --- | --- |
| Button | [core-controls](visuals/animations/eva-core-controls-gallery.webp) |
| Checkbox | [core-controls](visuals/animations/eva-core-controls-gallery.webp) |
| Input & Textarea | [core-controls](visuals/animations/eva-core-controls-gallery.webp) |
| Radio Group | [core-controls](visuals/animations/eva-core-controls-gallery.webp) |
| Segmented Control | [core-controls](visuals/animations/eva-core-controls-gallery.webp) |
| Select | [core-controls](visuals/animations/eva-core-controls-gallery.webp) |
| Slider | [core-controls](visuals/animations/eva-core-controls-gallery.webp) |
| Switch | [core-controls](visuals/animations/eva-core-controls-gallery.webp) |
| Toggle Group | [core-controls](visuals/animations/eva-core-controls-gallery.webp) |
| Accordion | [disclosures](visuals/animations/eva-disclosures-gallery.webp) |
| Alert | [catalog](visuals/animations/eva-catalog-gallery.webp) |
| Badge | [badges](visuals/animations/eva-badges-gallery.webp) |
| Card | [cards](visuals/animations/eva-cards-gallery.webp) |
| Collapsible | [disclosures](visuals/animations/eva-disclosures-gallery.webp) |
| Stat Tile | [readouts](visuals/animations/eva-readouts-gallery.webp) |
| Status Plate | [readouts](visuals/animations/eva-readouts-gallery.webp) |
| Alert Dialog | [modals](visuals/animations/eva-modal-gallery.webp) |
| Alert Flash | [contained cards](visuals/animations/eva-alert-flash-gallery.webp) · [full-window takeover](visuals/animations/eva-alert-flash-takeover-gallery.webp) |
| Dialog | [modals](visuals/animations/eva-modal-gallery.webp) |
| Emergency Hex | [overlays](visuals/animations/eva-overlay-gallery.webp) |
| Emergency | [full-window takeover](visuals/animations/eva-emergency-takeover-gallery.webp) |
| Popover | [overlays](visuals/animations/eva-overlay-gallery.webp): host-opened panel and return to closed state |
| Toast | [overlays](visuals/animations/eva-overlay-gallery.webp) |
| Tooltip | [overlays](visuals/animations/eva-overlay-gallery.webp): pointer dwell, reveal, and departure |
| Tabs | [catalog](visuals/animations/eva-catalog-gallery.webp) |
| Area Chart | [charts](visuals/animations/eva-chart-gallery.webp) |
| Bar Chart | [charts](visuals/animations/eva-chart-gallery.webp) |
| Line Chart | [charts](visuals/animations/eva-chart-gallery.webp) |
| Hex Field | [hex-field](visuals/animations/eva-hex-field-gallery.webp) |
| Connectors | [connectors](visuals/animations/eva-connectors-gallery.webp) |
| Countdown | [telemetry](visuals/animations/eva-telemetry-gallery.webp) |
| Logic Flow | [logic-flow](visuals/animations/eva-logic-flow-gallery.webp) |
| Waveform | [waveform](visuals/animations/eva-waveform-gallery.webp) |
| Progress | [gauges](visuals/animations/eva-gauges-gallery.webp) |
| Meter | [gauges](visuals/animations/eva-gauges-gallery.webp) |
| Level Bars | [telemetry](visuals/animations/eva-telemetry-gallery.webp) |
| Phase Plot | [signals](visuals/animations/eva-signal-gallery.webp) |
| Scope | [sync-block](visuals/animations/eva-sync-block-gallery.webp) |
| Offset Strips | [signals](visuals/animations/eva-signal-gallery.webp) |
| System Map | [system-map](visuals/animations/eva-system-map-gallery.webp) |
| Table | [catalog](visuals/animations/eva-catalog-gallery.webp) |
| Sync Block | [sync-block](visuals/animations/eva-sync-block-gallery.webp) |

Dark and light screenshots for each clip are indexed in [the visuals catalog](visuals/README.md). Regenerate a clip with `python3 scripts/capture_eva_animations.py --<gallery>` using the gallery name shown in the animation link; use no flag for the overview.
