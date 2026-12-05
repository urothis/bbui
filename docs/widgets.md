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

## Editing families

Number fields support expression input, precision scrubbing, snapping, units, and shared undo. Menus include fuzzy search and pie selection. Collections and tables virtualize visible rows. Canvas and node editors preserve model IDs through edits. File operations are external filesystem changes; ask for explicit confirmation before destructive actions in your host UI. `FileBrowser::confine_to(root)` restricts navigation and transfer destinations to a canonical subtree. The [file-browser example](../crates/bbui/examples/file_browser.rs) creates a disposable temp folder, confines itself there, confirms deletion, and removes the folder on normal exit.
