Move the two nodes. Disconnect them in the editor and drag from the output socket to the matching input.

```bbui-example
node-graph
```

## Connect compatible sockets

Create nodes with typed inputs and outputs. Link their IDs and socket indices. The host decides how to evaluate the graph.

```rust
graph.create_link(source, 0, target, 0)?;
```

```bbui-detail
Saving|Persist the graph model with stable node IDs. Rebuild the editor from that model when the project opens.
```
