# Document and list benchmarks

The full application benchmark compares against `317111b`. The earlier widget measurements below compare against `7f050b9`. The benchmark uses the existing `WidgetNode::document` and `VirtualList::items(...).with_key(...).view(...)` paths. Neither requires a performance flag.

## Full application updates compared with `317111b`

The `document_pipeline` example runs `BbuiPlugin` with Bevy font shaping, layout, an editable field, 100,000 Markdown words plus an open tail paragraph, and CPU display-list generation. It checks that the shaped tail and field reflect the edits, that the tail has height, and that the field produced paint commands. Both builds produced 1,005 paint items. The headless run excludes GPU submission.

| Development build, milliseconds | Before | After |
| --- | ---: | ---: |
| Idle | 1.57 | 1.76 |
| Append five bytes | 7.09 | 7.71 |
| Route a text input event | 5.36 | 6.48 |
| Slowest append observed | 169.50 | 171.85 |

These are medians of five process medians, with 15 updates per workload and the same harness copied to both revisions. We alternated builds on Linux AArch64 using CPUs 5–9. Compilation and browser tests were also running. The after timings were higher across all three workloads, with overlapping ranges between runs. The slowest append on both builds exceeded a 60 Hz frame budget by a wide margin.

A second run pinned to CPU 8 also showed higher medians across three processes per build. Idle went from 1.57 to 1.65 ms, append from 7.20 to 8.00 ms and input from 5.74 to 6.72 ms.

The Chrome `--anchors` tour measured a median of 37.5 ms after the changes and 37 ms before, from key dispatch through two animation frames. This is a browser scheduling measurement over eight actions. The tour also checks the clipboard after each action, including invalidation after replacement. Use a GPU profiler for presentation latency.

```sh
cargo run --locked -p bbui --example document_pipeline
NODE_PATH="$PWD/target/browser/node_modules" node scripts/test_site.cjs --anchors
```

## Chrome with release WASM

| Workload | Before | After |
| --- | ---: | ---: |
| Mount 100,000 Markdown words | 101.7 ms | 107.9 ms |
| Append five bytes and update | 9.6 ms | 1.4 ms |
| Idle update | 0.4 ms | 0.4 ms |
| Index 100,000 owned rows | 104.9 ms | 6.6 ms |
| Mount list viewport | 6.0 ms | 6.2 ms |
| Jump to a distant row | 1.0 ms | 1.0 ms |

Cold document mounts now build restart metadata and source anchors. In this sample the extra 6.2 ms on initial mount was smaller than the 8.2 ms saved on one median append. Small differences near clock resolution should be treated as noise.

## Native Linux, development profile

| Workload | Before | After |
| --- | ---: | ---: |
| Mount 100,000 Markdown words | 123.14 ms | 128.12 ms |
| Append five bytes and update | 45.28 ms | 13.91 ms |
| Allocations per append | 58,612 | 2,647 |
| Bytes allocated per append | 12,985,045 | 1,027,351 |
| Idle update | 4.32 ms | 4.31 ms |
| Index 10 million owned rows | 95.92 s | 4.20 s |
| Bytes retained by owned list construction | 5,958,286,488 | 330,248,168 |
| Mount list viewport | 15.02 ms | 14.68 ms |
| Jump to a distant row | 10.68 ms | 9.58 ms |

For this set of keys, owned list construction retained 94.5% fewer bytes. Appending to the document allocated 92.1% fewer bytes. The cost of the first document mount rose by about 4% in this development build.

## What changed

- A live Markdown view records parser-confirmed boundaries with block positions, link ordinals and heading IDs. A stream resumes from a safe boundary. A simple edit to an isolated paragraph can update just that paragraph. Structural changes can require parsing the remaining suffix. Documents with possible reference definitions fall back to a full parse to resolve earlier references. An unbroken paragraph or open fence can still require parsing the entire block.
- Documents track the earliest affected byte over 32 revisions and share immutable suffix snapshots. A reader that falls behind refreshes from byte zero. A position-ordered tree shifts unaffected suffixes lazily. Anchors in the affected Unicode run still need individual updates. Mounted editors receive exact edits independently of this 32-revision cache.
- Owned records live in a persistent sequence. The key and height index combines consecutive canonical decimal keys into ranges. Measurements and edits split ranges. Arbitrary IDs still require a per-key index, and all owned records still occupy memory.
- For a stable external index, `VirtualList::indexed` requests records on demand. A synchronous reader must also serve offscreen selections. Use `VirtualList::paged` for asynchronous loading with a bounded cache. The 10-million-row indexed constructor requested zero records and allocated 5,608 native bytes. That excludes application data, subsequent measurements and viewport rendering.

## Method

The harness runs a Bevy app with WidgetPlugin, a fixed 600 × 480 list viewport and 24-pixel estimated rows. It measures widget construction, parsing and ECS updates. It excludes font shaping, GPU submission, page downloads and browser startup. Correctness tests separately check that an untouched sibling retains its layout change tick, that streaming output matches fresh parses and that selection survives page eviction and remounting.

The document contains 1,000 paragraphs of 100 words each. Each process performs one warm-up update after mounting, seven appends and five idle updates. The first append starts a new paragraph. List jumps target successive eighths of the collection, with an assertion that the target entered the viewport. Owned records use consecutive `usize` keys. Do not extrapolate their compression to random IDs.

Measurements were taken on Linux AArch64 with Chrome 159. The WASM comparison alternated build order in five rounds with a fresh page per sample. Values are medians of five mounts, 35 appends, 25 idle updates and 35 jumps per build. The native document comparison used the same sampling counts on CPUs 5–9. The native 10-million-row index and list mount were each measured once per build, with seven jumps. Native allocation counts come from stats_alloc. Retained bytes are allocated bytes less freed bytes within the measured interval, excluding allocator overhead. These timings are observations on one machine. Regression tests check work bounds and behavior instead of imposing machine-specific timing thresholds.

## Reproduce

Run the current build from the repository root. The native benchmark needs enough memory for 10 million owned records. The old implementation retained about 6 GB.

```sh
cargo run --locked -p bbui_widgets --example document_scale
cargo build --release --locked -p bbui_widgets --example document_scale --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir target/scale-after target/wasm32-unknown-unknown/release/examples/document_scale.wasm
NODE_PATH="$PWD/target/browser/node_modules" node scripts/benchmark_documents.cjs target/scale-after
```

Use the wasm-bindgen version from Cargo.lock and the Playwright setup in [the site guide](site.md). Set CHROME_BIN if Chrome is installed outside /usr/bin/google-chrome. To compare with the baseline, check out `7f050b9` in a separate directory, copy the benchmark example and the widget crate's Cargo.toml there, and remove the example's final indexed-only section while retaining the closing brace. Build it with the same commands. Pass both wasm-bindgen output directories to the script in baseline-first order. Each line of output contains one page's measurements in milliseconds.
