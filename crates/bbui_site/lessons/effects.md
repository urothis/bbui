Edit the text and adjust how fast its gradient moves. Compare it with a still gradient.

```bbui-example
effects
```

## Tune the underlying type

Compare the same phrase at different weights and letter spacing before adding color.

```bbui-example
typography
```

## Plan the gradient

Choose a midpoint and sample a short palette for a stepped or blended effect.

```bbui-example
swatches
```

## Apply a gradient

Attach the effect to a label so the same text layout determines the shape of the letters.

```bbui-source
let effect = UiTextEffects::gradient(colors).with_cycle(3.);
WidgetNode::label("Chromatic").with_text_effects(effect)
```

```bbui-detail
Readability|Use a still color for long paragraphs. Reserve animated gradients for short labels.
```
