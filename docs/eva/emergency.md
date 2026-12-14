# Eva Emergency takeover

The [published Emergency source](https://www.ff.bio/ui/evangelion/components/emergency) combines a seeded honeycomb wall with a full-window alert dialog. BBUI keeps the host in control of time and open state.

```rust
use bbui::eva::overlays::{
    EmergencyOrigin, EmergencyPulse, EmergencyTakeoverHandle,
    EmergencyTakeoverOptions, show_emergency_takeover,
};

let mut options = EmergencyTakeoverOptions::new([1280.0, 900.0]);
options.wall.from = EmergencyOrigin::Scatter;
options.wall.pulse = EmergencyPulse::Strobe;
show_emergency_takeover(world, window, &theme, &options, &visuals)?;
let mut handle = EmergencyTakeoverHandle::bind_window(
    world, window, &theme, &options, &visuals,
).expect("mounted Emergency takeover");

// Only while the takeover is open, on host clock ticks:
options.wall.elapsed = elapsed_since_open;
handle.advance(world, &options.wall);
```

`show_emergency_takeover` uses the native modal scope. It blocks background BBUI input and traps focus. Its button emits `ModalEvent::Action("acknowledge")`; Escape emits `ModalEvent::Escape` when `dismissible` is true. For `dismissible = false`, the host can still call `dismiss_dialog`. The host decides when to reopen or change the content.

Set `options.wall.bloom_strength` from `0.0` to `1.0` to add a shape-following GPU halo around each tile. It defaults to zero; the gallery uses `0.55`. The halo is rendered in the tile draw and does not require a full-window postprocess or host camera configuration.

The layout uses the source's seeded Mulberry32 order, flat-top tile pitch, scatter/left/right/center origins, 40 ms ignition steps, and 220 ms tile strikes. The bottom dock places its heading, code, message, and acknowledgement on one row at wide widths and stacks them on narrow windows. Strobe, steady, breathe, and blink are host-clocked. Reduced motion reveals the settled wall immediately. The handle changes retained GPU tile paint and opacity; it does not rebuild the widget tree on each frame. Once the wall has settled, Breathe changes one GPU shade between the wall and dock, without updating each tile or label. On a window resize, the next `advance` reconciles the tile, dock, haze, and CRT geometry by key; an embedded handle follows the `wall.viewport` supplied to `advance`. Changing the seed, wording, theme, or other static inputs still requires remounting and rebinding. Idle scenes need no clock ticks.

Optimized Criterion measurements at 1280×900 with the shade layer (CPU systems, excluding GPU presentation): layout **2.892 µs**; widget build with CRT and grain **104.49 µs**; widget build with both effects disabled **92.213 µs**; first paint **6.120 ms**; settled update **28.851 µs**; retained ignition/strobe update at 60 Hz **58.259 µs**; continuous breathe update at 60 Hz **30.390 µs**, of which the handle's model advance alone is **451.47 ns**. Before the shared shade, the breathe update measured **1.081 ms** under the same benchmark shape, so this removes about 97% of its CPU cost. With CRT, grain, and tile bloom enabled, a later 20-sample release run measured **102.44 µs** to build, **6.292 ms** for first paint, **28.190 µs** idle, **59.450 µs** for a 60 Hz ignition update, and **30.484 µs** for a 60 Hz breathe update. The new first-paint and settled timings are higher than the preceding run; no hardware GPU timing has been established. GPU stills and a 240-frame, four-second 60 Hz takeover capture were checked with llvmpipe, including a breathe frame comparison; these captures do not measure hardware presentation time.

The original dark palette follows the source. Modern, Mono, and light surfaces use their scoped BBUI palettes and the same behavior. One GPU layer draws the source's CRT scanlines and vignette, and another paints the radial ignition haze. `crt_strength`, `wall.grain`, and `wall.bloom_strength` default to zero. Positive values opt into the CRT overlay, retained tile grain, and tile-local GPU bloom respectively; the showcase sets all three explicitly. The tile shader skips its noise and hard-light path when grain is zero. Sound is deferred by the product decision. A full-scene bloom postprocess and the exact fractal noise texture remain open, along with broader source parity review.
