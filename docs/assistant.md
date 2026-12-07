# Assistant conversations

BBUI provides conversation presentation and typed interaction. The host keeps canonical thread state, persistence, model calls, tool execution, upload services, and generated UI permissions. The included showcase uses deterministic local events and in-memory state.

## Data flow

1. The host creates a `ConversationSnapshot` with stable `ThreadId`, `MessageId`, `PartId`, and optional `RunId` values.
2. The host pushes ordered `ConversationUpdate` values into `ConversationInbox`. Each update carries a sequence number for its thread. `AppendText` also carries the active `RunId`; chunks for stopped or replaced runs are consumed without changing the reply. A gap or queue overflow requests a fresh snapshot.
3. Before layout, drain the inbox into `ConversationView`. When its revision changes, call `ConversationMount::sync` to reconcile changed message subtrees. A new or removed message reconciles the transcript structure.
4. Feed `WidgetEvent`s from the mounted tree through `ConversationView::route_event`, passing the same `GeneratedCatalog` used for rendering. Dispatch resulting `ConversationAction`s to the host, then publish the host's resulting updates. `JumpToLatest` can call `ConversationMount::scroll_to_latest` directly.

The snapshot can be serialized with `to_json` and restored with `from_json`. Restored snapshots are checked for unique message and part IDs and parent ordering; `ConversationView::try_new` validates snapshots built in memory. The host chooses where and when to store them. A thread switch is a snapshot replacement; late events for the old thread are ignored.

## Conversation presentation

The thread uses a centered reading column. User turns appear as compact right-aligned bubbles; one assistant response pane holds the assistant identity, ordered content sections, and turn actions. Answer text, diagram, math, reasoning summary, tool approval, source, and generated control each have a distinct section inside that response. The tool card supplies its own inner surface. `AssistantAppearance` supplies reusable surface styles for the user bubble, assistant pane, sections, tool, and composer; call `ConversationView::set_appearance` to choose theme tokens, colors, borders, and corner radii. A host-provided reasoning summary stays visible while its optional details start collapsed. The empty composer starts in the center, then follows the theme's slow ease-in-out motion (280 ms by default) into its bottom dock on the first send; reduced motion snaps it into place. The composer has one shared surface for text and actions. Enter submits the composer and Shift+Enter inserts a newline. Running replies expose Stop; completed assistant replies expose Copy and Retry. User turns can be edited inline. Retry creates a sibling reply; a response selector appears when sibling replies exist. The Latest control returns to the bottom, and long histories initially mount the newest 100 visible messages with a Load earlier control. BBUI's host-owned data model follows the ordered-parts approach in [assistant-ui's message model](https://www.assistant-ui.com/docs/concepts/messages), while the layout and state-specific controls follow its [Thread](https://www.assistant-ui.com/elements/thread) and [Composer](https://www.assistant-ui.com/elements/composer) patterns.

## Message parts

Messages carry ordered text, reasoning, code, math, Mermaid, tool, source, attachment, and generated-control parts. Completed text presents Markdown paragraphs, headings, lists, inline emphasis and code, actionable links, tables, and fenced code. Link activation returns `OpenLink` for the host to open or copy. `AppendText` applies only to streaming text, reasoning, and code, and requires the matching run ID; rich-media source changes use atomic `UpsertPart` updates.

Math and Mermaid use the same Rust SVG and raster renderers on native and WASM targets. A new native source is rendered on a worker thread, then the next reconciliation registers its image; source text remains readable while the render is pending. Browser hosts render off the UI update path and publish a `RichMediaCache::render_source` result with `insert_prepared`, then call `ConversationMount::sync`. The deterministic showcase prepares its fixed images before its first UI frame. Media appearance follows light or dark theme changes. Registered images remain available while mounted and are released after their widgets unmount. The cache retains at most 16 unregistered renders; there is no 16-image lifetime ceiling. SVG source is limited to 64 KiB and raster output to 1024 × 768. Call `RichMediaCache::clear` when unmounting a view.

A streaming assistant message with no visible content shows a small animated thinking indicator. The indicator is replaced as soon as the host sends a nonempty summary, answer, tool, or other visible part; reduced-motion mode leaves its dots static. For a streaming thinking summary, create a `PartContent::ReasoningSummary` part in the assistant message with `ReasoningStatus::Thinking`, an empty `summary`, and optional empty `detail`. Send sequenced `AppendReasoningSummary` updates with the message, part, and run IDs. `AppendReasoningDetail` can stream host-approved explanatory details separately; these remain collapsed until the user opens them. Hidden detail updates do not trigger widget reconciliation. Finish with `SetReasoningStatus` before the answer text or the message completes. The summary stays visible in every state. Updates for a different or finished run are ignored while their sequence numbers are consumed, so late asynchronous events do not force snapshot recovery. The host can replace the thread with a snapshot after a sequence gap. The deterministic showcase streams the summary before its answer. This API carries a user-facing summary; BBUI does not infer or expose a model's private reasoning trace.

Interactive generated parts name host-approved catalog keys. `PartContent::GeneratedTree` composes a typed panel or column with rows, columns, labels, actions, choices, toggles, and text fields. Hosts can register a `GeneratedComponent` implementation under a catalog key to validate JSON props, render a native BBUI widget around generated children, and map its events to JSON action values. This lets a host admit its own widget types without extending BBUI's built-in node enum for each one. Every node has a stable ID and its own catalog key. The catalog validates the full tree before rendering or routing child actions: it enforces approved kinds, unique IDs, a depth of at most eight, at most 64 nodes, and bounded text, options, and custom JSON payloads. Unapproved trees render an unavailable-content label. `ConversationAction::GeneratedNode` carries the message, part, child node ID, and proposed value back to the host; the host publishes an `UpsertPart` update with its canonical tree. The original single-control `PartContent::Generated` remains available. Incoming tree data cannot construct arbitrary widgets; only registered host code can do so. The showcase uses a generated panel containing choice and switch controls plus a host-registered BBUI tag. The native tool card retains typed execution and approval status; generated trees can compose other host-approved UI inside the same response.

`RequestAttachment` asks the host to stage files with `set_composer_attachments`; Send includes their IDs. `OpenSource` returns a citation URL for the host to open or copy. The offline showcase stages a sample text attachment and copies citation URLs. `set_voice_state` drives unavailable, idle, listening, transcribing, playback, and error visuals; `Voice` actions tell the host which dictation, read-aloud, or playback command was requested. The showcase leaves voice unavailable, and microphone capture and playback are outside this PR.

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

Open `http://localhost:3000`. The build script also writes a gzip-compressed WASM file that the browser page decompresses before initialization. The showcase starts with an empty thread and its composer centered in the conversation area. After the first Send action, the transcript takes the available space and the same composer docks at the bottom. The example uses the same deterministic event stream on both targets and requires no API key or network service. Sending another prompt or retrying starts a new local stream.

The [mock conversation animation](visuals/animations/assistant-conversation.webp) captures a four-second scripted exchange through the offscreen renderer. The prompt is typed by the capture script; Send and Approve pass through the mounted widgets' event route. Regenerate its 240 samples and WebP with:

```sh
BBUI_ASSISTANT_MOCK_CAPTURE_DIR=/tmp/bbui-assistant-mock-frames cargo test -p bbui --example assistant_showcase capture_mock_conversation -- --ignored
python3 scripts/encode_assistant_animation.py /tmp/bbui-assistant-mock-frames docs/visuals/animations/assistant-conversation.webp
```
