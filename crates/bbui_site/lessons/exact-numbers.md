Try the value just above 2 to the power of 53. Increase the offset by one and watch the last digit.

```bbui-example
exact-numbers
```

## Keep integer precision

Use an exact field for identifiers and counters. Preserve the signed or unsigned value when you save it.

```rust
WidgetNode::exact_i64("Integer", (1_i64 << 53) + 1)
```

```bbui-detail
Why precision matters|A floating point projection cannot distinguish every adjacent integer at this scale. Read the typed value for storage.
```
