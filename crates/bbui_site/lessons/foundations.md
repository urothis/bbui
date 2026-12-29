# Application primitives

## Custom elements and virtual lists

Click the meter to advance it. Scroll through 10,000 variable-height entries. BBUI mounts the visible range, a small margin and the focused row. Press F7 to page through styles, F8 to inspect a widget, F9 to pin or release it, and F10 to move to its parent.

```bbui-example
foundations
```

## Stable selections

Double-click the middle “Ready” in Renderer. Press V to move it offscreen, I to insert another copy, then V to bring it back. The same word stays selected. Replacing the whole line clears the selection.

```bbui-example
selection-identity
```

Declare row identity once with VirtualList::items(records, 60.).with_key(|r| r.id). Keep a TextDocument with the record and use WidgetNode::document(&record.body) to display it. Edits follow the document across mounts.

## Keep identity with the record

Use the record ID as the key. A position like row two can refer to a different item after sorting. With a stable ID, selection follows the original text when that row moves.

```rust
let entries = VirtualList::items(records, 60.)
    .with_key(|record| record.id);

entries.view(|record| {
    WidgetNode::document(&record.body)
})
```

Try the [virtualization lesson](performance.md) to see how many rows BBUI mounts while you scroll.

## Compare a fixed row model

Set a row height and reverse the order. Each entry keeps its own record ID.

```bbui-example
records
```
