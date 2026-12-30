# Touch scrolling

`BbuiPlugin` installs gesture handling for ordinary `UiScroll` containers. A finger can start on a button, link or slider. BBUI waits for 7 logical pixels of movement before choosing an axis. A horizontal drag adjusts a slider. A vertical drag moves the surrounding article. A horizontal scroll pane can move sideways.

When the inner pane reaches an edge, its parent receives the remaining distance. The scroll target stays with the gesture as different widgets pass under the finger. Touch the screen to stop a fling. A tap used to stop motion leaves controls alone. Holding still for 115 ms before lifting, canceling the gesture, or enabling reduced motion prevents a fling. Wheel and trackpad input keep their platform deltas.

## Settings

Set `UiScrollPhysics` on a pane to override application defaults. Its speeds are logical pixels per second. The default minimum launch speed is 65 and the cap is 6500. Friction is exponential decay per second, so increasing it shortens travel.

```rust
use bbui::prelude::*;

commands.entity(pane).insert(UiScrollPhysics {
    friction: 6.0,
    ..Default::default()
});
```

Set the resource's `minimum_target` to change the window-wide 44 pixel touch target. Smaller focusable controls can borrow empty space within their clip. The visible widget size and mouse hit box stay the same. `UiReducedMotion(true)` disables coasting. The web bridge also checks the browser's reduced-motion setting.

When preceding flow children change height, BBUI preserves the vertical position of the first visible surviving child. Explicit offset changes take priority. Virtual windows keep their own row anchors. Add `UiNoScrollAnchor` for a custom positioning policy.

## Text

Hold selectable text for 480 ms to select a word. Drag the handles to change the selection. Tap **Copy** to send it to the clipboard. A short tap still activates a link. The browser requires a secure context and clipboard permission.

On touch devices, focusing an editable field enables platform text input. On the web a hidden textarea receives keyboard input. BBUI draws all visible text and controls. The browser bridge uses the visual viewport at normal zoom. BBUI reveals focused fields through nested panes when focus or window height changes. It leaves subsequent manual scrolling alone.

## Measuring changes

Read the `UiScrollMetrics` resource for the last moving frame interval, touch processing time through layout, their maxima, and cumulative layout and translation counts. The input timer starts when BBUI processes the batch. It excludes OS event queue time and GPU presentation. Reset the resource to its default before comparing runs.

Run `cargo test -p bbui --lib touch::tests -- --nocapture` for deterministic physics and layout checks. With a release site server running, `node scripts/test_site.cjs --touch` exercises the browser's touch events, selection, clipboard and reduced motion. It measures movement from the rendered article. See [site checks](site.md#browser-checks) for setup.
