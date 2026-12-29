Drag the slider to preview opacity. Use the stepper to choose a whole number of columns.

```bbui-example
sliders
```

## Set a range

Drag either end of the band. Change the step to snap both thumbs to larger increments.

```bbui-example
interval
```

## Move in whole steps

Try the same step size with a compact control. Set a limit and step up to it.

```bbui-example
quantity
```

## Choose a useful step

A range has an initial value, lower limit, upper limit and step. A step of 0.01 changes opacity by one percentage point.

```bbui-source
WidgetNode::slider_range("Opacity", 0.65, 0., 1., 0.01)
```

```bbui-detail
Preview and commit|Use NumericChanging to preview changes. Record one undo operation when NumericCommitted arrives. Restore the previous value on NumericCancelled.
```
