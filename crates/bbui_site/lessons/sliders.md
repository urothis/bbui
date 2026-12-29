Drag the slider to preview opacity. Use the stepper to choose a whole number of columns.

```bbui-example
sliders
```

## Choose a useful step

A range has an initial value, lower limit, upper limit and step. A step of 0.01 changes opacity by one percentage point.

```rust
WidgetNode::slider_range("Opacity", 0.65, 0., 1., 0.01)
```

```bbui-detail
Preview and commit|Use NumericChanging to preview changes. Record one undo operation when NumericCommitted arrives. Restore the previous value on NumericCancelled.
```
