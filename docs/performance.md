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

The opt-in display text gallery has five animated labels, including an outline-only label and a wrapped label. Its release-mode offscreen benchmark on this machine's Vulkan llvmpipe software adapter averaged **8.709 ms per settled frame** over 600 frames, with no mask rebuilds or render-entry updates. The 120-frame animation capture averaged 8.649 ms per app update, with a 10.660 ms slowest sample. The five cold masks took about 7.1 ms of aggregate CPU time and uploaded 0.89 MiB; recoloring a label hit the shared mask cache without another build. These timings include the entire Bevy app update and software renderer; they do not predict a particular discrete GPU's frame time. Reproduce the focused measurement with:

The signed-distance mask is computed once on the CPU when glyph layout changes. The mask preserves fractional glyph positions, and its glow distances use an exact Euclidean transform. The GPU material samples original glyph coverage for the outline rather than expanding a thresholded pixel grid. Color cycling, fill, outline, and glow stay in the shader; no per-frame CPU mask, shape, upload, or paint work occurs for a settled label.

```sh
cargo test -p bbui --example text_effects --release benchmark_text_effects_idle --locked -- --ignored --nocapture
```

Functional performance gates are the workspace tests and GPU readbacks:

```sh
cargo test -p bbui --test gpu_readback --locked
cargo test -p bbui --test node_graph_gpu_readback --locked
cargo test --workspace --all-targets --locked
```

See [visual captures](visuals/README.md) when a rendering optimization changes layout, clipping, text, or animation timing.
