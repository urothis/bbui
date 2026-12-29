Drag the midpoint. Switch interpolation to compare a step, a straight line and a smooth transition.

```bbui-example
curves
```

## Read the output

Scrub the time value through two interior points. Change interpolation and watch the sampled bar.

```bbui-example
sample
```

## Interpolate colors

Use the same interpolation choices between colors. Reduce the step count to expose the transitions.

```bbui-example
swatches
```

## Map time to a value

The horizontal coordinate is the input. The vertical coordinate is the output. Halfway through this example the value reaches 0.65.

```bbui-source
let mut curve = CurveEditor::default();
curve.add_point(0.5, 0.65);
WidgetNode::curve_editor("Envelope", curve)
```

```bbui-detail
Inspect the shape|Pan and zoom affect the view. Moving a point changes the function itself.
```
