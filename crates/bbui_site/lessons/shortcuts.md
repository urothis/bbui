Focus the slider. Use arrows to adjust it, then press G twice to toggle the step size.

```bbui-example
shortcuts
```

## Scope a shortcut

Bind a sequence to a context on the control that owns it. A short timeout prevents the first key from waiting indefinitely.

```rust
let g = Stroke::plain(UiKeyCode::Character('g'));
KeyContext::new("opacity").bind([g, g], "step")
```

```bbui-detail
Resolve conflicts|Keep single-letter shortcuts away from text fields so typing continues to insert text.
```
