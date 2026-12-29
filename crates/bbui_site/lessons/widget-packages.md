Click the custom meter or focus it and press Enter. Its drawing and input behavior live together in a Rust element.

```bbui-example
widget-packages
```

## Build an element

Implement measure for its preferred size, event for input and paint for the drawing primitives. Then place it in a normal widget tree.

```rust
WidgetNode::element(Signal(12)).with_key("meter")
```

```bbui-detail
When to make a package|When several apps need the same behavior, move the element and its tests into a crate. Register shared systems in a plugin.
```
