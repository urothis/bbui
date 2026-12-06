# Assistant conversations

BBUI provides conversation presentation and typed interaction. The host keeps canonical thread state, persistence, model calls, tool execution, upload services, and generated UI permissions. The included showcase uses deterministic local events and in-memory state.

## Data flow

1. The host creates a `ConversationSnapshot` with stable `ThreadId`, `MessageId`, `PartId`, and optional `RunId` values.
2. The host pushes ordered `ConversationUpdate` values into `ConversationInbox`. Each update carries a sequence number for its thread. A gap or queue overflow requests a fresh snapshot.
3. Before layout, drain the inbox into `ConversationView`. When its revision changes, call `ConversationMount::sync` to reconcile changed message subtrees. A new or removed message reconciles the transcript structure.
4. Feed `WidgetEvent`s from the mounted tree through `ConversationView::route_event`. Dispatch resulting `ConversationAction`s to the host, then publish the host's resulting updates.

The snapshot can be serialized with `to_json` and restored with `from_json`. The host chooses where and when to store it. A thread switch is a snapshot replacement; late events for the old thread are ignored.

## Conversation presentation

The thread uses a centered reading column. User turns appear as compact right-aligned bubbles; assistant turns stay on the page background with a small identity marker. Tool approval is a distinct card inside the assistant turn. The composer remains centered below the scrollable transcript, with one shared surface for text and actions. Running replies expose Stop; completed assistant replies expose Copy and Retry. BBUI's host-owned data model follows the ordered-parts approach in [assistant-ui's message model](https://www.assistant-ui.com/docs/concepts/messages), while the layout and state-specific controls follow its [Thread](https://www.assistant-ui.com/elements/thread) and [Composer](https://www.assistant-ui.com/elements/composer) patterns.

## Message parts

Messages carry ordered text, reasoning, code, math, Mermaid, tool, source, attachment, and generated-control parts. Text uses Markdown paragraph, heading, list, and fenced-code presentation. Completed math and Mermaid parts produce cached SVG and RGBA images using the same Rust renderers on native and WASM targets. Invalid source remains readable as source text. SVG generation is limited to 64 KiB of source and a 1024 × 768 raster; one view registers at most 16 rich images. Call `RichMediaCache::clear` when unmounting a view to release its image assets.

Interactive generated parts name a host-approved catalog key and carry a typed action, choice, toggle, or text value. Unapproved keys render an unavailable-content label. Voice controls are visible but disabled; microphone capture and playback are outside this PR.

## Showcase

Desktop:

```sh
cargo run -p bbui --example assistant_showcase
```

Browser (requires `wasm32-unknown-unknown`, `wasm-bindgen`, and a WebGPU browser):

```sh
bash scripts/build_assistant_web.sh
python3 -m http.server 3000 --directory web/assistant_showcase
```

Open `http://localhost:3000`. The example uses the same deterministic event stream on both targets and requires no API key or network service.

The [mock conversation animation](visuals/animations/assistant-conversation.webp) captures a four-second scripted exchange through the offscreen renderer. Regenerate its 240 samples and WebP with:

```sh
BBUI_ASSISTANT_MOCK_CAPTURE_DIR=/tmp/bbui-assistant-mock-frames cargo test -p bbui --example assistant_showcase capture_mock_conversation -- --ignored
python3 scripts/encode_assistant_animation.py /tmp/bbui-assistant-mock-frames docs/visuals/animations/assistant-conversation.webp
```
