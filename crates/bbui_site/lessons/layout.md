Put Add, Reset and the count in a row. Switch to a column and notice which direction the gap follows.

```bbui-example
layout
```

## Share the remaining width

Set both shares to 1. Increase the gap and watch both panels give up the same amount of space.

```bbui-example
split
```

## Switch direction at a breakpoint

Move the breakpoint past the measured width to stack the tracks.

```bbui-example
stack
```

## Group related controls

Use a row for actions that belong together and a column for successive steps. Add padding inside the group and a gap between children.

```bbui-source
WidgetNode::row([add, reset, count])
    .with_gap(12.)
    .with_padding(UiEdges::all(16.))
```

```bbui-detail
Choose a width|Use Px for a fixed dimension and Fill for a share of remaining space. Put a flexible label before a fixed action to push the action to the edge.
```
