Select a row and expand the scene tree. Use a table to compare records and a tree to explore parent and child relationships.

```bbui-example
collections
```

## Scroll and select rows

Select a record and reverse the list. Adjust the viewport separately from the row height.

```bbui-example
records
```

## Narrow a small collection

Type a target name and choose several items from the filtered list.

```bbui-example
combo
```

## Give rows stable IDs

Keep the same ID when a row moves. A column describes how a cell is displayed. The record supplies its value.

```bbui-source
let row = TableRow {
    id: 42,
    cells: vec!["Ocean".into(), "02".into()],
};
```

```bbui-detail
Scale up|For a large list, build only the rows near the viewport. Try the Virtualization lesson to watch the mounted count.
```
