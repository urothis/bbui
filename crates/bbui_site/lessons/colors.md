Move the gradient stop, then adjust the wheel. Turn on Match wheel to start both controls with the same color.

```bbui-example
colors
```

## Sample the ramp

Change the midpoint channels and count the steps. Compare a smooth blend with hard bands.

```bbui-example
swatches
```

## Apply color to text

Reverse the gradient and adjust the letter spacing. Compare a still label with a cycling one.

```bbui-example
effects
```

## Separate position and color

A stop combines a position from zero to one with red, green, blue and alpha channels. Add a midpoint to change the transition.

```bbui-source
let mut ramp = ColorRamp::default();
ramp.add_stop(0.5, Rgba(0.16, 0.75, 0.69, 1.));
WidgetNode::color_ramp("Gradient", ramp)
```

```bbui-detail
Interpolation|Constant creates hard bands. Linear blends at a steady rate. Smooth eases into each stop.
```
