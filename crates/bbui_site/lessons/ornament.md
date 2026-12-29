Pick a design and replay its growth. Keep the seed fixed while you compare palettes and branching.

```bbui-example
ornament
```

## Keep the design reproducible

The seed controls the arrangement. Change hue or stroke to restyle it without changing the layout.

```rust
let art = Ornament { seed: 42, density: 6., ..default() };
```

```bbui-detail
Inspect generation|Use Stage in the editor to step through seeds, cells, branches and placement.
```
