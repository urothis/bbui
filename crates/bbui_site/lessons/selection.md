Try a switch, a checkbox and a pair of tabs. Choose the one that matches the decision.

```bbui-example
selection
```

## Make one choice

Choose a quality setting. Change the starting selection or disable the group.

```bbui-example
radio
```

## Keep several choices

Type to filter targets. Compare selecting one item with keeping multiple selections.

```bbui-example
combo
```

## Pick the right control

A switch changes a setting immediately. A checkbox records an independent choice. Tabs pick one view from a small set.

```bbui-source
let tabs = ChoiceTabs::new(["List", "Grid"], 0);
WidgetNode::choice_tabs(tabs)
```

```bbui-detail
Initial selection|The index starts at zero. Edit View to start on Grid and Variant to compare the same behavior with different styling.
```
