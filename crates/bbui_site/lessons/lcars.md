Run a scan and reset the readout. Adjust the rail and turn sizes to see how the elbow joins the controls.

```bbui-example
lcars
```

## Scope the console

Build rails, elbows and actions from the same theme. Use normal widget keys to handle the commands.

```rust
theme.pill_button("SCAN", theme.palette.upper).with_key("scan")
```

```bbui-detail
Typography|Register LcarsPlugin alongside BbuiPlugin for the bundled console typefaces.
```
