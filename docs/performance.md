# Performance and benchmarks

BBUI uses a central dirty journal to avoid rebuilding settled UI. The Criterion suite measures cold setup, idle updates, a single changed entity, layout propagation, renderer synchronization, text/media work, and input at several scene sizes. It also records relevant allocations. The suite measures CPU behavior; GPU readback tests validate rendered pixels, and the render stress example exercises GPU synchronization.

```sh
cargo bench -p bbui --bench performance --locked
cargo run -p bbui_render --example render_sync_bench --release --locked
cargo run -p bbui_widgets --example canvas_stress --release --locked
```

Criterion writes its HTML report to `target/criterion/report/index.html`. Compare the same benchmark on the same machine and toolchain; inspect confidence intervals and allocation counts, not a single elapsed-time sample. The most important regression checks are idle and `change_one`/`one_changed`: an unrelated control should not cause whole-tree work. The [invalidation contract](invalidation.md) explains the expected update scope.

The [document benchmarks](document-scale.md) cover shaping, layout, routed editing, display-list generation, and isolated widget and list updates.

The `assistant/*` cases cover idle inbox drain, batched text deltas, 100 separate streaming-frame reconciliations with an 8 KiB answer and 10,000-message history, message and part replacement, visible-tree construction, and an explicit unique Mermaid render. The separate-frame case exercises the mounted-label append path; the batched case does not stand in for frame time. These are CPU projection and reconciliation benchmarks. They exclude text shaping, layout, paint, GPU image upload, and browser startup; measure those separately before using the results as an end-to-end frame budget.

On this machine, `assistant/100_stream_frames_8k_answer_10k_history` measured 32.24 µs per 100 update-and-reconcile cycles (Criterion `--quick`, optimized build), or about 0.32 µs per cycle for the measured CPU path. The initial mount is outside the timed loop.

The message and part ID indexes keep steady-state replacement cost flat as history grows. On the same machine, `assistant/upsert_part` measured about 51 ns at both 1,000 and 10,000 messages, and `assistant/upsert_message` about 121 ns at both sizes (10 samples, one-second warmup, two-second measurement). These are microbenchmarks of the projection update, not the cost of reconciling or drawing the resulting UI. Snapshot loading and message removal intentionally rebuild the indexes.

For the completed response path, mounting a 5,000-word styled Markdown message measured about 422 µs. The Markdown builder bounds adjacent text chunks instead of creating one widget for every word. The fixed showcase diagram measured about 218 µs to decode from its checked-in PNG, versus about 3.97 ms to render a Mermaid source cold. These Criterion `--quick` measurements exclude paint and GPU upload; the PNG decode occurs during showcase setup, not in its frame update.

The opt-in display text gallery has five animated labels, including an outline-only label and a wrapped label. Its release-mode offscreen benchmark on this machine's Vulkan llvmpipe software adapter averaged **8.709 ms per settled frame** over 600 frames, with no mask rebuilds or render-entry updates. The 120-frame animation capture averaged 8.649 ms per app update, with a 10.660 ms slowest sample. The five cold masks took about 7.1 ms of aggregate CPU time and uploaded 0.89 MiB; recoloring a label hit the shared mask cache without another build. These timings include the entire Bevy app update; they do not predict a particular hardware GPU's frame time.

The signed-distance mask is computed once on the CPU when glyph layout changes. The mask preserves fractional glyph positions, and its glow distances use an exact Euclidean transform. The GPU material samples original glyph coverage for the outline rather than expanding a thresholded pixel grid. Color cycling, fill, outline, and glow stay in the shader; no per-frame CPU mask, shape, upload, or paint work occurs for a settled label.

```sh
cargo test -p bbui --example text_effects --release benchmark_text_effects_idle --locked -- --ignored --nocapture
cargo test -p bbui --example text_effects --release benchmark_text_effect_gpu_variants --locked -- --ignored --nocapture
cargo test -p bbui --example text_effects --release benchmark_text_effect_cold_changes --locked -- --ignored --nocapture
cargo test -p bbui --example assistant_showcase --release benchmark_assistant_frames --locked -- --ignored --nocapture
```

The assistant offscreen benchmark measures `app.update()` for an empty composer, first send and stream, tool section, generated UI, a 120-message history mount, settled history, scrolling, and loading one earlier page. It reports mean, p95, maximum, full layout nodes, cached scroll translations, and renderer entries per phase. The initial history page now mounts 32 messages. In a local release run on Vulkan llvmpipe, the first history mount took about 28 ms and its scroll phase averaged 13.5 ms with a 15.6 ms p95. Loading 32 more messages took about 22 ms; scrolling that expanded page averaged 13.7 ms with a 16.9 ms p95 and translated about 600 cached descendants per update without full layout traversal. Before these changes, the 100-message initial mount took about 40 ms and scrolling averaged 15.2 ms with a 17.7 ms p95 while laying out about 924 nodes per update. These variable timings are a software-adapter baseline, not a hardware GPU or presented-frame guarantee. The text effect GPU benchmark holds the same six labels and geometry across fill, outline, and glow, reporting CPU updates and Bevy's `render/ui/elapsed_gpu` pass timestamp when the adapter supports queries. This is a whole UI-pass timestamp, not an isolated shader invocation or a display-present measurement. The local software adapter measured about 1.7 ms for fill, 2.5 ms for outline, and 1.8 ms for glow per UI pass. The cold workload changes long wrapped text 72 times, resizes it 12 times, and changes UI scale three times; it asserts mask rebuilds and cache eviction while reporting CPU mask time and uploaded bytes.

The Linux GPU CI job runs these benchmarks as invariant checks: mounted assistant sections, GPU readback, stable animated masks, and edit/resize/scale rebuilding must pass. CI does not enforce machine-specific timing thresholds. Compare release measurements on the same adapter and toolchain before treating small differences as regressions.

The Eva Countdown now paints all five beveled digits and both separators through one retained GPU material. On this machine, `eva/countdown_change_one_of_12` measured 28.20 µs per host reading update, compared with 30.03 µs for the previous rounded-bar renderer. `countdown_idle_12` measured 21.36 µs; `countdown_first_paint_12` measured 2.96 ms. These Criterion measurements cover the host/widget update path, not shader execution or presentation. The dark and light telemetry gallery captures validate the material on Vulkan llvmpipe.

The Eva gallery throughput test runs a release build on this machine's NVIDIA GB10 Vulkan adapter. It advances a host clock at 120 Hz for 240 offscreen frames, then waits for one final GPU readback. The elapsed figure includes BBUI and Bevy updates, render submission, and completion of queued GPU work; it excludes window presentation and media encoding. Run `WGPU_BACKEND=vulkan BBUI_EVA_BENCH_FRAMES=240 cargo test -p bbui --release --example eva_connectors_gallery measure_gallery_frame_throughput --locked -- --ignored --nocapture` and replace the example name for another gallery. The final one-pass package sweep produced:

| Gallery | Display items | UI nodes | Offscreen ms/frame | Equivalent frames/s |
| --- | ---: | ---: | ---: | ---: |
| Connectors | 1615 | 640 | 6.234 | 160.4 |
| Sync Block | 1239 | 315 | 6.063 | 164.9 |
| Chart | 1169 | 547 | 5.913 | 169.1 |
| Alert Flash | 283 | 364 | 5.423 | 184.4 |
| Signal | 947 | 288 | 4.845 | 206.4 |
| Telemetry | 506 | 619 | 3.116 | 320.9 |
| Catalog | 204 | 275 | 2.126 | 470.3 |
| Core Controls | 414 | 568 | 1.897 | 527.2 |
| Logic Flow | 486 | 331 | 1.863 | 536.7 |
| Gauges | 821 | 376 | 1.736 | 576.0 |
| Alert Flash Takeover | 88 | 89 | 1.724 | 579.9 |
| Readouts | 89 | 195 | 1.406 | 711.0 |
| System Map | 791 | 255 | 1.221 | 818.9 |
| Waveform | 279 | 138 | 0.877 | 1140.3 |
| Emergency Takeover | 78 | 327 | 0.866 | 1155.3 |
| Overlay | 117 | 180 | 0.852 | 1173.6 |
| Badges | 59 | 118 | 0.844 | 1185.3 |
| Modal | 37 | 123 | 0.827 | 1209.8 |
| Cards | 82 | 85 | 0.773 | 1293.6 |
| Disclosures | 103 | 130 | 0.745 | 1342.2 |
| Hex Field | 122 | 128 | 0.734 | 1362.6 |
| Foundation | 66 | 133 | 0.700 | 1428.9 |

The source-style Topographic Map zone labels initially forced its paint fragment to replace every draw entity during orbit. Retaining unchanged fragment items and moving shaped text through `UiTransform` brought the label-on 240-frame NVIDIA GB10 Vulkan offscreen gallery from repeated 5.3–6.4 ms runs to 2.27–2.30 ms in the settled paired run; label-off runs were 2.16–2.18 ms, with one 3.11 ms warm-up outlier. The gallery exposes `BBUI_EVA_TOPO_HIDE_LABELS=1` for paired reproduction. A renderer entity-lifetime regression checks text motion and static-item reuse. These measurements include app updates and GPU submission, but exclude window presentation and media encoding.

All 22 sustained results are below the 8.33 ms average frame budget; Connectors is slowest at **6.234 ms/frame**. Earlier 120-frame Connectors sweeps of the preceding two-pass code ranged from **7.332 to 8.916 ms/frame**. The pre-migration gallery binary showed the same short-run variation, **7.524–8.894 ms/frame**, with the same 1,615 display items and 640 UI nodes. The one-pass package code removes an extra display-list mutation on material updates. These are offscreen throughput measurements, not presented monitor refresh guarantees.

Functional performance gates are the workspace tests and GPU readbacks:

```sh
cargo test -p bbui --test gpu_readback --locked
cargo test -p bbui --test node_graph_gpu_readback --locked
cargo test --workspace --all-targets --locked
```

See [visual captures](visuals/README.md) when a rendering optimization changes layout, clipping, text, or animation timing.

The retained System Map paint split keeps node slabs, labels, and channels cached while packet markers move. A 20-sample release full-plugin benchmark of one animated 200-node map among four with semantic nodes measured **226.61 µs** per packet update, versus **1.0600 ms** in the prior run. The status-change target measured **845.35 µs** after the split, versus **877.42 µs** before in a separate run. These CPU app-update measurements exclude GPU presentation.

## Eva source completion gate

The final source pass was measured on the same ARM host after compilation stopped. Criterion used 20 samples, a 250 ms warmup, a 750 ms measurement window, and alternating pre-change/current release binaries. Values below are median microseconds per `app.update()`; each pair is adjacent in time.

| Workload | Previous 1 | Final 1 | Previous 2 | Final 2 |
| --- | ---: | ---: | ---: | ---: |
| 48 Signal views, idle | 18.021 | 18.042 | 18.078 | 18.287 |
| One Phase Plot changed among 48 | 23.105 | 23.141 | 22.989 | 23.059 |
| Four Sync Blocks, idle | 28.584 | 28.410 | 28.755 | 29.023 |
| One Sync Block changed among four | 229.77 | 225.11 | 223.77 | 232.33 |

The small idle differences and the opposite-direction Sync Block change pairs do not establish a repeatable regression. The extra label comparisons occur only when an already scheduled Signal paint runs; settled views do not schedule that painter. Building a Dialog with a native editable body measured **2.964 µs**; building an Alert Dialog with an interactive body measured **3.922 µs**. Modal content elevation runs when the tree mounts, not each frame.

The affected final gallery sweep used 240 offscreen frames at a 120 Hz host clock on the NVIDIA GB10 Vulkan adapter. Each result includes app updates, render submission, GPU completion, and one final readback; it excludes window presentation and WebP encoding.

| Gallery | ms/frame | frames/s |
| --- | ---: | ---: |
| Modal | 1.091 | 916.8 |
| Sync Block | 3.017 | 331.4 |
| Signals | 2.816 | 355.1 |
| Topographic Map | 2.386 | 419.0 |
| Overlays | 0.832 | 1202.5 |
| Logic Flow | 1.349 | 741.5 |
| Charts | 4.088 | 244.6 |
| Emergency takeover with GPU grain | 1.136 | 880.1 |

All affected galleries are below the **8.33 ms/frame** 120 Hz offscreen budget. The complete earlier gallery sweep is above; untouched gallery results remain at that checkpoint. These measurements do not promise a presented 120 Hz window on every device.

## Anime-guided Eva views

The film-guided partition widget keeps its five bands and labels in one typed retained view. A 10-sample release Criterion run measured **18.36 µs** for an idle `app.update()` with 12 mounted displays and **27.88 µs** when one of the 12 receives a new host breach fraction. These are CPU update measurements, not GPU presentation times. The separate flat contour analysis preset builds its 128-resolution, 72-level contour mesh in **9.43 ms**; the mesh is built when the scene is mounted or its terrain/contour settings change, not each frame.

On NVIDIA GB10 Vulkan, 240-frame release offscreen runs measured **0.693 ms/frame** for the animated partition gallery (50 display items, 29 UI nodes) and **1.195 ms/frame** for the settled contour analysis view (4 display items, 9 UI nodes). Both include app updates, render submission, queued GPU completion, and one final readback; neither includes window presentation or WebP encoding. The partition WebP has 120 samples over two seconds and 119 changing transitions. Run `cargo bench -p bbui --bench performance -- eva/intrusion` and `cargo bench -p bbui --bench performance -- eva/topography_analysis_contour_build_128` for CPU targets; use the `measure_gallery_frame_throughput` command above with `eva_intrusion_gallery` or `eva_topography_analysis` for offscreen runs.

The other revised galleries were measured with the same 240-frame command after the final media capture:

| Gallery | Offscreen ms/frame | Equivalent frames/s |
| --- | ---: | ---: |
| Protein-wall Hex Field with scanner labels | 0.625 | 1599.1 |
| Neural Signal | 3.037 | 329.3 |
| MAGI/System Map | 1.559 | 641.4 |
| Full-window ALERT | 0.542 | 1846.4 |
| Overlays and fitted Emergency Hex text | 0.739 | 1353.9 |

All seven changed gallery paths are below the **8.33 ms/frame** offscreen budget. These are one-run throughput measurements, not paired regression confidence intervals.
