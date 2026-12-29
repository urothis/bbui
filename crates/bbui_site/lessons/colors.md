Move the gradient stop, then adjust the wheel. Turn on Match wheel to start both controls with the same color.

```bbui-example
colors
```

## Separate position and color

A stop combines a position from zero to one with red, green, blue and alpha channels. Add a midpoint to change the transition.

```rust
let mut ramp = ColorRamp::default();
ramp.add_stop(0.5, Rgba(0.16, 0.75, 0.69, 1.));
WidgetNode::color_ramp("Gradient", ramp)
```

```bbui-detail
Interpolation|Constant creates hard bands. Linear blends at a steady rate. Smooth eases into each stop.
```
