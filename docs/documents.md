# Markdown

Use **Markdown** to display formatted text, links and interactive examples. The [Assistant](assistant.md) uses the same renderer for completed messages.

## Live example

This control is part of the document. Try changing the value, then copy the Rust snippet.

```bbui-example
buttons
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

## Custom blocks

Markdown::render accepts a closure for fenced blocks, images and math. Return a widget for a recognized embed or None to use the default. Only register trusted examples. An image resolver can return WidgetNode::image with a registered asset ID. Unresolved images appear as links.

```rust
let document = Markdown::new(source).render(width, |embed| match embed {
    Embed::Fence { language: "demo", .. } => Some(WidgetNode::button("Run")),
    _ => None,
});
```

## Media

Use resolve_document_media with a RichMediaCache to replace math and Mermaid fallbacks with registered images. Native hosts poll the cache and rebuild when ready. Web hosts can supply prepared entries. The renderer never fetches remote images.

## Navigation

Pass the document headings to DocumentOutline and enable heading anchors on Markdown. Give each document its own namespace when mounting more than one in a tree. The host handles scroll and routing.

## Application layouts

Run the [document reader](../crates/bbui/examples/document_reader.rs) with `cargo run -p bbui --example document_reader`. It combines the document and navigation widgets in a standalone Bevy window. No browser bridge or terminal feature is required.

AppShell takes a header, a navigation view, the main content, an optional inspector and a footer. Its Drawer shows navigation alongside the document at desktop widths. Below its breakpoint the host toggles drawer.open to switch between the two. Card adds a rounded surface around ordinary nodes.

```rust
let palette = ShellPalette::default();
let sidebar = NavigationSidebar::new()
    .section("GUIDE")
    .item("overview", "Overview")
    .item("samples", "Samples");
let shell = AppShell::new(1280., 800.)
    .navigation(sidebar.view("overview", palette));
let width = shell.content_width(false);
let tree = WidgetTree::new(shell.view(WidgetNode::markdown("# Welcome", width)));
```

Use a NavItem with children to group items. Its expanded flag controls disclosure. Each button uses the key the host supplied. The host updates its model on activation and reconciles the tree. A sidebar can also display a badge or icon, use a compact layout and filter the list.

## Outline and search

Markdown::render returns blocks and headings. Insert the blocks into a scroll container. ScrollAnchor::jump aligns a target entity with an inset from the viewport. ScrollAnchor::current reports the last direct child with a matching key prefix above the inset. For unnamespaced headings use `section:`. DocumentOutline uses the active heading ID for its highlight.

SearchResults::find takes a query and entries with a key, title, group and body. It ranks titles first, makes a short excerpt and highlights matching words. Use select to move the cursor, current for activation, and view with a page size to bound the number of mounted results. The site uses Up, Down and Enter with Previous and Next controls for pointer navigation.
