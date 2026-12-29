Change the progress value. Watch which parts of this small panel need a new appearance.

```bbui-example
invalidation
```

## Change geometry

Adjust the gap and the shares. Unlike a fill change, this moves the neighboring panel.

```bbui-example
split
```

## Change a label

Compare short and long labels and watch the status move when the action changes.

```bbui-example
action
```

## Change the smallest thing

A new fill amount changes the paint inside a bar. A new height changes where its neighbors belong. Compare both edits.

```bbui-source
WidgetNode::progress(0.48).with_height(UiLength::Px(20.))
```

```bbui-detail
Keep identity stable|A stable key helps reconciliation match the existing node. Replacing the whole root discards useful state.
```
