Drag the divider to resize panes. Switch tabs or drag a tab into another pane to rearrange the workspace.

```bbui-example
workspace
```

## Choose the active view

Change the initial tab and compare different selection styles.

```bbui-example
tabs
```

## Set starting pane proportions

Size the two regions with weights, then compare the result with dragging the divider above.

```bbui-example
split
```

## Start with a tab group

Give each pane a permanent ID and register its content separately. A group remembers which pane is active.

```bbui-source
let group = TabGroup::new("editor", vec!["scene".into(), "layers".into()]);
let layout = WorkspaceLayout::new(DockNode::Tabs(group));
```

Drag a tab toward the edge of the other pane. Watch the highlighted drop target before releasing it.

```bbui-detail
Save a layout|Persist the layout and register the same pane IDs when restoring. Keep the content of each editor in application state.
```
