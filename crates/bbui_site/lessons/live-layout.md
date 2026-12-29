# Live layout

Resize the window to change the first bar. The other two follow the local and root font sizes.

```bbui-example
live-layout
```

## Reactive lengths

Use logical viewport percentages, local font multiples and root font multiples directly in layout. Changing a root viewport or computed font invalidates dependent geometry.

```rust
WidgetNode::column([])
    .with_width(UiUnits::vw(36.))
    .with_height(UiUnits::em(2.))
```
