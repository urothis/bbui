# Performance and benchmarks

BBUI uses a central dirty journal to avoid rebuilding settled UI. The Criterion suite measures cold setup, idle updates, a single changed entity, layout propagation, renderer synchronization, text/media work, and input at several scene sizes. It also records relevant allocations. The suite measures CPU behavior; GPU readback tests validate rendered pixels, and the render stress example exercises GPU synchronization.

```sh
cargo bench -p bbui --bench performance --locked
cargo run -p bbui_render --example render_sync_bench --release --locked
cargo run -p bbui_widgets --example canvas_stress --release --locked
```

Criterion writes its HTML report to `target/criterion/report/index.html`. Compare the same benchmark on the same machine and toolchain; inspect confidence intervals and allocation counts, not a single elapsed-time sample. The most important regression checks are idle and `change_one`/`one_changed`: an unrelated control should not cause whole-tree work. The [invalidation contract](invalidation.md) explains the expected update scope.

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

The Eva gallery throughput test runs a release build on this machine's NVIDIA GB10 Vulkan adapter. It advances a host clock at 120 Hz for 120 offscreen frames, then waits for one final GPU readback. The elapsed figure includes BBUI and Bevy updates, render submission, and completion of queued GPU work; it excludes window presentation and media encoding. Run `WGPU_BACKEND=vulkan BBUI_EVA_BENCH_FRAMES=120 cargo test -p bbui --release --example eva_connectors_gallery measure_gallery_frame_throughput --locked -- --ignored --nocapture` and replace the example name for another gallery. A sequential 22-gallery sweep with the final flat-cap shader produced:

| Gallery | Display items | UI nodes | Offscreen ms/frame | Equivalent frames/s |
| --- | ---: | ---: | ---: | ---: |
| Connectors | 1,499 | 638 | 7.185 | 139.2 |
| Sync Block | 1,239 | 315 | 6.239 | 160.3 |
| Alert Flash | 247 | 334 | 6.216 | 160.9 |
| Chart | 1,169 | 547 | 6.167 | 162.1 |
| Signal | 947 | 288 | 5.843 | 171.2 |
| System Map | 791 | 255 | 5.464 | 183.0 |
| Telemetry | 506 | 619 | 3.303 | 302.7 |
| Logic Flow | 479 | 330 | 3.258 | 306.9 |
| Cards | 82 | 85 | 2.423 | 412.7 |
| Alert Flash Takeover | 88 | 89 | 2.219 | 450.6 |
| Core Controls | 414 | 568 | 2.025 | 493.8 |
| Catalog | 207 | 275 | 1.966 | 508.6 |
| Gauges | 821 | 376 | 1.925 | 519.6 |
| Readouts | 89 | 195 | 1.611 | 620.9 |
| Hex Field | 122 | 128 | 1.547 | 646.6 |
| Waveform | 279 | 138 | 1.496 | 668.4 |
| Emergency Takeover | 78 | 328 | 1.178 | 848.8 |
| Modal | 37 | 123 | 0.993 | 1006.6 |
| Disclosures | 106 | 130 | 0.924 | 1081.7 |
| Overlay | 117 | 180 | 0.894 | 1118.6 |
| Badges | 59 | 118 | 0.890 | 1124.0 |
| Foundation | 66 | 133 | 0.810 | 1233.8 |

Before batching, the same Connectors workload measured 30.991 ms/frame with 1,509 UI nodes, and System Map measured 13.630 ms/frame with 803 UI nodes. All 22 final-shader 120-frame results are below the 8.33 ms average frame budget; Connectors is the slowest at 7.185 ms/frame. Three isolated 240-frame Connectors repeats measured 5.099, 6.100, and 6.091 ms/frame (164–196 frames/s). An isolated 240-frame System Map run measured 2.933 ms/frame. These are throughput comparisons under offscreen load, not presented monitor refresh measurements.

After extending solid System Map tubes beneath the Kubernetes and fleet node slabs and keeping failed channels on the same centerline, an isolated 120-frame run on the same NVIDIA GB10 measured **4.662 ms/frame** with 791 display items and 255 UI nodes. The earlier 5.464 ms/frame row came from the sequential gallery sweep, so these runs are not a controlled before/after comparison. The endpoint change adds no display items or UI nodes.

The Waveform row above captured four moving panels and two stationary reference panels. After giving all six panels the same host clock, an isolated 240-frame run on the NVIDIA GB10 measured **2.266 ms/frame** with 279 display items and 138 UI nodes. This newer measurement uses a longer isolated run, so it is not a like-for-like replacement for the sequential sweep row.

Functional performance gates are the workspace tests and GPU readbacks:

```sh
cargo test -p bbui --test gpu_readback --locked
cargo test -p bbui --test node_graph_gpu_readback --locked
cargo test --workspace --all-targets --locked
```

See [visual captures](visuals/README.md) when a rendering optimization changes layout, clipping, text, or animation timing.

The retained System Map paint split keeps node slabs, labels, and channels cached while packet markers move. A 20-sample release full-plugin benchmark of one animated 200-node map among four with semantic nodes measured **226.61 µs** per packet update, versus **1.0600 ms** in the prior run. The status-change target measured **845.35 µs** after the split, versus **877.42 µs** before in a separate run. These CPU app-update measurements exclude GPU presentation.
