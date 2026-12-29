Focus the slider. Use arrows to adjust it, then press G twice to toggle the step size.

```bbui-example
shortcuts
```

## Bind a single stroke

Focus the action and press its letter. Change the key and try the old binding again.

```bbui-example
keycap
```

## Keep typing local

Type letters into the filter. Use arrows and Enter to pick a result without firing the focused action above.

```bbui-example
combo
```

## Scope a shortcut

Bind a sequence to a context on the control that owns it. A short timeout prevents the first key from waiting indefinitely.

```bbui-source
let g = Stroke::plain(UiKeyCode::Character('g'));
KeyContext::new("opacity").bind([g, g], "step")
```

```bbui-detail
Resolve conflicts|Keep single-letter shortcuts away from text fields so typing continues to insert text.
```
