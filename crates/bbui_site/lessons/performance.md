Scroll the list and compare the visible window with the 10,000 records in memory. Resize it to change the number of rows needed.

```bbui-example
performance
```

## Compare fixed row heights

Increase the number of rows while keeping the viewport small. Try reversing the same records.

```bbui-example
records
```

## Reflow visible contents

Change the width at which a row becomes a column. A reflow can change the height estimate for a virtual list.

```bbui-example
stack
```

## Render a window of rows

Give the list an estimated height, a key for each item and a function that builds one row.

```bbui-source
let list = VirtualList::items(0..10000, 46.).with_key(|i| *i);
list.view(|i| WidgetNode::label(format!("Entry {i}")))
```

```bbui-detail
Reading the numbers|Frame time includes the browser, rendering and other work. Mounted rows can include overscan and a focused row outside the viewport.
```
