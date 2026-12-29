Start a transition and compare how the same distance feels with linear motion, easing and a spring.

```bbui-example
motion
```

## Inspect an easing curve

Scrub time to see the interpolated output. Compare a smooth transition with a discrete step.

```bbui-example
sample
```

## Move the active indicator

Switch between tabs. Turn animation off and compare the same selection.

```bbui-example
tabs
```

## Show progress

Use a determinate bar for a known amount of work. Switch to an indeterminate bar while the total is unknown.

```bbui-source
WidgetNode::progress(0.48)
```

```bbui-detail
Reduced motion|The transition jumps directly to its final position when reduced motion is requested.
```
