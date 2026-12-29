Change the progress value. Watch which parts of this small panel need a new appearance.

```bbui-example
invalidation
```

## Change the smallest thing

A new fill amount changes the paint inside a bar. A new height changes where its neighbors belong. Compare both edits.

```rust
WidgetNode::progress(0.48).with_height(UiLength::Px(20.))
```

```bbui-detail
Keep identity stable|A stable key helps reconciliation match the existing node. Replacing the whole root discards useful state.
```
