# Live layout

Resize the window to change the first bar. The other two follow the local and root font sizes.

```bbui-example
live-layout
```

## Reactive lengths

Use logical viewport percentages, local font multiples and root font multiples directly in layout. Changing a root viewport or computed font invalidates dependent geometry.

```rust
WidgetNode::column([])
    .with_width(UiUnits::vw(36.))
    .with_height(UiUnits::em(2.))
```

## Text selection

RichText and Markdown support continuous selection across rendered blocks. Drag or use Shift and the arrow keys, then copy. Click a link to follow it or drag across it to select its visible text. Use a plain document to display the original markup.

## Chord timing

ChordTimeout defaults to one second between consecutive strokes. Set the resource for application-wide timing or use with_timeout for one context. Duration::MAX disables expiry. Escape cancels a pending sequence.

```rust
use std::time::Duration;
app.insert_resource(ChordTimeout(Duration::from_secs(2)));
let g = Stroke::plain(UiKeyCode::Character('g'));
let context = KeyContext::new("live-layout")
    .with_timeout(Duration::from_millis(1200))
    .bind([g, g], "scale");
```
