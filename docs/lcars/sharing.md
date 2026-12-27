# Sharing behavior between EVA and LCARS

[Reference board](README.md) · [Series and film comparisons](across-series.md) · [EVA source at the reviewed revision](https://github.com/urothis/bbui/tree/d1a587300f82a30b2cc7f2eaff22fd3220efcb85/crates/bbui_eva/src)

## Reusable theme

The [LCARS package](../../crates/bbui_lcars/README.md) owns the console geometry, color and type tokens. BBUI owns rectangle fills, scoped themes, selection state and input handling. Both plugins use [BBUI’s shared Barlow registration](../../crates/bbui_text/src/embedded_fonts.rs). The original EVA family name stays available for saved typography overrides. Either theme can load the face independently. The [geometry gallery](geometry.png) exercises both default and compact dimensions.

## Science console

[![Previous console, TNG Brothers reference and revised console](comparison.png)](comparison.png)

[Original prototype](console-before.png) · [First refinement](console-pass1.png) · [TNG reference](frames/12-brothers-1-r.jpg) · [Current GPU capture](console.png)

Both BBUI captures on the board use an 800 × 600 viewport. The [Brothers command panel](https://www.ex-astris-scientia.org/observations/brothers.htm) sets the proportions for the 98 px rail, dense readouts, split divider and right-aligned text. The rounded keys are a separate reference from [The Game](https://www.ex-astris-scientia.org/observations/thegame.htm).

| Feature | First refinement | Current console |
| --- | --- | --- |
| Type | League Gothic | Barlow Condensed Medium at 67% horizontal scale for headings and reports. Numerals use 68% and channel keys use natural width. |
| Telemetry | Six headings with three rows of readings | Six banks of five numeric rows. Each row has three zero-padded fields, giving 90 readings. |
| Divider | Continuous rules with a short color break | A recessed pair of periwinkle and amber marks. The rules narrow around the opening and return to full thickness on the right. |
| Channel selection | Small check marks | Rounded keys with ink captions and an explicit ON or OFF state. Amber indicates checked and periwinkle indicates unchecked. |

[![TNG compact keys from The Game](frames/10-thegame-1-r.jpg)](frames/10-thegame-1-r.jpg)

The still shows key shapes and color groups. Mapping those colors to checked states and adding state labels are BBUI interaction choices. Native checkboxes retain stable accessible names when the captions change.

| Voyager · Flashback | DS9 · The Collaborator |
| --- | --- |
| [![Voyager log](frames/monitor-voy-flashback.jpg)](frames/monitor-voy-flashback.jpg) | [![DS9 table](frames/monitor-ds913-status-thecollaborator.jpg)](frames/monitor-ds913-status-thecollaborator.jpg) |
| The [Voyager monitor](https://www.ex-astris-scientia.org/inconsistencies/monitors_voy.htm) supports the dense header and separated report blocks. The oblique angle limits direct measurements. | The [DS9 monitor](https://www.ex-astris-scientia.org/inconsistencies/monitors_ds9.htm) shows aligned columns across the divider. Its yellow-green palette belongs to a separate treatment. |

Run `cargo run -p bbui_lcars --example console`. Choose a rail key to switch the report. Press it again for standby. The three sensor checkboxes update the channel count independently and retain their state across pages.

The [console geometry](../../crates/bbui_lcars/src/lib.rs) provides a plate, paired elbows, split bands and slots for telemetry and status. The [example](../../crates/bbui_lcars/examples/console.rs) uses the existing [OFL Barlow Condensed subset](../../assets/fonts/eva/README.md) as an approximation. It has no runtime dependency on EVA. The readings are sample data. The controls retain descriptive labels and native checkbox interaction. The colors are visual estimates from a remastered capture. Narrow displays and exact production lettering remain unverified.

[ToggleGroupState and CheckboxGroupState](../../crates/bbui_widgets/src/group_state.rs) own the keys, ordered selection and arbitrary row data. The [EVA adapters](../../crates/bbui_eva/src/controls.rs) keep their view methods and public error names. The [LCARS example](../../crates/bbui_lcars/examples/console.rs) supplies its own labels and uses native button activation and checkbox value events. Press toggles membership while repeating an absolute checkbox value is idempotent.

Run `cargo test -p bbui_lcars --example console -- --include-ignored` to test reconciliation and regenerate this preview on a GPU. The capture checks the elbows, recessed marks, rail buttons, 30 telemetry groups, key shapes and colors, title, status line and footer. The comparison board records this revision and the preserved previous capture.

## Native controls

[LCARS control gallery](controls.png) · [Control builders](../../crates/bbui_lcars/src/controls.rs) · [Interactive example](../../crates/bbui_lcars/examples/console/controls.rs)

EVA and LCARS share BBUI buttons, choice navigation, radio option geometry and slider models. The choice builder derives the tab-list role from tab semantics. Segmented mode selectors keep selection semantics. Both radio adapters use the same row metrics for height and hit testing. The scalar and range sliders share BBUI’s framed track treatment and numeric input handling.

### Command panel comparison

| First pass | Updated gallery | TNG · The Game |
| --- | --- | --- |
| [![Six commands](controls-before.png)](controls-before.png) | [![Nine indexed commands](controls.png)](controls.png) | [![Calibration panel](frames/10-thegame-1-r.jpg)](frames/10-thegame-1-r.jpg) |

The compact keys in *The Game* carry short, dark captions near their lower-right edges. The gallery now fits three indexed rows of three commands in the same area, with a 3 px gap between keys. Each key retains its 36 px height. The optional BBUI `TrailingButtonCaption` treatment shortens long captions visually and keeps the full button label for accessibility.

The broken divider follows the [Voyager log](frames/monitor-voy-flashback.jpg). The capped footer draws on the [DS9 access terminal](frames/monitor-ds913-keypad-whispers.jpg). The engineering commands and index numbers are examples. The slider handles, radio indicators and tab underline are BBUI interaction cues. These frames do not establish how those controls would behave on screen.

## Shared selection

![Native LCARS tabs and EVA radio buttons sharing the log selection](shared-selection.png)

Run `cargo run -p bbui --example shared_selection`. Choose NAVIGATION in the LCARS-style tabs and watch POSITION become selected in EVA. Choose ROSTER in EVA and the tabs switch to PERSONNEL. These controls use different labels and orders for the same three pages.

The [Voyager log](frames/monitor-voy-flashback.jpg), [DS9 personnel file](frames/monitor-ds947-display-thedarknessandthelight.jpg) and [TNG command panel](frames/12-brothers-1-r.jpg) suggested the sample pages. The [example](../../crates/bbui/examples/shared_selection.rs) tests interaction and deliberately uses native controls. The LCARS selector uses scoped theme tokens.

[OptionValues](../../crates/bbui_widgets/src/option_values.rs) stores unique IDs in display order. Use `OptionValues::from_pairs` to preserve label order or `bind_optional` to resolve an optional selection and attach the IDs to the control. Use `index_of` for a required choice or `selected_index` for an optional one. Resolve `WidgetValue::Option` through the emitting control's `value_at` before reordering the options. A cleared or out-of-range index returns `None`. Duplicate IDs and unknown host selections return errors.

[EVA's radio and select adapters](../../crates/bbui_eva/src/controls.rs) re-export the same component and error as `EvaOptionValues` and `EvaOptionError`. Existing ECS queries and imports keep working. The shared implementation has no dependency on either theme. The demonstration links EVA to exercise both controls together.

## Shared readouts

[BBUI readouts](../../crates/bbui_widgets/src/readouts.rs) provide borrowed data for [EVA](../../crates/bbui_eva/src/display.rs) and [LCARS](../../crates/bbui_lcars/src/readouts.rs). The [cross-theme tests](../../crates/bbui/tests/shared_readouts.rs) exercise the same inputs with both renderers.

| Model | Shared behavior | EVA | LCARS |
| --- | --- | --- | --- |
| DataField | Label, value and optional unit | Stat tile with optional caption | Single report line |
| NumericGrid | Bank order, row layout and zero padding | Mono face and density-scaled gaps | Condensed numerals and wider field separators |
| StatusIndicator | Accessible name and optional severity-based live announcements | Status plate with EVA tones | Colored status text |

Existing EVA status plates keep their original polite announcements. The shared adapter uses the BBUI alert severity policy for live updates.

## Package boundaries

The [EVA integration suite](../../crates/bbui_eva/tests/widget_integration.rs) checks keyboard input, control layout, typography and painting through public BBUI APIs. Core tests exercise native geometry and selection behavior without compiling EVA source.

## Shared telemetry

[BBUI telemetry](../../crates/bbui_widgets/src/telemetry.rs) owns normalization, severity, active segment counts, threshold text, sample validation, visible windows, peak calculations and axis rounding. [LCARS](../../crates/bbui_lcars/src/telemetry.rs) composes progress tracks and stacked columns. The [gallery](telemetry.png) uses demonstration data.

[EVA meters and level bars](../../crates/bbui_eva/src/telemetry.rs) accept shared readings and channels. The previous EVA meter type converts into a shared reading and retains its tone method. [EVA charts](../../crates/bbui_eva/src/charts.rs) specialize the shared series with EvaTone. The [cross-theme test](../../crates/bbui/tests/shared_telemetry.rs) passes an EVA plot's series and visible range directly into LCARS. Signed line samples remain specific to EVA. The LCARS chart accepts nonnegative stacked data.

Standalone meters expose one accessible meter per reading, with its actual range and formatted units. Thresholds must satisfy `min ≤ low ≤ optimum_low ≤ optimum_high ≤ high ≤ max` with distinct endpoints. Nonfinite inputs or invalid ranges display INVALID and omit numeric accessibility metadata. Out-of-range finite readings retain their reported text while the track and accessible numeric value clamp to the bounds.

## Next candidates

| Source under crates/bbui_eva/src | Shareable part | Boundary and test |
| --- | --- | --- |
| telemetry.rs, LevelBarsPaint | Batch noninteractive cells behind one retained paint component | Compare a dense numeric matrix with individual labels before sharing a painter. Preserve meaningful accessible data. Never flatten actionable keys into decorative paint. |

The two group models have different validation contracts. Toggle groups reject empty option IDs and report duplicate pressed IDs as UnknownId. Checkbox groups accept one empty option ID and report duplicate checked IDs as DuplicateCheckedId. Shared state tests cover these outcomes.

## Boundaries for the 14 explicit EVA definitions

| Definitions | Decision for the first console |
| --- | --- |
| EvaShowCard, EvaDisclosure | Use existing layout and disclosure primitives. Keep EVA content and motion in the package. |
| EvaChart, LevelBarsPaint | Evaluate the data and batching candidates above. |
| EvaConnectors, EvaLogicFlow, EvaSystemMap | Keep topology and link interaction local. A decorative LCARS elbow has no selectable link or endpoint. |
| SevenSegmentReadout, EvaHexField, EvaPartitionDisplay | Keep display-specific geometry local. The new references show text, tables and rails without a matching need for these painters. |
| EvaSyncView, EvaSolenoidGraph, EvaWaveform, EvaTopoMap | Keep specialized signal and terrain renderers local until another screen requires the same data and interaction. |

The existing button, radio and choice-tab builders already delegate to native widgets in controls.rs. Reuse their event routing, accessibility and focus behavior. Draw the LCARS frame behind the controls. Only promote frame geometry to a shared primitive if another theme needs the same geometry.

## Archive controls

The [sensor archive](archive.png) uses native BBUI text and numeric editing, table sorting, list virtualization and button activation. EVA and LCARS use the same framed dropdown constructor and bind option IDs through `OptionValues`. Each theme chooses its own popup metrics and trigger treatment.

`bbui_widgets::KeypadKey` supplies the key layout and numeric editing actions. LCARS supplies the captions, colors and button shapes. The host chooses a destination field and decides what to do with a committed number. The [example](../../crates/bbui_lcars/examples/console/archive.rs) treats it as a record ID so selection survives changes in row order.

## Operations and diagnostics

[Operations](operations.png) and [confirmation](confirmation.png) use BBUI's alert, progress, menu, panel, tree and modal implementations. Both themes use the same modal focus trap, dismissal and action routing. LCARS now depends directly on `bbui` for the window modal API. It remains independent of EVA.

The shared `navigation` module owns page bounds and thumb geometry. The native slider uses those bounds for both painting and pointer input. The application decides which rows or pages to expose. Context menu commands and pagination buttons can drive the same model.

[Diagnostics](diagnostics.png) and [red alert](red-alert.png) use a normalized `telemetry::LinePlot` for the scanner, schematic bus, signed trace and frequency bins. Each plot is a single retained fragment. Interactive regions remain native buttons. EVA keeps its specialized waveform painter and shares phase advancement with the LCARS diagnostic clock. Both themes use BBUI sample validation and numeric grid formatting. The example owns the simulated contacts, samples and sequence stages.

## Console verification

EVA, LCARS and BBUI's gradient text renderer use the same sRGB luminance and contrast calculations in `bbui_style`. The console uses native buttons and the shared focus outline. Station layout and presets stay in LCARS. While SCAN is visible, each tick updates three plots. Matrix and stage changes trigger their own updates. Hidden diagnostics pause.

## Release benchmark

At 120 Hz each frame has 8.33 ms. The offscreen test at 1120 × 720 on an NVIDIA GB10 (Vulkan, driver 580.196.07) recorded **zero misses across 7,980 frames** in three release runs. The baseline used the same harness with the console from `b789588`. Each optimized percentile below is the highest of the three per-run values. Times are milliseconds through GPU completion.

| Workload | Baseline p95 | Optimized p95 | Optimized p99 | Worst frame | Misses |
| --- | ---: | ---: | ---: | ---: | ---: |
| SCAN animation | 3.036 | 3.152 | 3.586 | 4.276 | 0 / 7,200 |
| Station switch every frame | 7.305 | 6.010 | 6.889 | 7.043 | 0 / 420 |
| Preset or alert change every frame | 14.351 | 5.249 | 5.722 | 5.909 | 0 / 360 |

The baseline missed all 120 theme-change deadlines. The console now reconciles the rail and changes only the departing and arriving panels' visibility on ordinary navigation. Each panel uses BBUI's existing theme scope and remembers its preset and alert. Hidden stations pick up pending changes on entry. This keeps the shared style engine and widget implementations unchanged. Resizing refreshes the visible station. Crossing the side rail or two-row rail boundary rebuilds the shell.

Run from the workspace root with a working GPU.

```sh
BBUI_LCARS_BENCH=1 BBUI_LCARS_DECK=wide cargo test --release --locked -p bbui_lcars --example console capture_console -- --ignored --nocapture
```

The test warms every station for 20 ticks after activation, then advances the simulation by 1/120 second per frame without sleeping. Each run measures 2,400 animated frames, 140 switches through all seven stations and 120 changes cycling Voyager, DS9, Films, Normal and both alerts. Timings start after queuing input. The three cumulative samples end after the host update, Bevy app update and device wait. Benchmark mode skips screenshot readback and file writes. It measures rendering capacity with a warmed GPU. Window presentation, input latency, resize costs and cold startup remain outside this measurement. The published WebPs retain their independent 60 fps timing.

## Free resizing on X11

On Linux X11 the LCARS console and EVA waveform gallery share [backing windows](../../crates/bbui/examples/support/backing.rs) and pipelined rendering. The primary window takes input. X11 clips the visible input-transparent child to the client area. The camera viewport follows the exact physical size, with MSAA off for the 2D UI. A 773 × 617 window draws 773 × 617 pixels.

The camera chooses the smallest fixed target that covers the client from 1216 × 896, 896 × 960, 1376 × 1088 and 1536 × 1440. Larger clients use the expandable surface. Its initial minimum is 1536 × 1088. When monitor information is available, the hidden surface reserves the physical monitor dimensions up to 4096 × 2160 in landscape or 2160 × 4096 in portrait. These bounds limit advance allocation only. Bevy skips acquisition on inactive targets after their initial presentation. GPU configuration stays serialized with submission because concurrent submissions can invalidate wgpu’s idle wait.

If the client outgrows the largest surface, only the exhausted axes expand. Each grows to the larger of the requested size or its old extent plus one eighth (allowance capped at 256 pixels), rounded up to a multiple of 64. After a second at a stable nonzero size, the expandable allocation shrinks if it covers at least 1.5 times the rounded area needed, subject to the monitor reserve. Only allocations are rounded. Leave `BBUI_RESIZE_STEP` unset. Use `BBUI_RESIZE_MODE=direct` for the original path. Wayland and other platforms keep direct rendering.

LCARS now evaluates console breakpoints before layout and hit testing. Previously a resize could change the rail or panel arrangement in Last, one frame after the new dimensions took effect. Both galleries share the camera, surface selection, lifecycle and benchmark logic.

### Resize latency and allocation limits

Both X11 galleries keep Bevy’s main and render threads running concurrently. Short systems execute inline within PreUpdate, Update, PostUpdate, extraction and rendering. This avoids handing each system to a worker. The five surfaces now include 1216 × 896 and 1376 × 1088 targets so common intermediate sizes present fewer pixels. Some larger windows move up to the 1536 × 1440 target sooner.

| Gallery | Drag | Surface changes | Request gap p99 | Longest gap | Over 8.33 ms | Motion p95 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| LCARS | 1320 px, control, 60 s | 0 | 7.49 ms | 16.85 ms | 82/15051 | 14.62 ms |
| EVA | 1320 px, control, 60 s | 0 | 7.77 ms | 17.44 ms | 71/13745 | 16.08 ms |
| LCARS | 1320 px, 60 s | 0 | 7.59 ms | 16.36 ms | 82/15395 | 15.23 ms |
| EVA | 1320 px, 60 s | 0 | 7.63 ms | 19.25 ms | 75/14902 | 16.32 ms |
| LCARS | 1440 px, 8 s | 0 | 7.27 ms | 10.93 ms | 6/1958 | 15.23 ms |
| EVA | 1440 px, 8 s | 0 | 7.83 ms | 11.82 ms | 13/2109 | 15.83 ms |

The controls reran the previous settings with the same timing probes. Median times and request rates for the 60-second runs follow.

| Gallery | Requests/s | Finish and present | Main thread last/wait |
| --- | ---: | ---: | ---: |
| LCARS | 250.8 → 256.6 | 2.73 → 2.36 ms | 1.58 → 0.95 ms |
| EVA | 229.1 → 248.3 | 2.73 → 2.35 ms | 3.29 → 3.01 ms |

Each row is one release run on NVIDIA GB10 Vulkan, Openbox and Xvfb. The drag starts at 1120 × 720 and reaches 1480 pixels wide. Motion is injected at 120 Hz. All runs kept stable surfaces. The fraction over 8.33 ms was nearly unchanged, and p95 motion latency rose slightly in both galleries. Presentation requests do not establish physical scanout timing.

Separate eight-second 1320-pixel profiling runs report p95 per stage.

| Gallery | GPU UI | GPU upscaling | Submit wall time | Finish and present wall time |
| --- | ---: | ---: | ---: | ---: |
| LCARS | 92 µs | 16 µs | 266 µs | 4.09 ms |
| EVA | 74 µs | 21 µs | 647 µs | 4.60 ms |

GPU timestamps cover instrumented passes. Finish and present includes render graph finalization, readback submission and the driver’s presentation call. It accounts for most of the render interval on this virtual display.

The 1320-pixel path uses a 1920 × 2048 virtual display. One four-byte image for each target totals 36.59 MiB. Swapchain counts and driver overhead vary. The 1440-pixel path uses 1920 × 2304. The [previous measurements](https://github.com/urothis/bbui/blob/b99a2624bffcbf5025b665a8d1e417df16a5ccd6/docs/lcars/sharing.md#resize-latency-and-allocation-limits) used Bevy’s default executors and a different set of backing sizes. The earlier runs on this PR recorded 7.69 ms and 7.40 ms p99 for LCARS and EVA. Host scheduling varies across runs. The small p99 differences are within the observed variation. Both galleries saw a small increase in p95 motion latency. EVA’s longest gap also increased.

Use `BBUI_WINDOW_GPU=1` with the window benchmark for asynchronous per-pass GPU diagnostics. The profiler records the latest available measurement per pass and ignores duplicate timestamps. Readback may lag the phase boundary and the profiler adds work, so use separate runs for pacing. The submit and finish timings are wall-clock subintervals of the render bracket. They can overlap GPU execution. The main thread’s last/wait interval also overlaps the renderer.

The `--require-stable` check fails on any reported surface resize during a drag. Startup is outside the measured interval. The galleries retain the original presentation mode and one-frame queue depth request. Mailbox was unavailable here and fell back to immediate presentation, which can tear. A 240 Hz reactive timer did not consistently improve resize intervals. Set `BBUI_RESIZE_MODE=cold` to skip advance preparation.

### Earlier style and allocation measurements

On the LCARS diagnostics station, the previous eight-second oversized drag recorded 152 of 1604 presentation request gaps over 8.33 ms. Main-thread timing isolated recurring spikes in the style pass after input. A profiled baseline saw up to 8.80 ms in that pass, while layout peaked at 0.31 ms. The timing probes bracket scheduled work and can include unrelated systems.

Hovering a container used to enqueue its descendants for style resolution, including retained stations. With an empty stylesheet, built-in hover, capture and focus only affect background and border colors. The shared style engine now resolves those targets locally. Custom rules and concurrent component edits still propagate through the subtree. Sorting the affected nodes now computes each hierarchy key once. With these changes and the original 1024-pixel surface height, an eight-second LCARS run saw 4 of 2229 late gaps, a 47 µs maximum post-input style pass and a 32.74 ms worst gap during the run with one surface resize.

The shared expandable surface now reserves another 64 pixels in height (0.375 MiB per four-byte color image at 100% scale). The `--oversize` path still drags from 1120 × 720 toward 1480 × 1080 and back, sampling at 120 Hz. The new `--allocate` path goes to 1480 × 1200 on a taller 1920 × 1800 virtual display, beyond the prepared height. The driver counts a request once per frame and records whether any surface changed size.

| Gallery | Path | Surface changes | Request gap p99 | Longest gap | Gaps over 8.33 ms | Max post-input style | Matched motion p95 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| LCARS | Oversize, 8 s | 0 | 6.01 ms | 9.46 ms | 3/2342 | 49 µs | 11.52 ms |
| EVA | Oversize, 8 s | 0 | 7.39 ms | 10.86 ms | 12/2041 | 28 µs | 13.72 ms |
| LCARS | Oversize, 60 s | 0 | 6.58 ms | 11.10 ms | 10/16155 | 167 µs | 12.50 ms |
| EVA | Oversize, 60 s | 0 | 7.08 ms | 13.30 ms | 37/14054 | 39 µs | 14.53 ms |
| LCARS | Allocation, 8 s | 1 | 6.76 ms | 29.65 ms | 2/1878 | 148 µs | 14.05 ms |
| EVA | Allocation, 8 s | 1 | 7.95 ms | 26.00 ms | 14/1767 | 32 µs | 15.70 ms |

These release runs use NVIDIA GB10 Vulkan, Openbox and Xvfb. Each row is one run. The two allocation runs spent 20.79 ms (LCARS) and 19.26 ms (EVA) in the surface configuration bracket. That cost remains when a new size exceeds the reserve. The 60-second path injects 7200 movement steps. The shorter paths inject 960 each. Matched motion latency estimates the time between XTest injection and the first request at matching dimensions, excluding ambiguous matches within 100 ms. Presentation requests do not measure physical scanout. See the historical results below for method limitations.

The [earlier three-surface measurements](https://github.com/urothis/bbui/blob/8bf2e7e49e10188dffbd819b98207bc16e6b0a76/docs/lcars/sharing.md#resize-latency-and-allocation-limits) include the smaller drag and growth paths.

### Earlier single-surface measurements

Three eight-second native drags per gallery on NVIDIA GB10 Vulkan using the Openbox and Xvfb setup below gave these results in release mode.

| Gallery | Requests/s | Worst run p95 | Worst run p99 | Gaps above 8.33 ms | Longest gap |
| --- | ---: | ---: | ---: | ---: | ---: |
| LCARS | 324.8–362.9 | 4.35 ms | 5.78 ms | 30 / 8243 | 13.63 ms |
| EVA | 320.8–345.4 | 4.59 ms | 6.63 ms | 20 / 8054 | 16.42 ms |

The benchmark now counts primary window size changes separately from extracted surface resize flags. Each run saw 1109–1226 client size changes across widths 640–1120 with zero surface resize flags and zero skipped attempts. These flags cannot count internal driver retries. Occasional gaps exceeded the 120 Hz budget. Xvfb measures presentation requests only. Verifying visible frame pacing needs physical display timestamps.

### Sustained drags and growth with the earlier 1152 × 1024 surface

One 60-second run per gallery with 7200 movement steps on the same host gave the following results. The driver measures resize input from XTest injection to the first presentation request at matching dimensions. It compares host timestamps, excludes ambiguous repeated positions within 100 ms and counts each motion at most once. The estimate covers matched samples only. A changed window size does not prove that the pixels reached a display. Clock adjustments invalidate this estimate.

| Gallery | Request gap p99 | Longest gap | Above 8.33 ms | Matched motions | Motion to request median / p95 |
| --- | ---: | ---: | ---: | ---: | ---: |
| LCARS | 6.68 ms | 17.58 ms | 72 / 19216 | 6846 | 8.67 / 12.37 ms |
| EVA | 6.91 ms | 13.72 ms | 64 / 18913 | 6853 | 8.47 / 13.89 ms |

Both runs had zero skipped attempts and zero surface resize flags. LCARS observed 9190 client transitions, including 2050 outside the injected positions. Of those, 2026 changed only one axis. EVA observed 8754 transitions with 1610 outside the path, including 1591 single-axis changes. For example, a client could pass through 1108 × 728 between 1108 × 726 and 1104 × 728. Count input steps, intermediate dimensions and surface changes separately.

An eight-second expansion from 1120 × 720 to 1360 × 960 and back twice triggered two surface changes per gallery. The longest request gaps reached 22.45 ms for LCARS and 20.48 ms for EVA. The two surface configuration brackets per gallery took 14.8–16.5 ms. They include scheduling overhead.

wgpu live allocations at the start and end of the 60-second drags were 25.54 → 25.58 MiB for LCARS and 32.55 → 32.55 MiB for EVA. The separate growth tests went from 25.54 → 28.58 MiB and 32.32 → 35.55 MiB respectively. The modest growth stayed below the reclamation threshold. The allocator reserved 192 MiB throughout the sampled boundaries. These are allocator snapshots, excluding driver-managed swapchain memory and other allocations outside wgpu. They do not measure peak GPU residency.

### Reproduce the current measurements

After building the release examples, run the following with the native driver dependencies below. The lifecycle check also needs Pillow and python-xlib.

```sh
for gallery in lcars eva; do
    python3 -B scripts/benchmark_window_drag.py "$gallery" --seconds 60
    python3 -B scripts/benchmark_window_drag.py "$gallery" --grow
    python3 -B scripts/benchmark_window_drag.py "$gallery" --oversize
    python3 -B scripts/benchmark_window_drag.py "$gallery" --oversize --seconds 60
    BBUI_RESIZE_MODE=cold python3 -B scripts/benchmark_window_drag.py "$gallery" --allocate
    python3 -B scripts/benchmark_window_drag.py "$gallery" --allocate
    python3 -B scripts/benchmark_window_drag.py "$gallery" --overflow --require-stable
    BBUI_WINDOW_GPU=1 python3 -B scripts/benchmark_window_drag.py "$gallery" --overflow --require-stable
    python3 -B scripts/benchmark_window_drag.py "$gallery" --deep --require-stable
    python3 -B scripts/benchmark_window_drag.py "$gallery" --overflow --seconds 60 --require-stable
done
python3 -B scripts/check_gallery_window.py
```

The [lifecycle check](../../scripts/check_gallery_window.py) opens a fresh process per scale (100%, 125%, 150%, 200%) under Xvfb. It checks for X11 and event-loop errors even on a successful process exit. All backing windows are released before Bevy closes the primary window to avoid destroying an active drawable. It exercises odd sizes, minimize and restore, maximize, fullscreen, stable backing sizes and close for both galleries. It compares the static LCARS client against direct rendering at each scale. At 100% it also compares archive navigation, wheel scrolling, keyboard text selection, scrollbar dragging and tooltip display. The tooltip comparison samples the popup region to exclude the animated loading indicator. EVA is continuously animated, so the check requires nonblank content and correct geometry without comparing different animation frames. Live changes between physical monitors and native Wayland remain untested.

## Live window resizing

The following scripted measurements use direct rendering.

**Continuous resizing remains below 120 fps.** Surface configuration took the most time in both galleries. On Linux the LCARS console and EVA waveform example now request a maximum frame latency of one. The graphics backend can clamp the hint. Other examples, BBUI application defaults and other operating systems are unchanged.

The table compares Bevy's default latency hint of two against two runs per gallery with the new hint. Rates count presentation requests per second. All times are p95 milliseconds. Ranges show the two individual runs. The final column counts request intervals above 8.33 ms.

| Gallery and hint | Requests/s | Interval | Surface | Acquire | Color targets | Depth | Render | Over budget |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| LCARS default | 45.4 | 25.849 | 17.494 | 0.021 | 0.042 | 0.259 | 2.286 | 357 / 362 |
| LCARS one frame | 53.6–53.7 | 20.638–21.346 | 12.766–13.105 | 0.023–0.027 | 0.048–0.054 | 0.281–0.300 | 1.926–2.272 | 847 / 857 |
| EVA default | 47.4 | 25.693 | 19.426 | 0.020 | 0.039 | 0.261 | 4.107 | 375 / 379 |
| EVA one frame | 61.7–63.5 | 17.343–19.384 | 12.278–14.106 | 0.019 | 0.037–0.038 | 0.266–0.269 | 2.098–2.280 | 978 / 1000 |

At a fixed 1120 × 720 with the one-frame hint, LCARS recorded zero intervals over budget in 3,004 samples and EVA recorded one in 3,274. These counts cover presentation requests only.

The shared benchmark places scheduled probes around Bevy's surface configuration, swapchain image acquisition, view target preparation, 2D depth texture preparation and render systems. The surface column covers size changes only. These CPU wall times can include waits and neighboring work. They do not isolate driver calls or GPU execution. Percentiles are independent. Disabling MSAA in a separate LCARS trial yielded 44.6 requests/s versus 45.8 with the original settings, so both galleries retain their original sampling.

Tests ran in release mode on an NVIDIA GB10 with Vulkan and Xvfb at 1920 × 1080 with `-fakescreenfps 120`. The GPU had no active physical output. XDamage confirmed window updates in earlier runs, but the server supplied no X Present completion events. A physical 120 Hz display is still needed to verify scanout and check how the shorter queue affects frame pacing.

### Reproduce

Keep the example window focused. The [shared benchmark](../../crates/bbui/examples/support/gallery_window.rs) runs only when the environment variable is set. After three seconds of warmup it measures four seconds at 1120 × 720 and four two-second sweeps to 640 × 960 and back. Each app update selects the current step of a 120 Hz schedule. Slow frames skip intermediate sizes. The example exits automatically after 17 seconds.

```sh
BBUI_RESIZE_MODE=direct BBUI_WINDOW_BENCH=baseline cargo run --locked --release -p bbui_lcars --example console -- --diagnostics
BBUI_RESIZE_MODE=direct BBUI_WINDOW_BENCH=1 cargo run --locked --release -p bbui_lcars --example console -- --diagnostics
BBUI_RESIZE_MODE=direct BBUI_WINDOW_BENCH=uncapped cargo run --locked --release -p bbui_lcars --example console -- --diagnostics
BBUI_RESIZE_MODE=direct BBUI_WINDOW_BENCH=baseline cargo run --locked --release -p bbui --example eva_waveform_gallery
BBUI_RESIZE_MODE=direct BBUI_WINDOW_BENCH=1 cargo run --locked --release -p bbui --example eva_waveform_gallery
```

The benchmark counts intervals after Bevy takes the acquired surface texture for presentation. It reports observed physical pixel widths and size changes. A request can be queued, dropped or composited later. To check physical presentation, use a 120 Hz output and correlate these runs with compositor or display presentation timestamps. With synchronized presentation, use missed refreshes to distinguish dropped frames from small scheduling variations around 8.33 ms.

## Native border drags

Both galleries support an optional Linux resize increment. On X11, a cooperating window manager snaps the window to the requested grid **before** Bevy sees new dimensions. The galleries continue drawing at the actual window size. A 48-pixel step can change the initial size and makes resizing visibly coarser. Leave the variable unset for ordinary pixel-level dragging. Window managers can ignore the hint.

```sh
BBUI_RESIZE_STEP=48 cargo run --locked --release -p bbui_lcars --example console -- --diagnostics
BBUI_RESIZE_STEP=48 cargo run --locked --release -p bbui --example eva_waveform_gallery
```

The shared example code accepts 2–64 physical pixels and keeps the event loop active when a drag temporarily takes focus. It restores the prior unfocused update mode after 150 ms without a resize event. The hint applies during normal use and `BBUI_WINDOW_BENCH=drag`. The scripted in-app sweep above deliberately keeps its original size sequence.

### Measuring the tradeoff

The [native driver](../../scripts/benchmark_window_drag.py) runs Openbox in a private 1920 × 1440 Xvfb session and uses XTest to drag the lower right window border. Four two-second sweeps move 480 pixels left and 240 down, then back, sampling the pointer at 120 Hz. This runs independently of the Bevy update loop. A native resize can invalidate a surface while Bevy is still acquiring it. On the direct path on the GB10, unconstrained drags repeatedly produced Vulkan outdated-surface retries and nearly the whole eight seconds passed without a presentation request.

| Gallery | Step | Size changes | Skipped attempts | Requests/s | p95 gap (ms) | Max gap (ms) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| LCARS | Free | 270 | 271 | 0.6 | 7978.03 | 7978.03 |
| LCARS | 40 px | 144 | 0 | 137.0 | 27.51 | 32.88 |
| LCARS | 48 px | 120 | 0 | 174.9 | 19.17 | 34.91 |
| EVA | Free | 287 | 287 | 1.0 | 7978.50 | 7978.50 |
| EVA | 40 px | 144 | 0 | 255.6 | 17.55 | 29.26 |
| EVA | 48 px | 120 | 0 | 247.8 | 15.87 | 34.52 |

Each row is one historical eight-second direct rendering run. Size changes count Bevy's extracted size-change flags, a proxy for resize-driven surface reconfiguration. Driver retries can add swapchain recreations. Skipped attempts are render passes without a presentation request. Request rates divide by the whole phase and gaps include both phase edges, even if presentation stalls. The window can redraw several times at one size. **The 8.33 ms target still fails during a size change.** Xvfb does not measure physical scanout.

From the repository root with Xvfb, Openbox, xprop, xwininfo, libX11, libXtst and a Vulkan GPU available, run the following. Use the default Openbox theme for the expected border geometry.

```sh
cargo build --release --locked -p bbui_lcars -p bbui --example console --example eva_waveform_gallery
python3 -B scripts/benchmark_window_drag.py lcars
python3 -B scripts/benchmark_window_drag.py eva
BBUI_RESIZE_MODE=direct python3 -B scripts/benchmark_window_drag.py lcars
BBUI_RESIZE_STEP=48 python3 -B scripts/benchmark_window_drag.py lcars
python3 -B scripts/benchmark_window_drag.py eva
BBUI_RESIZE_MODE=direct python3 -B scripts/benchmark_window_drag.py lcars
BBUI_RESIZE_STEP=48 python3 -B scripts/benchmark_window_drag.py eva
```
