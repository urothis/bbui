Drag the midpoint. Switch interpolation to compare a step, a straight line and a smooth transition.

```bbui-example
curves
```

## Map time to a value

The horizontal coordinate is the input. The vertical coordinate is the output. Halfway through this example the value reaches 0.65.

```rust
let mut curve = CurveEditor::default();
curve.add_point(0.5, 0.65);
WidgetNode::curve_editor("Envelope", curve)
```

```bbui-detail
Inspect the shape|Pan and zoom affect the view. Moving a point changes the function itself.
```
