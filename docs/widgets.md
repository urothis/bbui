# Widgets and application state

`WidgetNode` describes controls and layout; `WidgetTree::spawn(world, parent)` mounts them as Bevy entities. `bbui!` is the equivalent Rust declaration macro. The [controls example](../crates/bbui/examples/controls.rs) shows both mount and event handling; the [properties editor](visuals/examples/properties_editor.png) combines the same controls into a full editor.

## Read edits

BBUI owns transient interaction state: focus, text caret, popup state, drag capture, and local undo. Read `WidgetEventQueue` after `UiSystems::Widgets` to update your application model. Events include activation, value changes, committed edits, selection, and operation failures. Use `WidgetActionQueue` when the application needs to drive an existing control through its normal validation and history path. Avoid rebuilding the whole tree for a single value edit.

For a search input or any field with hint text inside it, use the existing text
field with a placeholder:

```rust
WidgetNode::text_field_with_placeholder("Search settings", "")
```

The hint is muted, disappears when text is entered, and names the control for
accessibility. `WidgetNode::text_field(label, value)` paints a persistent label
before the editable value; use it when that label is part of the field.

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

## Button captions

`WidgetNode::button("Apply")` centers the label horizontally and vertically. For navigation rows, use `WidgetNode::button("Overview").with_component(ButtonCaptionAlign::Start)` to keep a shared left edge. Both placements fit long captions with an ellipsis while retaining the full button label.

## Display text effects

Apply `UiTextEffects` to a display label to color the shapes of its letters. Fill, outline, and glow may be combined. The four colors can be fixed `Rgba` values or `ThemeColorToken`s. The gradient covers the shaped text block, including wrapped lines, and completes one cycle in `cycle_seconds`. A zero duration or `UiReducedMotion(true)` holds the palette still. This is intended for short display text; editable fields and message body text keep their normal text rendering.

```rust
let effect = UiTextEffects::gradient([blue, violet, pink, cyan])
    .with_outline(1.0)
    .with_glow(6.0, 0.25)
    .with_cycle(2.0);
WidgetNode::wrapped_label("A colorful heading")
    .with_text_effects(effect);

// A hollow outline with the center left transparent:
WidgetNode::label("Outlined heading")
    .with_text_effects(
        UiTextEffects::gradient([blue, violet, pink, cyan])
            .with_fill(false)
            .with_outline(1.5)
    );
```

`UiVisualEffects::with_text` supplies the same effect for an existing declarative node. A host-registered generated component can return a label with `.with_text_effects(...)`; BBUI never accepts arbitrary gradient shader code or unapproved widget types from generated data. Bevy shapes and lays out the text; BBUI caches a glyph mask and GPU material. Color glyphs stay on Bevy's native path. Mask creation runs when text or layout changes, while the palette moves entirely in the shader. Active and recently used masks share a bounded 32 MiB cache. See the [live gallery](visuals/examples/text-effects.png) and [two-second 60 fps cycle](visuals/animations/text-effects.webp). Regenerate them with:

```sh
BBUI_TEXT_EFFECT_CAPTURE_DIR=/tmp/bbui-text-effects-frames cargo test -p bbui --example text_effects capture_text_effects -- --ignored
python3 scripts/encode_assistant_animation.py /tmp/bbui-text-effects-frames docs/visuals/animations/text-effects.webp
```

## Switches, steppers, and sidebars

`WidgetNode::switch(label, checked)` presents the existing checkbox
interaction and value as an accessible switch. Its thumb and track animate with
the theme's standard motion timing and snap when reduced motion is enabled.
`WidgetNode::switch_square(label, checked)` uses the same behavior with a softly
squared track and thumb.

Both switch shapes use the active theme's accent for the on track. Set
`UiStyleProperty::AccentColor` on one switch to recolor that track. The optional
`SwitchOffTrackColor`, `SwitchThumbColor`, `SwitchDisabledTrackColor`, and
`SwitchDisabledThumbColor` properties set its other colors. These properties
accept fixed colors or theme tokens in an inline style or style rule:

```rust
let mut colors = UiInlineStyle::default();
colors.set_color_token(UiStyleProperty::AccentColor, ThemeColorToken::EditorObjectAccent);
colors.set_color_token(UiStyleProperty::SwitchOffTrackColor, ThemeColorToken::MutedText);
colors.set(UiStyleProperty::SwitchThumbColor, UiStyleValue::Color(Rgba(1.0, 1.0, 1.0, 1.0)));
let control = WidgetNode::switch_square("Line numbers", true).with_style(colors);
```

Switch-specific visual modifiers add outlines to the track or thumb and a glow
behind the track. Each effect can use separate off and on colors; omit one side
to fade the effect in or out with the switch animation. Colors can be fixed or
resolved from the active theme. The modifiers follow the chosen switch shape
and leave its layout and hit area unchanged:

```rust
let visuals = SwitchVisuals::default()
    .with_track_outline(SwitchOutline::new(
        SwitchStateColors::both(ThemeColorToken::Border, ThemeColorToken::Focus),
        2.0,
    ))
    .with_track_glow(
        SwitchGlow::new(SwitchStateColors::on(ThemeColorToken::Accent), 10.0, 2.0)
            .with_strength(0.7),
    );
let control = WidgetNode::switch_square("Line numbers", true)
    .with_switch_visuals(visuals);
```

The same `SwitchVisuals` component can be attached to an ECS-managed switch.
Visual effects are suppressed while the switch is disabled.

Use `SwitchGradient` for a theme-aware gradient on the track or thumb, or pass
it to `SwitchOutline::gradient` or `SwitchGlow::gradient` for a gradient
perimeter. The on and off palettes interpolate during the normal switch
transition. A missing track palette uses the switch's regular solid color in
that state; a missing outline or glow palette fades to transparent.

```rust
let palette = [
    Rgba(0.28, 0.68, 1.0, 1.0),
    Rgba(0.66, 0.42, 1.0, 1.0),
    Rgba(1.0, 0.37, 0.7, 1.0),
    Rgba(0.27, 0.91, 0.88, 1.0),
];
let visuals = SwitchVisuals::default()
    .with_track_gradient(SwitchGradient::on(palette))
    .with_track_outline(SwitchOutline::gradient(
        SwitchGradient::both([ThemeColorToken::Border; 4], palette),
        2.0,
    ));
let control = WidgetNode::switch("Project panel", true)
    .with_key("project-panel")
    .with_switch_visuals(visuals);
```

To rotate a switch's gradient palettes, play a repeating `MotionClip` using
`switch_gradient_phase_binding()` and keyframe phase from `0.0` to `1.0`.
This uses the same palette motion as progress bars and respects reduced motion.
The [settings page example](../crates/bbui/examples/settings_page.rs) shows the
complete binding.

`WidgetNode::stepper` combines a bounded numeric field with decrement and
increment buttons. Its buttons use the numeric field's normal actions and
value-change events. `WidgetNode::sidebar_heading` and
`WidgetNode::sidebar_label(label, selected)` align sidebar text and give the
selected label a surface; the host handles navigation.

## Settings page patterns

For roomy settings pages, `WidgetNode::settings_section` groups
`WidgetNode::settings_row(title, description, control)` entries. Rows place the
control at the trailing edge, paint a fine divider, and use muted helper text.
Use `property_row` for compact inspectors. See the
[settings page example](../crates/bbui/examples/settings_page.rs) for both
switch shapes, a stepper, and a sidebar.

## Terminal viewport

Enable the `terminal` feature to add a focusable VT viewport to a BBUI layout node. `TerminalView` handles grid painting and routed keyboard, pointer, and wheel input. The host feeds output bytes and drains input and resize queues for its PTY. See the [terminal prototype guide](terminal.md) for the API, native screenshot, compatibility fixtures, measurements, and current limits.

## Alerts

`Alert::new(AlertSeverity::Warning, message)` creates an inline feedback card. Add `.title(text)`, `.action(WidgetNode)`, or `.dismiss(WidgetNode)`, then mount `.view()` or `.view_with(&AlertAppearance)`. Use `.identity(prefix, stable_id)` for keyed reconciliation. `ToastCenter` renders through the same Alert card while retaining its existing post, dismiss, queue, and floating overlay API.

## Empty views

`EmptyState::new(title, description)` builds a reusable empty search, collection, or file view. Add `.media(WidgetNode)` and `.action(WidgetNode)` slots, choose `.surface(EmptySurface::Outlined)` or `.compact()`, then mount `.view()`. Titles and descriptions wrap to the available width; the default plain surface is transparent so it can sit inside another panel. Set `.id(stable_id)` when the subtree will be reconciled; supplied actions keep their normal BBUI events and keyboard behavior.

## Loading placeholders

Use `Skeleton::rectangle(width, height)`, `Skeleton::circle(diameter)`, or `Skeleton::text([widths])` and mount `.view()` in place of loading content. Apply `.secondary()` for a quieter shape. To pulse a mounted view, call `Skeleton::start_pulse(world, entity)` on its root entity; it starts repeating clips on every painted block and returns handles to cancel when loading finishes. The player uses a static full-opacity frame under reduced motion.

## Attachments

`Attachment::new(name, description)` accepts `.media(WidgetNode)` and any number of `.action(WidgetNode)` slots. Cards fill their container, and long names and descriptions truncate visually while retaining their full accessible text. Set `.status(AttachmentStatus::Uploading).progress(0.62)` to show the existing progress widget; use `AttachmentAxis::Vertical` for a media tile. Effects, event handling, and upload state remain with the host. Set `.id(stable_id)` when reconciling multiple attachments.

## Editing families

Number fields support expression input, precision scrubbing, snapping, units, and shared undo. Menus include fuzzy search and pie selection. Collections and tables virtualize visible rows. Canvas and node editors preserve model IDs through edits. File operations are external filesystem changes; ask for explicit confirmation before destructive actions in your host UI. `FileBrowser::confine_to(root)` restricts navigation and transfer destinations to a canonical subtree. The [file-browser example](../crates/bbui/examples/file_browser.rs) creates a disposable temp folder, confines itself there, confirms deletion, and removes the folder on normal exit.

### Searchable combobox

Use `WidgetNode::combobox(Combobox::new(["Red", "Green", "Blue"]))` for a searchable single choice. Add `.multiple()` for multi-selection and `.with_selected([0, 2])` for an initial value. Type to filter options, use arrows and Enter to choose, and Escape to close. Multi-selection keeps the popup open; selections are indices into the original options and emit `WidgetEvent::ComboboxSelectionChanged { before, after, .. }`. See [dark](visuals/examples/combobox-dark.png) and [light](visuals/examples/combobox-light.png) captures.

### Input groups

`WidgetNode::input_group(value, placeholder, InputGroup::search().with_shortcut("⌘ K"))` mounts a regular `TextField` with a shared frame, icon, clear button and shortcut hint. The clear button is a separate accessible control: Tab to it and press Enter or Space, or click it, to clear the field. The shortcut is a visual hint; bind the actual shortcut in your application. The field's `TextBuffer` remains the source of edited text, and its text lane reserves space for the trailing controls. Use `.with_accessible_name("Search")` to label an icon-only field. See the [dark](visuals/examples/input-group-dark.png) and [light](visuals/examples/input-group-light.png) captures.

### Compact choice tabs

Use `WidgetNode::choice_tabs(ChoiceTabs::new(["Grid", "List"], 0))` for a small exclusive choice. `.with_variant(ChoiceTabsVariant::Outline)` or `Underline` changes the presentation; `.with_corners(ChoiceTabsCorners::Square)` removes rounding. Arrow keys, Home and End change the selection and emit `WidgetEvent::ValueChanged`. The selected surface moves toward the new option over a short transition. See [dark](visuals/examples/choice-tabs-dark.png) and [light](visuals/examples/choice-tabs-light.png) captures.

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

## Declarative component ownership

Use `WidgetNode::with_component` for extension components. Calling the builder
again with the same type replaces the declaration. Reconciliation preserves
live state for an unchanged declaration and removes components that leave
the declaration. Use `with_enabled` for enabled state and the widget’s own
builder for control data. A duplicate entry in `attachments` or a conflict
with a tree-owned component returns `WidgetTreeError::ConflictingAttachment`
before mounting or updating the tree.

The public `switch_visuals` and `palette_action_text` fields are also available
through `component` and `component_mut`. Both access paths edit the same value.

## Button sizing

`WidgetNode::button` uses the shaped caption, theme padding and control height. Give it an explicit width or height for uniform controls. Use `WidgetNode::action_row([WidgetNode::button("Copy"), WidgetNode::button("Read aloud")])` to wrap actions in keyboard order when space runs out. For navigation rows, use `ButtonCaptionAlign::Start` and a fill width.

## Code blocks

Use a read-only code block anywhere a widget node is accepted. The last argument is the available width in logical pixels. The widget calculates its height from the wrapped lines.

```rust
use bbui::prelude::*;

let sample = WidgetNode::code_block("rust", "let count = 42;", 480.);
```

For more control, build a CodeBlock and insert its view into your tree. Rebuild the view and reconcile the tree when the width or source changes. Give repeated samples stable keys when reordering them.

```rust
let sample = CodeBlock::new("toml", "[window]\nwidth = 760")
    .with_palette(CodeBlockPalette::light())
    .with_line_numbers(true)
    .with_copy_button(false)
    .view(480.)
    .with_key("window-config");
```

Code and Markdown inherit the current theme. An explicit palette overrides it. Use `CodeBlock::new("rust", source).responsive()` for a parent-sized snippet that wraps syntax runs during layout. Use `.with_line_numbers(true)` for a gutter in this mode. Markdown and fixed-width previews show numbers automatically for five or more lines above 550 logical pixels. Highlighting is a lightweight, line-based approximation. Fixed-width wrapping assumes one monospace cell per character, so wide glyphs and combining marks may be misaligned.

Copy sends the original source, including tabs and line breaks, through the BBUI clipboard bridge. The desktop and browser bridges show Copied after a successful write or Retry on failure. Custom hosts can handle `ClipboardRequest::CopyCode { target, text }` and update the target after the platform responds. The font loads on first use and requires no terminal feature.

Run the [standalone example](../crates/bbui/examples/code_block.rs) with `cargo run -p bbui --example code_block`.
