# Shared widget defaults

These captures compare the site at `c128d20` with the shared widget changes in PR #59. Both builds render a single BBUI canvas in Chromium. The desktop comparisons crop the same region of a 1400 × 880 window. The mobile comparison shows the full 390 × 844 viewport.

[Watch the interaction and resize tour](visuals/site/defaults/tour.webp) · [320-pixel window](visuals/site/defaults/width-320.png)

## Typography and sizing

[Button comparison](visuals/site/defaults/buttons-comparison.png)

- Ordinary declarative buttons and single-line labels use intrinsic sizes. Buttons use a measurement-only caption, so keyboard editing stays with text fields. Explicit dimensions still win. Apps relying on the old 160 × 24 fallback for uniform buttons should specify their preferred size.
- Labels using centered or property roles use the line height for vertical centering. Prose remains top aligned.
- Hyperlinks use the caption font and zero inset. The outline preserves the complete title until paint fits it into the available width.

## Responsive layout

![Assistant before and after at 390 pixels](visuals/site/defaults/mobile-comparison.png)

- Use `WidgetNode::action_row` to wrap actions in source order. The website hero and Assistant message actions use this layout. The composer still chooses shorter labels at narrow sizes.
- Small Assistant panes reclaim desktop gutters and omit the avatar under 400 logical pixels of reading width. The transcript remains scrollable independently of the composer.
- `CodeBlock::responsive()` and Markdown code fences wrap syntax runs in the parent content area. The explicit-width preview API still supports precomputed line breaks. Markdown takes a width hint for tables, media and the automatic line-number gutter. Rebuild when those hints change.

## Interaction

- Keyboard modifiers follow event order. A complete Ctrl+C sequence within one update is covered by the plugin integration test.
- The browser bridge waits for the clipboard promise. The native bridge checks the platform result. Copy changes temporarily to Copied or Retry. Hosts providing their own clipboard bridge should handle `ClipboardRequest::CopyCode`.
- A vertical drag in a scroll pane cancels the tap and routes pixel deltas through the existing wheel hierarchy. Controls that own wheel input keep their gestures. AppShell supplies the page-key target when nothing has focus. Focused controls retain priority.

## Theme inheritance

![Light Assistant comparison](visuals/site/defaults/assistant-comparison.png)

[Markdown comparison](visuals/site/defaults/markdown-comparison.png)

Code blocks use the scoped surface, foreground and syntax tokens. Explicit palettes remain available through `with_palette` and `with_code_palette`. The public palette fields are now optional. Navigation and search use `ShellPalette::from(&theme)`. The site sets its colors at the theme scope. Assistant and Markdown share that scope.

## Reproducing the checks

Follow the [site setup](site.md) and run the commands below with Chromium and Pillow installed.

```sh
NODE_PATH="$PWD/target/browser/node_modules" node scripts/test_site.cjs --defaults
python3 scripts/defaults_tour.py
```

The browser exercises clicks, copy, theme switching and a sequence of widths from 1400 to 320 pixels. The comparison checks six reference screenshots. To approve new references after review and encode the animation, run `python3 scripts/defaults_tour.py --update`. The tour uses browser frames with longer pauses on key states. The touch test injects Bevy events. Narrow desktop windows do not establish behavior on physical phones.
