Tab between the controls and activate them with Space. Watch the focus readout as you move.

```bbui-example
accessibility
```

## Name the action

A short label works visually. An accessible name can add the context a listener needs.

```rust
WidgetNode::button("Add")
    .with_accessible_name("Add one to the count")
```

```bbui-detail
Test without a pointer|Disable the action and check the tab order. The readout describes the demo controls. Test the finished application with a screen reader too.
```
