# BBUI in the browser

[Watch the browser tour](visuals/site/tour.webp) · [Getting started](visuals/site/guide.png) · [Mobile layout](visuals/site/mobile.png)

![BBUI overview in Chrome](visuals/site/home.png)

The site is a Bevy app. BBUI draws the entire viewport, including navigation, search, the page outline, code blocks and examples. The HTML host sizes and focuses one canvas, forwards browser search shortcuts and starts the generated JavaScript bindings. One gzip-compressed WASM module contains the Rust app, documentation and examples. All lesson visuals are live BBUI examples.

The homepage player generates six seconds of surf in the browser after you press Play. The Web Audio source and the BBUI waveform shader share an amplitude envelope. Volume, smoothing and effects update playback. The adjacent Rust snippet shows how to construct the controls. Use **BBUI playground** to share the settings or restore defaults.

The theme selector switches the entire website between Midnight and Daylight. The browser remembers this choice across visits. On wide screens the player and code share a fixed, centered divider. Narrow screens stack the code below the player.

## Motion defaults

BBUI reads slider, switch, selector and code transition timings from `Theme::motion`. Scalar and range sliders update their values immediately and ease the painted position. Attach `bbui::widgets::sliders::SliderTween(Duration::ZERO)` to a slider to snap its thumb. Scrollbars always follow the pointer directly.

`CodeBlock` fades changes to retained syntax rows on its own. Copy and selection use the latest source throughout the transition. The website marks interactive previews with `.playground(8.)` to reveal a themed border on hover or descendant focus. The homepage uses `.featured_playground(13.)` to keep it visible. The browser's reduced-motion preference snaps transitions and keeps the border static.

## Run locally

Use Rust 1.99 or newer and a WebGPU browser. From the repository root, run

```sh
rustup target add wasm32-unknown-unknown
scripts/build_site.sh
python3 -m http.server 8166 --bind 127.0.0.1 --directory web/site
```

Open [the overview](http://127.0.0.1:8166/#/) or [the layout example](http://127.0.0.1:8166/#/layout). The build installs the matching wasm-bindgen CLI under target/site-tools if needed. Linux x86-64 and Arm64 hosts also fetch and verify Binaryen 130 as needed. Elsewhere, install that version of wasm-opt on PATH. Install libdeflate-tools to match the Pages compression settings. Standard gzip is the fallback. See [release measurements](site-performance.md).

## GitHub Pages

[BBUI documentation and examples](https://urothis.github.io/bbui/) are published by the [Pages workflow](https://github.com/urothis/bbui/actions/workflows/site.yml). Each push to `main` builds the release site, runs the Chrome interaction tests under the `/bbui/` project path, then deploys the tested `web/site` directory. Pull requests and tags run the checks without publishing. A failed build or test leaves the previous site live.

To republish, select **Run workflow** on `main`. Keep the Pages source set to **GitHub Actions** and the `github-pages` environment restricted to `main`. Use hash routes such as [the ornament example](https://urothis.github.io/bbui/#/ornament) so direct links work on the static host.

## Explore

Use Ctrl or Cmd with K or F to search page titles and Markdown content. Up and Down change the selection. Enter opens the selected match. Escape dismisses search. Heading links use fragments such as `#/widgets/read-edits`. Back and Forward restore routes. Page Up and Page Down scroll the document. The theme is saved in browser storage when available.

The outline appears above 1140 logical pixels on documentation pages. Below 800 pixels the Menu button opens navigation. Growth and EVA motion respect the browser's reduced-motion setting at launch. The terminal replays local output and the assistant responds locally.

Select **Edit · N properties** under a preview to change its settings. Use sliders for numbers, type into text fields and tap a choice to cycle through variants. The preview and the copyable Rust fragment change together. **Defaults** restores all settings in that example and **Done** collapses the controls. Open multiple editors to compare their results. Each editor keeps its own settings until reload. Search the component gallery by category, lesson, example heading or property to jump directly to an editor. Ordinary code listings stay read-only. The world-space example shows the interactive surface in 2D. Run the native example to see mesh projection.

## Add a page or example

Register a path, title and Markdown source in [catalog.rs](../crates/bbui_site/src/catalog.rs). Use the `lesson!` macro to embed a file from `crates/bbui_site/lessons`. Start with a task, show the result and leave implementation details in a `bbui-detail` fence. Use `bbui-program` for the complete counter. Run it with `cargo run -p bbui_site --example counter`. Use a working widget for each illustration. The build rejects embedded screenshots. The reader parses the active page, builds a BBUI tree and derives the outline from headings. Give each lesson at least three distinct examples. Introduce each follow-up with a level-two heading and a short task. The gallery uses those headings as search terms. Put a longer Rust listing in a `bbui-source` fence to make it expandable.

Reuse an existing example ID or add a recipe in [recipes.rs](../crates/bbui_site/src/playground/recipes.rs). Keep its controls, Rust fragment and preview together. For examples that need application state or special rendering, see [examples.rs](../crates/bbui_site/src/examples.rs). Run `python3 scripts/check_site_snippets.py` to compile the generated snippets with default, boundary and choice values. Include a fence like this one.

```bbui-example
buttons
```

Use unique widget keys on a page. Keep the browser bridge in browser.rs. The [shared Markdown renderer](documents.md) also powers completed Assistant messages. Images without a host resolver appear as links. Click a link to follow it or drag to select across it. The same gesture works in completed Assistant messages. Browser text selection and screen reader access to individual paragraphs remain limited on the canvas. Copy buttons use the browser clipboard and require permission.

## Browser checks

Keep the local server running and use a Chrome installation with WebGPU. Override CHROME_BIN for a different executable or SITE_URL for a different overview URL.

```sh
npm install --prefix target/browser playwright-core@1.66.1
NODE_PATH="$PWD/target/browser/node_modules" node scripts/test_site.cjs
NODE_PATH="$PWD/target/browser/node_modules" node scripts/test_site.cjs --playground
```

Use Edit to change a live preview. Wide layouts keep the preview and Rust snippet together as you scroll through properties. Share includes edited text in the URL fragment. Reset restores the example defaults.

Run `node scripts/test_site.cjs --phone` and `node scripts/test_site.cjs --desktop` with the same NODE_PATH to check the first viewport of each route. Inspect the PNGs in `target/site-visuals`. The tests compare coarse regions of article content to tolerate minor rendering differences. Append `--update` to each command after reviewing intentional changes and commit the updated JSON baselines.

The test checks the canvas, module request count, every catalog route, navigation history, clipboard, keyboard search, theme and narrow menu. Supplying `--capture` also writes screenshots to docs/visuals/site and tour frames to target/site-frames. These are Chromium captures. A narrow desktop viewport does not establish performance or touch behavior on a phone.


## Shared widget tour

[Watch the recording](visuals/site/documents.webp) · [Markdown](visuals/site/markdown.png) · [Assistant](visuals/site/assistant.png) · [Selection](visuals/site/selection.png) · [Search](visuals/site/document-search.png) · [Mobile](visuals/site/document-mobile.png) · [Drawer](visuals/site/drawer.png)

With the server running, use the browser test's `--documents` option to exercise the embedded example, follow links between Markdown and the Assistant, copy a code sample, drag-select text, search with the keyboard and open mobile navigation. It writes screenshots and a frame sequence under target/document-frames. To rebuild the animated WebP, pass the printed frame count to the encoder with Pillow installed.

```sh
NODE_PATH="$PWD/target/browser/node_modules" node scripts/test_site.cjs --documents
python3 scripts/document_tour.py FRAME_COUNT
```

[Shared widget defaults, screenshot comparisons and resize tour](defaults-audit.md)

## Application primitives

Open `#/foundations` to try the [meter and virtual list](visuals/site/foundations.png). Press F8 to toggle the [inspector](visuals/site/inspector.png), F7 to page through computed styles, F9 to pin or release a target and F10 to move to its parent.

With the server running, exercise the meter, pinning, parent traversal, overlay cleanup and scrolling with the following command.

```sh
NODE_PATH="$PWD/target/browser/node_modules" node scripts/test_site.cjs --foundations
```

## Live layout tour

[Watch the live layout recording](visuals/site/live-layout.webp). Open `#/live-layout` to compare viewport and font units, drag a selection across styled paragraphs and try a timed two-key shortcut.

With the server running, capture the browser interactions and encode the frames using Pillow.

```sh
NODE_PATH="$PWD/target/browser/node_modules" node scripts/test_site.cjs --live-layout
python3 scripts/live_layout_tour.py
```

## Link selection tour

[Watch link clicks and text selection](visuals/site/link-selection.webp). Both the documentation and Assistant use the same rich text gesture. Press and release on a link to follow it. Drag from, into or across a link to select its text. Tab and Enter work with the link's keyboard target.

```sh
NODE_PATH="$PWD/target/browser/node_modules" node scripts/test_site.cjs --links
python3 scripts/live_layout_tour.py --links
```

## Document interactions

[Watch the browser tour](visuals/site/interactions.webp) or inspect the [document selection](visuals/site/selection-blocks.png), [Assistant selection](visuals/site/selection-assistant.png) and [pinned diagnostics](visuals/site/diagnostics.png). The tour reads back the clipboard after each gesture, including after the selection anchor scrolls offscreen.

```sh
NODE_PATH="$PWD/target/browser/node_modules" node scripts/test_site.cjs --interactions
python3 scripts/live_layout_tour.py --interactions
```

### Shared defaults audit

| Area | BBUI owns | Host owns |
| --- | --- | --- |
| Documents | Each Markdown render groups its shaped blocks for selection. Copy preserves code line breaks and skips gutters, buttons and nested documents. | The site resolves routes and embeds. Assistant supplies completed messages and handles their actions. |
| Text interaction | BBUI tracks the selection per window, interprets pointer gestures and updates the cursor. The normal view supports cross-block dragging. | Use the same view for pointer and keyboard selection. Display raw markup with a plain document. |
| Layout | WidgetNode::toolbar centers the controls and measures their height. The site, Assistant composer and code headers use it. | Hosts choose spacing and theme. Example cards use available space to align their actions without a breakpoint-specific height. |
| Virtual lists | WidgetPlugin measures rows, updates scroll position and retains focused editors. Clipped editors do not receive ordinary keystrokes. | Declare stable keys for changing order. Invalidate estimates when unseen content changes height. |
| Diagnostics | The inspector uses the style cascade to identify winning declarations and tracks up to eight recent invalidations for the inspected node and global changes. | Enable the inspector plugin in development. The counters describe CPU layout and display-list work. |

## Continuous selection

[Watch the recording](visuals/site/continuous.webp) or inspect the [three-message selection](visuals/site/selection-messages.png) and [virtual list](visuals/site/selection-rows.png).

The Assistant transcript is one selection scope. Drag between user and Assistant messages in either direction. Copy includes the selected body text, links and code. Message actions, the composer and independently embedded lists stay outside the range.

One selection model per window owns both endpoints. Text buffers display the selection and supply glyph positions. BBUI checks component change summaries before rebuilding its list of text leaves. For editable content, store a `TextDocument` with the record. Cloning its handle shares text, style runs and anchors. Each mounted label has its own selection and layout. The Assistant keeps streaming parts in documents keyed by part ID. The website moves a selected document offscreen, edits it and brings it back.

```rust
let body = TextDocument::new("Ready    Ready");
let row = WidgetNode::document(&body);
body.apply_edits(&[TextEdit::new(TextRange::new(0, 0), "Ready    ")])?;
```

Mount the same handle again to recover its anchors. A different document is a different identity, even when the bytes match. BBUI creates documents for string labels automatically. A rebuilt string label can reattach when the row key, leaf and text are unchanged. A removed endpoint clears the range.

Use `TextDocument::create_anchor(byte, bias)` and `resolve_anchor` to track a position. At the insertion point, `AnchorBias::Before` stays before the new text and `After` moves past it. Pass sequential `TextEdit` values to `apply_edits`. Each UTF-8 byte range addresses the result of the preceding edit and must lie on grapheme boundaries. Invalid batches leave the document unchanged. Replacing all existing text invalidates anchors even when the new bytes are identical.

Use `TextDocument::styled` for explicit runs, or `RichText::to_document` for a styled paragraph. Insertions inherit the next run at a boundary and the last run at the end. Links belong to the document and BBUI derives keyboard targets from their spans. Keep a shared handle and call `apply_edits` or `append`. Use `TextDocument::markdown` with `WidgetNode::document(&doc)` to preserve source anchors through formatting changes. [Watch the offscreen edit](visuals/site/anchors.webp).

Drag to an edge to scroll, or Shift-click a distant label. Arrow keys move the active endpoint and Shift extends the range. Ctrl or Command with Left and Right moves by word. Home and End move to visual line edges. Add Ctrl or Command to jump to the first or last text in the scope. Escape collapses the selection. Unmounted rows use logical text positions until layout becomes available.

### Streaming and editing

Keep one `TextDocument::markdown` handle per live source and mount it with `WidgetNode::document(&doc)` or `Markdown::from_document(&doc).view(width)`. Call `append` or `apply_edits` on the handle. BBUI reuses the unchanged prefix and maps selection through edits. A resolved reference definition can affect earlier links, so reference syntax can trigger a full parse. Calling `render` directly with a custom embed callback produces a snapshot.

For low-level editor integration, mount `doc.bind_editor()` with the desired layout components. Use `TextDocument::editor_state(world, entity)` and `TextDocument::select(world, entity, anchor, caret)` for per-view selection. Widget fields create the binding automatically. Each mounted editor has independent selection, IME preedit and undo history. `apply_edits` and `append` transform those positions as external changes arrive. An overlapping edit cancels composition and drops conflicting history. `set_text` starts a new document revision with a fresh editor state and invalidates the old anchors.

Assistant text parts own their Markdown source. Use `PartContent::Text(message.into())` for an owned string or a string literal. The serialized value is still a string. Cloning the conversation takes an independent snapshot.

### Virtual row identity and text

Keep a `VirtualList<T>` in application state. Declare identity once on `VirtualList::items(...).with_key(...)`. Each key must be stable and unique after conversion to a string. The list owns the records and supplies the row wrapper's widget key, so the builder only renders content. A key on a child widget stays local to its row.

Construct the collection once. Initial indexing reads each record once. Call `insert`, `remove`, `move_row` or `replace` to change it. WidgetPlugin automatically reconciles the visible children and preserves the surrounding widget properties. Keep one handle per scroll viewport. A move takes a source index and a final index. Invalid indices and duplicate edits return false or None without changing the list. Duplicate keys at construction panic.

The key index locates records without rendering. Consecutive canonical decimal keys share a range until measurements or structural changes split it. A randomized tree tracks ranks and heights in expected logarithmic time per edit or position lookup. The list preserves focus, selection, measurements and the first visible record through moves. Bottom-following takes priority when already at the end. Mounted frames share unchanged data with the next view.

`view` retains a repeatable Fn renderer with Send + Sync + 'static bounds. It builds descriptions for copied rows without mounting any entities. Use `view` for document-backed rows so BBUI can resolve an unmounted document by identity. Capture owned data or an Arc and keep the renderer free of side effects. BBUI derives selectable content from the same description used for display.

```rust
let records = [(42_u64, String::from("Ready")), (7, String::from("Queued"))];
let mut list = VirtualList::items(records, 32.).with_key(|record| record.0);
list.move_row(0, 1);
assert_eq!(list.position("42"), Some(1));
let rows = list.view(|record| WidgetNode::label(record.1.clone()));
```

For a fixed external index, `VirtualList::indexed` takes a count, height estimate and synchronous reader returning an Arc. BBUI calls the reader for visible rows and requested offscreen content. A page cache must resolve those requests, including previously evicted pages. Keep edited document handles stable across eviction. Call `invalidate()` when page contents change. Use owned records with `with_key` for reordering.

```rust
let rows = VirtualList::indexed(10_000_000, 24., std::sync::Arc::new);
let view = rows.view(|index| WidgetNode::label(index.to_string()));
```

For asynchronous data, `VirtualList::paged` takes the same count and height estimate, a page size and a loader. The loader returns a future that resolves to one record per requested index in order, including the shorter final page. Handle network errors inside the loader, for example by returning error rows. BBUI reserves estimated space, coalesces concurrent requests, caches recently used pages and discards stale completions after `invalidate()`.

```rust
let rows = VirtualList::paged(10_000_000, 24., 128, |range| async move {
    range.map(|i| format!("Row {i}")).collect::<Vec<_>>()
});
let view = rows.view(|label| WidgetNode::label(label.clone()));
```

List offsets and prefix sums use double precision. The layout engine receives coordinates relative to the current window. To jump to a record, call `scroll_to(index)`. Copying a virtual selection runs in chunks, pauses at missing pages and writes to the clipboard once the range is complete. A new virtual copy replaces the pending job.

Document anchors and Markdown checkpoints share a position index. An edit shifts unaffected suffixes together and resolves anchors around the edit individually. Single edits validate in place and batches validate against a temporary preview. Copy work scales with the selected range. Browser accessibility and native browser Find still see a canvas. The browser-selection CI job runs the anchor, keyboard, continuous selection, document interaction and link tours using Chrome with SwiftShader.

```sh
NODE_PATH="$PWD/target/browser/node_modules" node scripts/test_site.cjs --keyboard
NODE_PATH="$PWD/target/browser/node_modules" node scripts/test_site.cjs --continuous
python3 scripts/live_layout_tour.py --continuous
NODE_PATH="$PWD/target/browser/node_modules" node scripts/test_site.cjs --anchors
python3 scripts/live_layout_tour.py --anchors
```
