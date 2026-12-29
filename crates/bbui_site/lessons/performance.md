Scroll the list and compare the visible window with the 10,000 records in memory. Resize it to change the number of rows needed.

```bbui-example
performance
```

## Render a window of rows

Give the list an estimated height, a key for each item and a function that builds one row.

```rust
let list = VirtualList::items(0..10000, 46.).with_key(|i| *i);
list.view(|i| WidgetNode::label(format!("Entry {i}")))
```

```bbui-detail
Reading the numbers|Frame time includes the browser, rendering and other work. Mounted rows can include overscan and a focused row outside the viewport.
```
