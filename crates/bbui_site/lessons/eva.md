Change the field mode and cell radius. Pause animation to compare two progress values.

```bbui-example
eva
```

## Build a signal field

Create the field from a scoped theme. Progress controls how far the signal has spread.

```rust
let mut field = EvaHexField::new(theme);
field.mode = HexFieldMode::Spread;
field.progress = 0.42;
field.view()
```

```bbui-detail
Keep labels legible|Short titles leave more space for the field. Try hiding the frame or bands on small panels.
```
