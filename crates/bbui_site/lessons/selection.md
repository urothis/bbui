Try a switch, a checkbox and a pair of tabs. Choose the one that matches the decision.

```bbui-example
selection
```

## Pick the right control

A switch changes a setting immediately. A checkbox records an independent choice. Tabs pick one view from a small set.

```rust
let tabs = ChoiceTabs::new(["List", "Grid"], 0);
WidgetNode::choice_tabs(tabs)
```

```bbui-detail
Initial selection|The index starts at zero. Edit View to start on Grid and Variant to compare the same behavior with different styling.
```
