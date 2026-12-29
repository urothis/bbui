Select a row and expand the scene tree. Use a table to compare records and a tree to explore parent and child relationships.

```bbui-example
collections
```

## Give rows stable IDs

Keep the same ID when a row moves. A column describes how a cell is displayed. The record supplies its value.

```rust
let row = TableRow {
    id: 42,
    cells: vec!["Ocean".into(), "02".into()],
};
```

```bbui-detail
Scale up|For a large list, build only the rows near the viewport. Try the Virtualization lesson to watch the mounted count.
```
