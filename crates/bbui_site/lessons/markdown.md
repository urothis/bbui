# Markdown

Use **Markdown** to display formatted text, links and interactive examples. The [Assistant](assistant.md) uses the same renderer for completed messages.

## Live example

Edit the status, file name and link in a single line of rich text. Try narrowing the line to see it wrap.

```bbui-example
rich-status
```

```rust
use bbui::prelude::*;

let sample = Markdown::new("Choose **one** option.")
    .with_heading_anchors(true)
    .view(580.);
```

## Inline formatting

Build short messages directly with RichText. Use TextSpan for a custom face, color or size. Emphasis uses the theme's muted color. Hyperlink stores the destination on the activated entity so the host decides how to handle it.

```rust
let status = RichText::new()
    .strong("Saved ")
    .code("scene.ron")
    .link("Open", "scene")
    .view(480.);
```

## Select and copy

Click a link to open it or drag across it to select text. Double-click a word, triple-click a paragraph or Shift-click to extend a selection. Drag to the edge to scroll. Copy across headings, paragraphs and code in one gesture.

```bbui-example
selection-surface
```

## Copy a code block

Edit the language and source. Copy the fragment and compare it with the Rust that creates the block.

```bbui-example
snippet
```
