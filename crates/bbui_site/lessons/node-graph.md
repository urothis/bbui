Move the two nodes. Disconnect them in the editor and drag from the output socket to the matching input.

```bbui-example
node-graph
```

## Branch an output

Try sending one typed output to two nodes. Toggle links or drag from the source.

```bbui-example
fanout
```

## Edit a transfer function

Shape a scalar value before it reaches a downstream node. Drag the interior point.

```bbui-example
curves
```

## Connect compatible sockets

Create nodes with typed inputs and outputs. Link their IDs and socket indices. The host decides how to evaluate the graph.

```bbui-source
graph.create_link(source, 0, target, 0)?;
```

```bbui-detail
Saving|Persist the graph model with stable node IDs. Rebuild the editor from that model when the project opens.
```
