# BBUI

Blender-style UI for Bevy, written in Rust. Run it in a desktop window, a WebGPU browser, or on a mesh in a 3D scene.

| Properties editor | UI on a 3D mesh |
| --- | --- |
| ![Dark properties editor with transform and visibility controls](docs/visuals/examples/properties_editor.png) | ![The same properties editor on a clickable mesh in an FPS scene](docs/visuals/examples/fps_world_ui.png) |

| Node editor | Color ramp | Data table |
| --- | --- | --- |
| ![Node graph with typed sockets and curved links](docs/visuals/examples/node_graph.png) | ![Editable color ramp](docs/visuals/examples/color_ramp.png) | ![Sortable, virtualized data table](docs/visuals/examples/data_table.png) |

Panels, menus, fields, graphs, and tables are real widgets with pointer, keyboard, undo, and AccessKit support. The examples use the same public Rust API as an application.

| Panel collapse | Keyframe curves | Theme switch |
| --- | --- | --- |
| ![Transform panel collapsing while the next panel moves with it](docs/visuals/animations/properties_transform.webp) | ![Linear and eased keyframe tracks](docs/visuals/animations/keyframe_curves.webp) | ![Dark and Light themes switching at runtime](docs/visuals/animations/theme_switch.webp) |

[All example screenshots and animations](docs/visuals/README.md) · [Controls](docs/visuals/examples/controls.png) · [Menus](docs/visuals/examples/menus.png) · [Accessibility](docs/accessibility.md) · [Performance](docs/performance.md)

## Eva visual namespace

![Original, Modern, and Mono BBUI presets with a full gradient cycle at 60 fps](docs/visuals/eva/animations/overview.webp)

The [Eva gallery](crates/bbui/examples/eva/overview.rs) compares scoped Original, Modern, and Mono palettes in native BBUI controls. Its palette presets are customizable; light palettes are BBUI adaptations. Licensed typefaces are embedded and loaded only for the roles a mounted widget uses; a host font override covers Japanese text outside the bundled subset. The two-second clip contains 120 renderer samples and one complete border and progress gradient rotation. Compare [dark](docs/visuals/eva/examples/overview-dark.png) and [light](docs/visuals/eva/examples/overview-light.png) screenshots. The [43-entry inventory](docs/eva/widget-namespace.md) tracks the widget set, and the [visual coverage index](docs/eva/visual-coverage.md) links each entry to a WebP. The [implementation audit](docs/eva/source-audit.md) checks the published component library; the separate [anime-frame review](docs/eva/media-references.md) records what the actual episode frames support and where BBUI still differs. Run `python3 scripts/eva/capture_animations.py --release` to regenerate and verify the optimized renderer capture.

The [Topographic Map gallery](docs/visuals/eva/animations/topography-gallery.webp) shows the three presets with a slow orbit and a two-second vertical scan; [top](docs/visuals/eva/examples/topography-gallery-scan-top-dark.png), [middle](docs/visuals/eva/examples/topography-gallery-pulse-dark.png), and [bottom](docs/visuals/eva/examples/topography-gallery-scan-bottom-dark.png) frames show the terrain-only pulse descending from the highest peaks to the lowest valleys. The host controls scan phase, so settled maps have no pulse clock. The [TOP](docs/visuals/eva/examples/topography-view-top-dark.png), [LOW](docs/visuals/eva/examples/topography-view-low-dark.png), and [STACK](docs/visuals/eva/examples/topography-view-stack-dark.png) captures show the distinct camera views; STACK reveals two retained overlay surfaces above each preset's terrain. The gallery's EXPAND control enlarges one map and pauses rendering the hidden maps; COLLAPSE or Escape restores the gallery; [expanded view](docs/visuals/eva/examples/topography-view-expanded-dark.png). Manual orbit stops that map's demo turntable, and reduced motion or a hidden window pauses the gallery clock.

The [separate contour analysis view](docs/visuals/eva/examples/topography-analysis-dark.png) uses dense green contours on a black bed, guided by the episode 13 bridge monitor. It retains the same GPU terrain scene and keeps the 3D view's camera and height-axis scan independent. The film's separate circuit diagram and text plates are not yet reproduced.

Eva is an independent widget package. Add `bbui_eva` as a dependency and register its plugin after BBUI:

```rust
app.add_plugins(bbui::BbuiPlugin)
    .add_plugins(bbui_eva::EvaPlugin);
```

The same typed widget, semantic theme, input, accessibility, and GPU material hooks are available to external widget packages. See the [package migration contract](docs/eva/package-migration.md).

![Original, Modern, and Mono native controls showing five action variants and changing pressed circuits across 120 frames at 60 fps](docs/visuals/eva/animations/core-controls-gallery.webp)

The [core controls gallery](crates/bbui/examples/eva/core_controls.rs) shows all five source button treatments, a disabled action, controlled multi-select toggles, mint and alert segmented choices, clearable input, and native checkbox, radio, select, textarea, slider, and switch behavior. The source Slider uses an independent mono face for its right-aligned value; callers can use `with_slider_value_face` on other sliders. Original segmented choices use the source accent fill and tone-specific selected text colors. Pressed toggle buttons expose their state to AccessKit. The host owns selections; BBUI reconciles keyed controls and retains their keyboard handling. Compare [dark](docs/visuals/eva/examples/core-controls-gallery-dark.png) and [light](docs/visuals/eva/examples/core-controls-gallery-light.png) screenshots; focused [narrow dark](docs/visuals/eva/examples/core-controls-narrow-dark.png) and [narrow light](docs/visuals/eva/examples/core-controls-narrow-light.png) stills show the wrapped scalar and range Sliders in all three presets. Run `python3 scripts/eva/capture_animations.py --core-controls` to regenerate and verify the two-second 60 fps WebP and narrow stills.

![Original, Modern, and Mono Stat Tiles and Status Plates showing a full two-second host-owned update cycle at 60 fps](docs/visuals/eva/animations/readouts-gallery.webp)

The [source readouts gallery](crates/bbui/examples/eva/readouts.rs) shows optional Stat Tile fields, separately styled units, Japanese labels, and one-line Status Plates with default state words. Their label and number tracking follow the published Original and FUI Sync styles. These readout slots, plus Level Bars labels, accept either preset-styled text or a native `WidgetNode` through `EvaContent`; composed nodes retain their own keys and interactions. One value cycles BBUI's GPU glyph gradient over two seconds as an opt-in extension; omit `gradient_cycle_seconds` to keep it static. Static plates do not announce updates; a live plate uses a polite status region. The host publishes readings only when they change. Compare [dark](docs/visuals/eva/examples/readouts-gallery-dark.png) and [light](docs/visuals/eva/examples/readouts-gallery-light.png) screenshots. Run `python3 scripts/eva/capture_animations.py --readouts` to regenerate the verified 120-frame WebP.

![Six single-surface Badge treatments across Original, Modern, and Mono, with an optional cycling border at 60 fps](docs/visuals/eva/animations/badges-gallery.webp)

The [Badge gallery](crates/bbui/examples/eva/badges.rs) shows the six treatments in the [published stylesheet](https://www.ff.bio/r/eva-ui.json): default, blue, mint, emergency, Red Plate, and Monolith. Original uses compact square badges and the source's red emergency glow; Modern and Mono follow the source's bare FUI text treatment. The source action font is embedded; colors, typography, and a gradient border can be overridden per widget. The extra gradient border is host-clocked and opt-in. Compare [dark](docs/visuals/eva/examples/badges-gallery-dark.png) and [light](docs/visuals/eva/examples/badges-gallery-light.png) screenshots; run `python3 scripts/eva/capture_animations.py --badges` to regenerate the 120-frame WebP.

![Accordion, Collapsible, Alert, Tabs, and Table changing across 120 native BBUI samples](docs/visuals/eva/animations/catalog-gallery.webp)

The [display and data gallery](crates/bbui/examples/eva/catalog.rs) shows Accordion expansion, a separate Collapsible, changing Alert severity, selected Tabs, and a host-updated Table across Original, Modern, and Mono. The Table uses an independent action face for its virtual headers and a mono face for its cells; `WidgetNode::with_table_header_face` can override that header face without replacing the table. Compare [dark](docs/visuals/eva/examples/catalog-gallery-dark.png) and [light](docs/visuals/eva/examples/catalog-gallery-light.png) screenshots; run `python3 scripts/eva/capture_animations.py --catalog` to regenerate the 120-frame WebP. Tabs and Table are source-verified; Accordion, Collapsible, and Alert still have recorded source-parity gaps in the audit.

![Native Dialog and Alert Dialog switching to an unobscured Emergency wall at 60 fps](docs/visuals/eva/animations/modal-gallery.webp)

The [modal and emergency gallery](crates/bbui/examples/eva/modal.rs) shows a Dialog with a native editable field, then Alert Dialog, then dismisses the modal to expose the Emergency wall. `dialog_with_content` and `alert_dialog_with_content` accept arbitrary keyed BBUI children inside the native focus trap and preserve host action IDs. Compare [dark](docs/visuals/eva/examples/modal-gallery-dark.png) and [light](docs/visuals/eva/examples/modal-gallery-light.png) screenshots; run `python3 scripts/eva/capture_animations.py --modals` to regenerate the 120-frame WebP. The [full-window Emergency takeover](docs/visuals/eva/animations/emergency-takeover-gallery.webp) has its own 240-frame 60 fps capture.

![Original, Modern, and Mono alert, Emergency Hex, and toast surfaces, with an opened Popover and Tooltip dwell at 60 fps](docs/visuals/eva/animations/overlay-gallery.webp)

The [overlay gallery](crates/bbui/examples/eva/overlay.rs) shows alerts, three tones and lit/outline Emergency Hex tiles, toasts, a host-opened content Popover, and a Tooltip after native pointer dwell. The clip opens the Popover and then shows the Tooltip after pointer dwell. Its [popover dark](docs/visuals/eva/examples/overlay-gallery-dark.png), [popover light](docs/visuals/eva/examples/overlay-gallery-light.png), [tooltip dark](docs/visuals/eva/examples/overlay-tooltip-dark.png), and [tooltip light](docs/visuals/eva/examples/overlay-tooltip-light.png) captures show each state without overlap; the [modal gallery](docs/visuals/eva/animations/modal-gallery.webp) shows Alert Dialog. The modal adapter keeps BBUI's focus trap and host action IDs; the toast adapter keeps its queue and motion. `emergency_hex_with` accepts a host-clocked strike progress; the tile stays still after it settles. Run `python3 scripts/eva/capture_animations.py --release --overlay` to regenerate the 120-frame clip and dark/light screenshots.

![Original, Modern, and Mono seven-segment countdown, meter, and level-bar readings changing across 120 renderer samples at 60 fps](docs/visuals/eva/animations/telemetry-gallery.webp)

The [telemetry gallery](crates/bbui/examples/eva/telemetry.rs) shows a host-fed seven-segment countdown with internal, external, final-seconds, and power-off states, plus a threshold meter and Level Bars. `CountdownReading` accepts centiseconds and `CountdownPower`; its pure `advanced` helper applies a host-selected tempo without a widget timer. The digits paint through one retained fragment. The countdown heading uses the scoped action face and source tracking, and `EvaVisuals.foreground` recolors its heading and power label. Level Bars show source-style bare cells, low-threshold danger, a custom tone without the threshold line, and a framed layout with labels and a per-column max. The compatibility view additionally shows numeric values. Each column has native AccessKit meter semantics. Their cells and threshold line paint in one retained fragment. Compare the [dark](docs/visuals/eva/examples/telemetry-gallery-dark.png) and [light](docs/visuals/eva/examples/telemetry-gallery-light.png) screenshots; run `python3 scripts/eva/capture_animations.py --telemetry` to regenerate the two-second 60 fps WebP and screenshots.

The [full countdown console example](crates/bbui/examples/eva/countdown_console.rs) adds the source bilingual chassis, five tempo lamps, two power boxes, and GPU beam and stripe fills. `CountdownConsoleOptions` keeps the reading and selected tempo in host state. The tempo rail is a native single-choice control with arrow-key navigation and a `ValueChanged` event under `countdown-tempo`; power buttons emit activation events under keys such as `countdown-power-external`. Set `options.layout = CountdownConsoleLayout::for_width(available_width)` when the host container resizes to stack the panels below 620 logical pixels. Set `visuals.glow_strength` or `theme.with_glow_strength` for opt-in, shape-following GPU glow on lit digits; the default is zero. The example accumulates fractional centiseconds for an accurate 60 Hz clock and updates only the mounted digit component on ordinary ticks; control changes reconcile the console.

![Original, Modern, and Mono Progress and Meter source variants with a full sweep and gradient cycle at 60 fps](docs/visuals/eva/animations/gauges-gallery.webp)

The [Progress and Meter gallery](crates/bbui/examples/eva/gauges.rs) shows bare, small indeterminate, custom-readout, and framed Progress, plus bare, segmented, ticked, and threshold-marked Meter variants. The host supplies value and optional sweep or gradient phase; BBUI retains the geometry and exposes native progress or meter semantics. Compare [dark](docs/visuals/eva/examples/gauges-gallery-dark.png) and [light](docs/visuals/eva/examples/gauges-gallery-light.png) screenshots. Run `python3 scripts/eva/capture_animations.py --gauges` to regenerate the 120-frame WebP and screenshots.

![Original, Modern, and Mono line, bar, and GPU-filled area charts with host-fed values across 120 renderer samples at 60 fps](docs/visuals/eva/animations/chart-gallery.webp)

The [chart gallery](crates/bbui/examples/eva/chart.rs) shows retained line, stacked bar, and GPU-filled area charts with axes, legends, thresholds, sample tooltips, range controls, and host-fed values. The line row shows Original limit alarms, Modern point markers, and Mono status text. Its area row shows stacked draw, 100% share, and step variants across the presets. The Original tooltip moves between samples while Modern switches between 24, 12, and 6 visible points. Range controls accept pointer clicks and keyboard arrows. `ChartValueFormatter::new` supplies custom Y-axis and hover text; the published compact-number defaults apply when omitted, while expanded Area values show percentages. Reuse the formatter instance for unchanged snapshots so settled charts skip formatting work. Compare [dark](docs/visuals/eva/examples/chart-gallery-dark.png) and [light](docs/visuals/eva/examples/chart-gallery-light.png) captures. Each chart owns one retained display-list fragment, and pointer motion within one sample does no paint work. Run `python3 scripts/eva/capture_animations.py --charts` to regenerate and verify the full 60 fps cycle.

![Original, Modern, and Mono phase convergence and offset histories from one shared host snapshot across 120 renderer samples at 60 fps](docs/visuals/eva/animations/signal-gallery.webp)

The [signal gallery](crates/bbui/examples/eva/signal.rs) adds a film-guided five-channel neural diagnostic above the six-channel Phase Plot and Offset Strips views. The diagnostic has separate vertical GPU traces, a shared scan, channel bands, and a ruler. The stock dark preset keeps the episode colors; light mode and custom palettes use semantic inks for readable traces and labels. All views read host-owned state. Compare [dark](docs/visuals/eva/examples/signal-gallery-dark.png) and [light](docs/visuals/eva/examples/signal-gallery-light.png) captures. Run `python3 scripts/eva/capture_animations.py --signals` to regenerate and verify the two-second 60 fps cycle.

![A full Original synchronization dashboard and compact Modern and Mono variants driven by one host snapshot over 120 frames at 60 fps](docs/visuals/eva/animations/sync-block-gallery.webp)

The [Sync Block gallery](crates/bbui/examples/eva/sync_block.rs) composes status, ratio and drift readouts, Phase Plot, Reference Scope, and Offset Strips from one bounded model. Its title, Japanese title, source line, and meta line use the published font roles and tracking; Original frames the title at its measured width. The Scope draws an 8×4 grid, reference trace, six offset traces, scale, and limit alarm. The block can hide its header, readouts, plot, scope, or strips as a whole. Compare [dark](docs/visuals/eva/examples/sync-block-gallery-dark.png) and [light](docs/visuals/eva/examples/sync-block-gallery-light.png) screenshots. At narrow widths, the four readouts form a two-column grid; [dark](docs/visuals/eva/examples/sync-block-narrow-dark.png) and [light](docs/visuals/eva/examples/sync-block-narrow-light.png) stills show the layout and divider lines. The Phase Plot and Offset Strips measure host channel labels before reserving their shared plot gutter; [dark](docs/visuals/eva/examples/sync-host-labels-dark.png) and [light](docs/visuals/eva/examples/sync-host-labels-light.png) captures exercise long labels. Run `python3 scripts/eva/capture_animations.py --sync-block` to regenerate the two-second 60 fps cycle and focused stills.

![Original, Modern, and Mono host-clocked Waveform variants completing one full 60 fps tube cycle](docs/visuals/eva/animations/waveform-gallery.webp)

The [Waveform gallery](crates/bbui/examples/eva/waveform.rs) shows a labelled dual-phase card, bare tubes, custom colors, moving reference traces, and an alert offset. All six panels move in the live gallery and the clip. BBUI retains the curve geometry until the host publishes a new clock position or reading; `EvaWaveform::advance` is an optional pure clock helper that respects speed and pause. The dark presets retain the published Waveform palette, font roles, and 3/1/1 px rail treatments. The GPU winding follows a sine-shaped tube, guided by the supplied film screenshots; the published React oval marks are intentionally absent. On the NVIDIA GB10 Vulkan adapter, the 240-frame offscreen gallery measured 1.780 ms/frame at 1280×800 (561.9 frames/s), including app updates and GPU completion. Compare [dark](docs/visuals/eva/examples/waveform-gallery-dark.png) and [light](docs/visuals/eva/examples/waveform-gallery-light.png) screenshots. Run `python3 scripts/eva/capture_animations.py --waveform` to regenerate and verify the two-second 60 fps cycle.

![Projected green and red solenoid graphs advancing through 120 native GPU frames at 60 fps](docs/visuals/eva/animations/solenoid-gallery.webp)

The separate [Solenoid Graph gallery](crates/bbui/examples/eva/solenoid.rs) studies the paired green and red screen reference. It extends the Waveform strand family across a full circular cross-section and narrows the tube around a local neck. The [horizontal close-up](crates/bbui/examples/eva/solenoid_closeup.rs) studies the magenta and cyan reference with a bend that holds the lower edge in place. Orientation, strand count, fold, rib lighting, colors, and callouts are configurable. Each tube uses one GPU material and a host-owned phase. See the [dark](docs/visuals/eva/examples/solenoid-gallery-dark.png), [light](docs/visuals/eva/examples/solenoid-gallery-light.png), and [close-up](docs/visuals/eva/examples/solenoid-closeup-dark.png) stills, the [close-up animation](docs/visuals/eva/animations/solenoid-closeup.webp), and the [visual study](docs/eva/solenoid.md) for remaining differences from the film images. These are original BBUI reference studies; the published ff.bio Waveform above remains a separate widget.

![Film-guided protein-wall lattice with sparse red breach cells above Modern and Mono Hex Field variants at 60 fps](docs/visuals/eva/animations/hex-field-gallery.webp)

The [Hex Field gallery](crates/bbui/examples/eva/hex_field.rs) now leads with a wide protein-wall lattice drawn from the episode frame: thin blue outlines, sparse red cells, localized bloom, and host-supplied bilingual scanner and navigation labels inside the field. Its light preset uses a pale bed and light slate lattice; the episode-shaped dark preset keeps the original blue-on-black treatment. Modern and Mono variants retain spread, gradient, and theme controls. The field is one GPU material; hosts supply progress and optional pointer position. Idle fields schedule no animation work. Compare [dark](docs/visuals/eva/examples/hex-field-gallery-dark.png) and [light](docs/visuals/eva/examples/hex-field-gallery-light.png) screenshots. Run `python3 scripts/eva/capture_animations.py --hex-field` to regenerate and verify the two-second 60 fps cycle.

![Original, Modern, and Mono Connectors completing a host-driven 180-frame sweep at 60 fps](docs/visuals/eva/animations/connectors-gallery.webp)

The [Connectors gallery](crates/bbui/examples/eva/connectors.rs) shows the 95-link source wall at a readable size in all three presets. `ConnectorStyle` controls viewport padding, bar thickness, trace weight, label scale, and optional seated glow; `ConnectorColors` controls each part and gradient. Wiring stays retained during the host-driven sweep. Compare [dark](docs/visuals/eva/examples/connectors-gallery-dark.png) and [light](docs/visuals/eva/examples/connectors-gallery-light.png) screenshots. Run `python3 scripts/eva/capture_animations.py --connectors` to regenerate and verify the three-second 60 fps sweep.

![Original, Modern, and Mono Logic Flow views advancing a deterministic intrusion with GPU packet trails over 120 frames at 60 fps](docs/visuals/eva/animations/logic-flow-gallery.webp)

The [Logic Flow gallery](crates/bbui/examples/eva/logic_flow.rs) shows register stacks, a listing node, breach-aware links, pan/zoom controls, and host-driven packets at a readable camera scale. `FlowStyle` controls link and frame weight, type and banner scale, field strength, and optional link glow; `FlowColors` controls semantic parts and cell gradients. Packet dots paint in a separate fragment, so their motion leaves graph text and geometry retained. This is a BBUI extension and does not reproduce the anime's [five-partition intrusion screen](docs/eva/media-references.md). Compare [dark](docs/visuals/eva/examples/logic-flow-gallery-dark.png) and [light](docs/visuals/eva/examples/logic-flow-gallery-light.png) screenshots. Run `python3 scripts/eva/capture_animations.py --logic-flow` to regenerate and verify its two-second 60 fps capture.

![Five film-guided subcomputer partitions with host-owned red breach progress over 120 frames at 60 fps](docs/visuals/eva/animations/intrusion-gallery.webp)

The [separate partition intrusion gallery](crates/bbui/examples/eva/intrusion.rs) uses a reusable `EvaPartitionDisplay` with five configurable color bands, a stepped breach, and rotated warning labels. Compare [dark](docs/visuals/eva/examples/intrusion-gallery-dark.png) and [light](docs/visuals/eva/examples/intrusion-gallery-light.png) screenshots; regenerate with `python3 scripts/eva/capture_animations.py --intrusion --release`.

![Original, Modern, and Mono System Map triads, Kubernetes nodes, and fleet relays advancing a failure cascade over 120 frames at 60 fps](docs/visuals/eva/animations/system-map-gallery.webp)

The [System Map gallery](crates/bbui/examples/eva/system_map.rs) now includes a film-guided MAGI arrangement with blue Casper and Balthasar panels, red Melchior, and a partial red breach inside Balthasar. It also shows the berserk triad, Kubernetes health, and a failed fleet relay. The host owns node status, panel fills, intrusion progress, selection, flicker steps, and packet phase. BBUI retains indexed topology and geometry, routes pointer and keyboard selection, and does no idle animation work. The orange MAGI routes are specific to the dark film preset; light mode uses its semantic route colors. Compare [dark](docs/visuals/eva/examples/system-map-gallery-dark.png) and [light](docs/visuals/eva/examples/system-map-gallery-light.png) screenshots. Run `python3 scripts/eva/capture_animations.py --system-map` to regenerate and verify the 120-frame 60 fps WebP.

![Episode, Monolith, and Chamber cards across three presets, with an opt-in GPU gradient edge over 120 frames at 60 fps](docs/visuals/eva/animations/cards-gallery.webp)

The [Card gallery](crates/bbui/examples/eva/cards.rs) shows the three source archetypes with host-owned vote state and an optional gradient around the Chamber silhouette. Compare [dark](docs/visuals/eva/examples/cards-gallery-dark.png) and [light](docs/visuals/eva/examples/cards-gallery-light.png) screenshots. Run `python3 scripts/eva/capture_animations.py --cards` to regenerate the 120-frame clip.

![Accordion and Collapsible revealing and closing across Original, Modern, and Mono at 60 fps](docs/visuals/eva/animations/disclosures-gallery.webp)

The [Disclosures gallery](crates/bbui/examples/eva/disclosures.rs) shows native Accordion and Collapsible transitions with separate hit targets and host-owned open state. Compare [dark](docs/visuals/eva/examples/disclosures-gallery-dark.png) and [light](docs/visuals/eva/examples/disclosures-gallery-light.png) screenshots. Run `python3 scripts/eva/capture_animations.py --disclosures` to verify the two-second loop.

![Contained Eva Alert Flash variants scrolling and blinking at 60 fps](docs/visuals/eva/animations/alert-flash-gallery.webp)

The [contained Alert Flash gallery](crates/bbui/examples/eva/alert_flash.rs) shows the source alarm variants with a host-owned clock. Compare [dark](docs/visuals/eva/examples/alert-flash-gallery-dark.png) and [light](docs/visuals/eva/examples/alert-flash-gallery-light.png) screenshots; regenerate with `--alert-flash`.

![Full-window Alert Flash in the native modal focus scope at 60 fps](docs/visuals/eva/animations/alert-flash-takeover-gallery.webp)

The full-window takeover now defaults to the episode-guided saturated red ALERT composition with a huge black word and inward chevrons. It uses host-owned state in the native modal focus scope. Compare [dark](docs/visuals/eva/examples/alert-flash-takeover-gallery-dark.png) and [light](docs/visuals/eva/examples/alert-flash-takeover-gallery-light.png) screenshots; regenerate with `--alert-flash-takeover`.

![Full-window Emergency honeycomb ignition and pulse over four seconds at 60 fps](docs/visuals/eva/animations/emergency-takeover-gallery.webp)

The [Emergency takeover gallery](crates/bbui/examples/eva/emergency_takeover.rs) captures seeded wall ignition, pulse, and a native modal acknowledgement over 240 frames. CRT and tile grain are opt-in, and the showcase enables both. Compare [dark](docs/visuals/eva/examples/emergency-takeover-gallery-dark.png), [light](docs/visuals/eva/examples/emergency-takeover-gallery-light.png), and [settled](docs/visuals/eva/examples/emergency-takeover-gallery-settled.png) screenshots. Run `python3 scripts/eva/capture_animations.py --emergency-takeover` to regenerate and verify the four-second clip.

## Assistant conversations

![A mock conversation: compose and send, stream a reply, approve a tool, and render a diagram](docs/visuals/animations/assistant-conversation.webp)

The [four-second mock exchange](docs/visuals/animations/assistant-conversation.webp) is captured from the BBUI renderer at 60 Hz. It shows composing and sending a prompt, an assistant reply arriving through host events, a tool approval, and a rendered diagram with an interactive choice.

![Empty assistant conversation with a centered composer](docs/visuals/examples/assistant-empty.png)

![Assistant conversation with host-owned streaming, a rendered diagram, math, tool approval, generated choice control, and composer](docs/visuals/examples/assistant-showcase.png)

![Assistant reply streaming over two seconds at 60 fps](docs/visuals/animations/assistant-stream.webp)

The [assistant showcase](crates/bbui/examples/assistant_showcase.rs) starts with an empty thread and a centered composer. Sending the first turn animates the composer into its bottom dock and starts the deterministic local stream. The user turn has a compact bubble; one assistant response pane contains distinct sections for the answer, thinking summary, diagram, math, tool, source, and a host-approved generated UI tree. The example tree composes a panel, row, choice, and switch with stable child IDs, plus a BBUI tag rendered by a host-registered component. The mock reply shows animated thinking dots until the first summary update, then streams the summary before its answer and adds a diagram while the reply is still streaming. Send, Stop, Edit, Retry, tool approval, and generated controls act on the local conversation; Enter sends and Shift+Enter adds a newline. `ConversationView` accepts sequenced updates or a replacement snapshot; `ConversationMount` appends streaming text to its mounted label and reconciles changed message structure only when needed. The host owns conversation state, persistence, tool execution, and generated-control admission. Math and Mermaid diagrams use one SVG-to-image path on desktop and WebGPU; native cold renders run on a worker and browser hosts can publish prepared images. Voice controls are disabled placeholders. See the [assistant integration guide](docs/assistant.md) for the event and action API. Run `cargo run -p bbui --example assistant_showcase` or use `scripts/build_assistant_web.sh` to package the [browser page](web/assistant_showcase/index.html).

## Letter-shaped text effects

![Gradient fill, outline, glow, and wrapped display text through one full 60 fps palette cycle](docs/visuals/animations/text-effects.webp)

Opt-in `UiTextEffects` adds a four-color gradient fill, a hollow outline-only mode, and soft glow to display labels. The two-second capture samples the real GPU renderer at 60 Hz. The effect reuses Bevy's shaped glyphs and atlas; settled labels animate in the shader without rebuilding text or uploading masks each frame. The [gallery screenshot](docs/visuals/examples/text-effects.png) shows wrapped text and separate treatments. Run `cargo run -p bbui --example text_effects`, or see the [widget guide](docs/widgets.md#display-text-effects).

## Tags, badges, and keyboard hints

| Dark | Light |
| --- | --- |
| ![Filled and outlined tags, dot and count badges, and shortcut hints in the dark theme](docs/visuals/examples/indicators-dark.png) | ![The same indicators in the light theme](docs/visuals/examples/indicators-light.png) |

`Tag`, `Badge`, and `KeyboardHint` are reusable display-only widgets. Tags use semantic or custom colors and filled or outlined styling. Badges show dots, counts, or icons; counts cap at `99+` by default. A `Mod` shortcut hint displays the host platform's primary modifier. Run `cargo run -p bbui --example indicators`, or see the [widget guide](docs/widgets.md).

![Animated gradient borders, glows, and fills on tags, badges, and keyboard hints](docs/visuals/animations/indicators-gradient.webp)

All three indicators accept `UiVisualEffects` for animated borders and glows, and `.with_fill_gradient(...)` for a moving fill. `indicator_fill_phase_binding()` drives the fill with the same `MotionClip` pattern used by progress bars. The clip shows one complete palette rotation in two seconds at 60 fps.

## Switch visual modifiers

| Fill and border rotate together, switch held on | Square track outline with glow |
| --- | --- |
| ![Rounded switch held on while its four-color fill and border gradients complete one full rotation](docs/visuals/animations/settings-rounded-gradient-cycle.webp) | ![Square switch cycling with a single track outline and blue underglow](docs/visuals/animations/settings-square-outline-glow.webp) |

The rounded closeup is an 8× view of one complete, two-second palette rotation
with the switch held on. The square closeup is 4×. Both use actual renderer
frames at 60 fps. Its fill and border share the same palette phase.
`SwitchVisuals` lets each switch combine track and thumb gradients, outlines,
and a track glow. Each can use different off and on colors, including theme
tokens, and fades with the switch transition. Gradient palettes can rotate with
the existing motion system. The rounded example uses the same four-color palette
as the existing animated gradient border demo for both its track and border;
the square example has a single track outline and glow.

![Full settings page with rounded and square switches toggling at 60 fps](docs/visuals/animations/settings-switches.webp)

The [settings page](docs/visuals/examples/settings-page-dark.png) demonstrates
roomy preference rows, helper text, trailing controls, aligned sidebar labels,
an in-field search hint, and rounded and square animated switches. The preview
uses 120 frames from the offscreen renderer over two seconds. Run
`cargo run -p bbui --example settings_page` to use it in
either theme. Both switch shapes accept [theme-token or fixed-color overrides](docs/widgets.md#switches-steppers-and-sidebars).

## Input groups

![Search and plain input groups in the dark theme](docs/visuals/examples/input-group-dark.png)

`WidgetNode::input_group` adds a leading icon, accessible clear button and optional shortcut hint to the existing text field. The text lane reserves space for those controls; the edit buffer, caret and focus border stay in one frame. [Light theme](docs/visuals/examples/input-group-light.png) · [Runnable example](crates/bbui/examples/input_group.rs)

[Focused search field](docs/visuals/examples/input-group-focus-dark.png)

## Compact choice tabs

| Dark | Light |
| --- | --- |
| ![Pill, outline, and underline choice tabs in the dark theme](docs/visuals/examples/choice-tabs-dark.png) | ![The same choice tabs in the light theme](docs/visuals/examples/choice-tabs-light.png) |

`WidgetNode::choice_tabs` gives settings and view modes a small, keyboard-operated single-choice control. Pill, outline, and underline styles support square or rounded corners; the selection moves with a short transition. `ChoiceTabs::with_selected_colors` and `with_selected_foregrounds` let each option choose its selected fill and readable text color. `with_animated_selection(false)` snaps controls whose cells have independent selected visuals, such as the Eva countdown tempo rail. [Runnable example](crates/bbui/examples/choice_tabs.rs)

## Searchable combobox

| Dark | Light |
| --- | --- |
| ![Searchable combobox with filtered options in the dark theme](docs/visuals/examples/combobox-dark.png) | ![The same combobox in the light theme](docs/visuals/examples/combobox-light.png) |

`WidgetNode::combobox` combines text filtering with BBUI's dropdown popup. It supports single and multiple selection, keyboard navigation, and an empty result state. [Runnable example](crates/bbui/examples/combobox.rs)

[Multiple selection open](docs/visuals/examples/combobox-multiple-dark.png) · [No matches](docs/visuals/examples/combobox-empty-dark.png)

## Dockable workspace

![A tab being dragged and docked into a new workspace split](docs/visuals/animations/workspace_dock.webp)

`Workspace` adds connected tabs, split and grid docking, tab reordering, keyboard docking, and undo/redo within one Bevy window. Stable pane IDs make layouts serializable; moving a pane keeps its mounted UI, and completed changes emit Bevy `WorkspaceEvent` messages. See the [splitter resize animation](docs/visuals/animations/workspace_resize.webp), [workspace guide](docs/workspace.md), and [light-theme capture](docs/visuals/examples/workspace-light.png).

## Native macOS menus

| File menu and nested Recent | View menu with checked Grid |
| --- | --- |
| ![Native macOS File menu with New and Save commands](docs/visuals/examples/native-menu-file.png) | ![Native macOS View menu with Show Grid checked](docs/visuals/examples/native-menu-view.png) |

The host chooses the application menu, commands, nested menus, and checkmarks. `CommandRegistry` supplies the labels, enabled states, and shortcuts shared with a BBUI command palette; BBUI sends selected command IDs back to the app. The example enables Save after File > New, toggles Show Grid, and lets the host intercept Quit when a document has unsaved changes. Run `cargo run -p bbui --example native_menu` on macOS; see the [native menu guide](docs/native-menu.md) for the model and main-thread requirements.

## Visual effects

| Gradient border | Edge glow | Combined |
| --- | --- | --- |
| ![Gradient colors rotating around a card border](docs/visuals/animations/gradient-border.webp) | ![Colored edge glow pulsing around a card](docs/visuals/animations/edge-glow.webp) | ![Rotating gradient border with pulsing edge glow](docs/visuals/animations/border-edge-glow.webp) |

`UiVisualEffects` adds an optional border and edge glow to any widget node. Each can use one color or an evenly spaced palette, with fixed colors or theme tokens. They stay still unless a BBUI motion binding animates border or glow strength or palette phase; reduced motion follows the existing motion setting. These two-second preview loops show each moving effect at 60 fps. See the [full composition](docs/visuals/animations/visual-effects.webp), or run `cargo run -p bbui --example visual_effects` for the live window.

Use `UiBorderEffect::solid` or `UiBorderEffect::gradient` for a border, and `UiEdgeGlow::solid` or `UiEdgeGlow::gradient` for light around the silhouette. Attach either through `WidgetNode::with_visual_effects`.

**Border options**

| Solid static | Solid pulsing | Multicolor static | Multicolor rotating |
| --- | --- | --- | --- |
| ![Fixed cyan border](docs/visuals/animations/border-solid-static.webp) | ![Cyan border pulsing](docs/visuals/animations/border-solid-animated.webp) | ![Fixed multicolor border](docs/visuals/animations/border-gradient-static.webp) | ![Multicolor border rotating](docs/visuals/animations/border-gradient-animated.webp) |

**Edge glow options**

| Solid static | Solid pulsing | Multicolor static | Multicolor rotating |
| --- | --- | --- | --- |
| ![Fixed cyan edge glow](docs/visuals/animations/glow-solid-static.webp) | ![Cyan edge glow pulsing](docs/visuals/animations/glow-solid-animated.webp) | ![Fixed multicolor edge glow](docs/visuals/animations/glow-gradient-static.webp) | ![Multicolor edge glow rotating](docs/visuals/animations/glow-gradient-animated.webp) |

Run `BBUI_VISUAL_VARIANTS=1 cargo run -p bbui --example visual_effects` to compare all eight in one window.

## Progress bars

![Plain, gradient, segmented, luminous, indeterminate, and square progress bars](docs/visuals/animations/progress-gallery.webp)

`Progress` supports continuous or segmented fills, theme colors or custom solid and gradient palettes, and optional border and edge glow on the filled portion. `ProgressCorners` chooses theme, square, explicit radius, or pill corners for the track, fill, segments, border, and glow together. The glow follows the value instead of surrounding the whole track. Indeterminate bars sweep automatically and show a still indicator with reduced motion. Motion bindings can animate the displayed value, gradient palette, border and glow palette rotation, and border or glow strength; the preview clips capture 120 frames over two seconds at 60 fps.

```rust
let cyan = Rgba(0.27, 0.91, 0.88, 1.0);
let blue = Rgba(0.28, 0.68, 1.0, 1.0);
let violet = Rgba(0.66, 0.42, 1.0, 1.0);
let glow_color = Rgba(0.27, 0.91, 0.88, 0.22);
let style = ProgressStyle::gradient([cyan, blue, violet])
    .with_corners(ProgressCorners::Pill)
    .with_segments(12)
    .with_fill_glow(UiEdgeGlow::solid(glow_color, 10.0, 0.0));
let bar = WidgetNode::progress(0.64).with_progress_style(style);
let busy = WidgetNode::indeterminate_progress();
```

Compare the [gradient](docs/visuals/animations/progress-gradient.webp), [segmented](docs/visuals/animations/progress-segmented.webp), [glowing](docs/visuals/animations/progress-glow.webp), and [indeterminate](docs/visuals/animations/progress-indeterminate.webp) clips, or run `cargo run -p bbui --example progress_gallery`.

## Alerts

| Dark | Light |
| --- | --- |
| ![Inline alerts and a floating toast](docs/visuals/examples/alert-gallery-dark.png) | ![Alerts in the light theme](docs/visuals/examples/alert-gallery-light.png) |

`Alert` presents info, success, warning, or error feedback with optional action and dismiss controls. Floating toasts use the same card presentation while `ToastCenter` keeps its timed queue and entrance and exit motion. Inspect the [60 fps toast animation](docs/visuals/animations/toasts.webp), or run `cargo run -p bbui --example alert_gallery`.

## Empty states

| Dark | Light |
| --- | --- |
| ![Empty search, file, and compact views](docs/visuals/examples/empty-state-dark.png) | ![The same empty views in the light theme](docs/visuals/examples/empty-state-light.png) |

`EmptyState` composes a media slot, title, description, and existing action control. Choose plain, filled, or outlined surfaces and center or leading alignment. Run `cargo run -p bbui --example empty_state` to inspect the live gallery.

## Skeleton placeholders

![Text, avatar, card, and list placeholders pulsing at 60 fps](docs/visuals/animations/skeleton-pulse.webp)

`Skeleton` supplies themed rectangles, circles, and text lines for loading layouts. `Skeleton::start_pulse(world, entity)` repeats a two-second opacity cycle on every painted block in a mounted skeleton, including multiline text. It returns handles to cancel when loading finishes. Reduced motion settles at full opacity. Compare [dark](docs/visuals/examples/skeleton-gallery-dark.png) and [light](docs/visuals/examples/skeleton-gallery-light.png), or run `cargo run -p bbui --example skeleton_gallery`.

## Attachments

| Dark | Light |
| --- | --- |
| ![Attachment cards with upload and failure states](docs/visuals/examples/attachments-dark.png) | ![Attachment cards in the light theme](docs/visuals/examples/attachments-light.png) |

`Attachment` composes a media preview, file metadata, status, optional progress, and existing action buttons. Horizontal cards and vertical preview tiles share the same API. The host owns upload, retry, and removal; the card accepts BBUI border and glow effects. Run `cargo run -p bbui --example attachments`.

## Try it

Requires Rust 1.99 and Bevy 0.20.1. From this repository:

```sh
cargo run -p bbui --example properties_editor
cargo run -p bbui --example fps_world_ui
cargo run -p bbui --example theme_gallery
cargo run -p bbui --example workspace
cargo run -p bbui --example editor_workspace
cargo run -p bbui --example visual_effects
cargo run -p bbui --example progress_gallery
```

For your own app, start with [installing BBUI and mounting a widget tree](docs/getting-started.md). The [widget guide](docs/widgets.md) covers events and keyed updates; the [world-space guide](docs/world-space.md) covers the camera, texture, and mesh setup.
