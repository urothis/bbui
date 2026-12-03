# Widgets and application state

`WidgetNode` describes controls and layout; `WidgetTree::spawn(world, parent)` mounts them as Bevy entities. `bbui!` is the equivalent Rust declaration macro. The [controls example](../crates/bbui/examples/controls.rs) shows both mount and event handling; the [properties editor](visuals/examples/properties_editor.png) combines the same controls into a full editor.

## Read edits

BBUI owns transient interaction state: focus, text caret, popup state, drag capture, and local undo. Read `WidgetEventQueue` after `UiSystems::Widgets` to update your application model. Events include activation, value changes, committed edits, selection, and operation failures. Use `WidgetActionQueue` when the application needs to drive an existing control through its normal validation and history path. Avoid rebuilding the whole tree for a single value edit.

## Update a declared tree

Give siblings stable, unique keys with `.with_key("object-name")`. Reconcile a replacement declaration with `new_tree.reconcile(world, root_entity)`. Unchanged keyed nodes retain their entities and live widget state even when siblings move. Changed declarations intentionally replace that control's declared value and configuration. New nodes mount; removed nodes cancel active interactions and despawn. Duplicate sibling keys reject the update before any entity changes.

```rust
let tree = WidgetTree::new(WidgetNode::column([
    WidgetNode::text_field("Name", "Cube").with_key("name"),
    WidgetNode::button("Apply").with_key("apply"),
]));
let root = tree.spawn(world, Some(layout_root))?;
// Later, after constructing a new WidgetTree:
new_tree.reconcile(world, root)?;
```

The root must still be a mounted declarative node. For responsive sizing, use `UiLayoutNode`, `UiLength::Fill`, and the grid/flex/scroll constructors; see [layout gallery](visuals/examples/layout_gallery.png). Use [keyframe motion](motion.md) for animated properties and [theme tokens](theme.md) for color and spacing.

## Editing families

Number fields support expression input, precision scrubbing, snapping, units, and shared undo. Menus include fuzzy search and pie selection. Collections and tables virtualize visible rows. Canvas and node editors preserve model IDs through edits. File operations are external filesystem changes; ask for explicit confirmation before destructive actions in your host UI. `FileBrowser::confine_to(root)` restricts navigation and transfer destinations to a canonical subtree. The [file-browser example](../crates/bbui/examples/file_browser.rs) creates a disposable temp folder, confines itself there, confirms deletion, and removes the folder on normal exit.

## Small indicators

Tags label a category or status; badges show a dot, icon, or count; keyboard hints show shortcuts. They are display-only nodes and do not enter the keyboard focus order. Use `IndicatorTone` for theme-aware colors or `.color(Rgba(...))` for a custom color. Tags can be filled or outlined. A zero count hides its badge, and higher counts use `99+` by default (change this with `.max_count`). `Mod` in a keyboard hint renders as Command on macOS and Control elsewhere.

```rust
let status = WidgetNode::tag(Tag::new("Ready").tone(IndicatorTone::Success));
let count = WidgetNode::badge(Badge::count(128).max_count(99));
let shortcut = WidgetNode::keyboard_hint(KeyboardHint::new("Mod+Shift+P"));
```

The [indicator example](../crates/bbui/examples/indicators.rs) displays the tones, outline variant, custom color, badge forms, and shortcut hints together.

Use `WidgetNode::with_visual_effects` to add an animated gradient border or edge glow to any of the three indicators. The existing `border_phase_binding` and `edge_glow_phase_binding` animate the effect on the indicator entity. Set the border radius to match the indicator shape: tags follow the theme corner radius, badges use half their height, and keyboard hints use a small radius.

Add `.with_fill_gradient(colors)` to `Tag`, `Badge`, or `KeyboardHint` to shade their rounded fill with theme tokens or custom colors. Animate the fill with `indicator_fill_phase_binding()` on the same entity. An empty or one-color palette falls back to the widget's solid fill. Disabled indicators also use their solid disabled appearance. The [two-second clip](visuals/animations/indicators-gradient.webp) shows border, glow, and fill palettes completing a full cycle at 60 fps.

```rust
let tag = WidgetNode::tag(Tag::new("Processing").with_fill_gradient([
    Rgba(0.28, 0.68, 1.0, 1.0),
    Rgba(0.66, 0.42, 1.0, 1.0),
    Rgba(1.0, 0.37, 0.7, 1.0),
    Rgba(0.27, 0.91, 0.88, 1.0),
]));
// Bind a MotionClip to the mounted tag entity with indicator_fill_phase_binding().
```
