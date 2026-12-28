# Application primitives

## Custom elements and virtual lists

Click the meter to advance it. Scroll through 10,000 variable-height entries. BBUI mounts the visible range, a small margin and the focused row. Press F7 to page through styles, F8 to inspect a widget, F9 to pin or release it, and F10 to move to its parent.

```bbui-example
foundations
```

## Stable selections

Double-click the middle “Ready” in the Renderer row. Use the shortcuts below to insert a copy, move the row or delete the first copy. Replacing the entire line clears the selection.

```bbui-example
selection-identity
```

Declare identity once with VirtualList::items(records, 60.).with_key(|r| r.id). Move rows with move_row(from, to). Use edit_label for a mounted plain label and TextBuffer::apply_edits for a buffer. Each edit addresses the UTF-8 bytes left by the previous edit.

## Styles and layout

Spacing steps are four logical pixels. Combine theme tokens with state overrides. The compact layout uses the available content width.

```rust
WidgetNode::row(children)
    .surface().p(3).gap(2).rounded_lg()
    .compact_below(480., UiLayoutMode::Column)
```

Use absolute insets for badges outside normal flow. Give artwork one definite axis and an aspect ratio. UiUnits::vw, vh, em and rem stay relative until layout. See [Live layout](live-layout.md) for an interactive example.

## Paragraphs and actions

RichText shapes mixed fonts together. For lower-level labels, UiTextRuns uses cumulative UTF-8 byte ends. A wrapped link has one keyboard target across its lines.

Attach a KeyContext to a subtree. The nearest matching context wins. Read UiActions after input each frame.

```rust
KeyContext::new("editor").bind([
    Stroke::control(UiKeyCode::Character('k')),
    Stroke::control(UiKeyCode::Character('c')),
], "comment")
```

## Mounting a large list

Keep VirtualList in application state. Mount its view with a stable key and a bounded height. After layout, call sync with the list entity and rebuild when it returns true. Invalidate measurements after changing row content or typography.

```rust
let list = VirtualList::new(10_000, 44.).overscan(150.);
list.view(|i| WidgetNode::label(format!("Row {i}")))
    .with_key("rows").with_height(UiLength::Px(285.))
```

## Painting your own element

Implement Element with measure and paint. Optionally refine the drawing bounds in layout and handle routed events in event. Register the type once with app.register_element and mount it with WidgetNode::element. Add bbui::UiInspectorPlugin to enable the diagnostic overlay.

## Reading the inspector

F7 cycles through computed properties and their winning declarations. Pin a node with F9 and scroll. Recent invalidations show the domain, whether the change affected this node or the whole UI, and the source location that marked it dirty. Layout and paint counts measure CPU work. They do not measure GPU time.
