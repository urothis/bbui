# Eva component visual coverage

This table tracks animation evidence for the [43-entry inventory](widget-namespace.md). The group clips use native BBUI examples at 60 visual samples per second: 120 frames over two seconds, except the 180-frame Connectors sweep over three seconds and the 240-frame Emergency takeover over four seconds. Visual coverage is separate from [published-source parity](source-audit.md); several widgets shown here remain preliminary adapters. These clips verify visual timing and changing frames, not hardware GPU frame time.

The 43 rows reference 22 distinct WebP files, and the foundation gallery adds a 23rd clip. Each standard clip has 120 samples over two seconds; Connectors has 180 over three seconds, and Emergency takeover has 240 over four seconds. Individual frame delays are 16 or 17 ms. Every referenced clip changes on at least one frame transition; shared gallery motion does not prove that every static component within it animates.

Run `python3 scripts/eva/check_coverage.py` before publishing media. It checks the 43-row mapping, every referenced WebP, gallery dark/light screenshots, additional screenshots linked in this index, decoded frame count, and encoded 60 Hz durations against the capture script. Use `python3 scripts/eva/capture_animations.py --release --<gallery>` for optimized native Vulkan recaptures; omit the gallery flag for the overview.

| Component | Animation |
| --- | --- |
| Button | [core-controls](../visuals/eva/animations/core-controls-gallery.webp) |
| Checkbox | [core-controls](../visuals/eva/animations/core-controls-gallery.webp) |
| Input & Textarea | [core-controls](../visuals/eva/animations/core-controls-gallery.webp) |
| Radio Group | [core-controls](../visuals/eva/animations/core-controls-gallery.webp) |
| Segmented Control | [core-controls](../visuals/eva/animations/core-controls-gallery.webp) |
| Select | [core-controls](../visuals/eva/animations/core-controls-gallery.webp) |
| Slider | [core-controls](../visuals/eva/animations/core-controls-gallery.webp); [narrow dark](../visuals/eva/examples/core-controls-narrow-dark.png) and [narrow light](../visuals/eva/examples/core-controls-narrow-light.png) show wrapped scalar and range controls |
| Switch | [core-controls](../visuals/eva/animations/core-controls-gallery.webp) |
| Toggle Group | [core-controls](../visuals/eva/animations/core-controls-gallery.webp) |
| Accordion | [disclosures](../visuals/eva/animations/disclosures-gallery.webp) · [narrow dark](../visuals/eva/examples/disclosures-narrow-dark.png) · [narrow light](../visuals/eva/examples/disclosures-narrow-light.png) |
| Alert | [catalog](../visuals/eva/animations/catalog-gallery.webp) |
| Badge | [badges](../visuals/eva/animations/badges-gallery.webp) |
| Card | [cards](../visuals/eva/animations/cards-gallery.webp) |
| Collapsible | [disclosures](../visuals/eva/animations/disclosures-gallery.webp) · [narrow dark](../visuals/eva/examples/disclosures-narrow-dark.png) · [narrow light](../visuals/eva/examples/disclosures-narrow-light.png) |
| Stat Tile | [readouts](../visuals/eva/animations/readouts-gallery.webp) |
| Status Plate | [readouts](../visuals/eva/animations/readouts-gallery.webp) |
| Alert Dialog | [modals](../visuals/eva/animations/modal-gallery.webp) |
| Alert Flash | [contained cards](../visuals/eva/animations/alert-flash-gallery.webp) · [full-window takeover](../visuals/eva/animations/alert-flash-takeover-gallery.webp) |
| Dialog | [modals](../visuals/eva/animations/modal-gallery.webp) |
| Emergency Hex | [overlays](../visuals/eva/animations/overlay-gallery.webp) |
| Emergency | [full-window takeover](../visuals/eva/animations/emergency-takeover-gallery.webp) |
| Popover | [overlays](../visuals/eva/animations/overlay-gallery.webp): host-opened panel and return to closed state |
| Toast | [overlays](../visuals/eva/animations/overlay-gallery.webp) |
| Tooltip | [overlays](../visuals/eva/animations/overlay-gallery.webp): pointer dwell, reveal, and departure; [dark](../visuals/eva/examples/overlay-tooltip-dark.png) and [light](../visuals/eva/examples/overlay-tooltip-light.png) open-state stills |
| Tabs | [catalog](../visuals/eva/animations/catalog-gallery.webp) |
| Area Chart | [charts](../visuals/eva/animations/chart-gallery.webp) |
| Bar Chart | [charts](../visuals/eva/animations/chart-gallery.webp) |
| Line Chart | [charts](../visuals/eva/animations/chart-gallery.webp) |
| Hex Field | [protein-wall lattice and variants](../visuals/eva/animations/hex-field-gallery.webp) |
| Connectors | [connectors](../visuals/eva/animations/connectors-gallery.webp) |
| Countdown | [telemetry](../visuals/eva/animations/telemetry-gallery.webp) |
| Logic Flow | [logic-flow](../visuals/eva/animations/logic-flow-gallery.webp) |
| Waveform | [waveform](../visuals/eva/animations/waveform-gallery.webp) |
| Progress | [gauges](../visuals/eva/animations/gauges-gallery.webp) |
| Meter | [gauges](../visuals/eva/animations/gauges-gallery.webp) |
| Level Bars | [telemetry](../visuals/eva/animations/telemetry-gallery.webp) |
| Phase Plot | [signals](../visuals/eva/animations/signal-gallery.webp) |
| Scope | [sync-block](../visuals/eva/animations/sync-block-gallery.webp) |
| Offset Strips | [signals](../visuals/eva/animations/signal-gallery.webp) |
| System Map | [system-map](../visuals/eva/animations/system-map-gallery.webp) |
| Topographic Map | [3D terrain](../visuals/eva/animations/topography-gallery.webp): slow orbit and BBUI height-axis scan; [STACK](../visuals/eva/examples/topography-view-stack-dark.png) in all presets; [EXPAND](../visuals/eva/examples/topography-view-expanded-dark.png); [separate flat contour analysis](../visuals/eva/examples/topography-analysis-dark.png) |
| Table | [catalog](../visuals/eva/animations/catalog-gallery.webp) |
| Sync Block | [sync-block](../visuals/eva/animations/sync-block-gallery.webp); [narrow dark](../visuals/eva/examples/sync-block-narrow-dark.png) and [narrow light](../visuals/eva/examples/sync-block-narrow-light.png) show its two-column readouts; [long labels dark](../visuals/eva/examples/sync-host-labels-dark.png) and [long labels light](../visuals/eva/examples/sync-host-labels-light.png) check the shared measured gutter |

Dark and light screenshots for each clip are indexed in [the visuals catalog](../visuals/README.md). Regenerate a clip with `python3 scripts/eva/capture_animations.py --release --<gallery>` using the gallery name shown in the animation link; omit the gallery flag for the overview.

Outside the 43-entry inventory, the film-reference [Solenoid Graph study](solenoid.md) has separate [paired](../visuals/eva/animations/solenoid-gallery.webp) and [horizontal close-up](../visuals/eva/animations/solenoid-closeup.webp) 120-frame clips, each sampled at 60 fps. The capture script checks a few silhouette landmarks as well as frame count, duration, and motion.

The film-guided [Partition Intrusion display](../visuals/eva/animations/intrusion-gallery.webp) is also outside the published 43-entry inventory. Its separate 120-frame clip and [dark](../visuals/eva/examples/intrusion-gallery-dark.png)/[light](../visuals/eva/examples/intrusion-gallery-light.png) stills are checked against the saved [episode frame](media-references.md). The [contour analysis view](../visuals/eva/examples/topography-analysis-dark.png) is a still presentation of the existing Topographic Map scene.
