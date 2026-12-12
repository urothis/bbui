# Evangelion component visual coverage

This table tracks animation evidence for the [42-component inventory](evangelion-widget-namespace.md). The group clips use native BBUI examples at 60 visual samples per second: 120 frames over two seconds, except the 240-frame Emergency takeover over four seconds. Visual coverage is separate from [published-source parity](evangelion-source-audit.md); several widgets shown here remain preliminary adapters. These clips verify visual timing and changing frames, not hardware GPU frame time.

The current 42 rows reference 21 distinct WebP files. An encoded-frame audit on 2026-12-12 found 120 samples and a 2,000 ms total duration in each standard clip, and 240 samples over 4,000 ms in the Emergency takeover. Individual frame delays are 16 or 17 ms. Every referenced clip changes on at least one frame transition; the shared gallery motion in a clip does not prove that every static component within it animates.

Run `python3 scripts/check_evangelion_coverage.py` before publishing media. It checks the 42-row mapping, every referenced WebP and dark/light screenshot, decoded frame count, and encoded 60 Hz durations against the capture script. The current Connectors clip is stale: it contains 120 samples, while its updated capture now requires 180. Recapture it with the final media set after the remaining source review.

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
| Accordion | [disclosures](visuals/animations/evangelion-disclosures-gallery.webp) |
| Alert | [catalog](visuals/animations/evangelion-catalog-gallery.webp) |
| Badge | [badges](visuals/animations/evangelion-badges-gallery.webp) |
| Card | [cards](visuals/animations/evangelion-cards-gallery.webp) |
| Collapsible | [disclosures](visuals/animations/evangelion-disclosures-gallery.webp) |
| Stat Tile | [readouts](visuals/animations/evangelion-readouts-gallery.webp) |
| Status Plate | [readouts](visuals/animations/evangelion-readouts-gallery.webp) |
| Alert Dialog | [modals](visuals/animations/evangelion-modal-gallery.webp) |
| Alert Flash | [contained cards](visuals/animations/evangelion-alert-flash-gallery.webp) · [full-window takeover](visuals/animations/evangelion-alert-flash-takeover-gallery.webp) |
| Dialog | [modals](visuals/animations/evangelion-modal-gallery.webp) |
| Emergency Hex | [overlays](visuals/animations/evangelion-overlay-gallery.webp) |
| Emergency | [full-window takeover](visuals/animations/evangelion-emergency-takeover-gallery.webp) |
| Popover | [overlays](visuals/animations/evangelion-overlay-gallery.webp): host-opened panel and return to closed state |
| Toast | [overlays](visuals/animations/evangelion-overlay-gallery.webp) |
| Tooltip | [overlays](visuals/animations/evangelion-overlay-gallery.webp): pointer dwell, reveal, and departure |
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
