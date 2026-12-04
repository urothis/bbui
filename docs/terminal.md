# BBUI terminal viewport

`bbui_terminal` is an opt-in BBUI crate for displaying an interactive VT grid in native Bevy and browser WASM. The host owns the PTY, process identity, transport, and authorization. The widget accepts output bytes, paints the visible grid, and returns input and resize events for the host to send back.

Enable the facade feature with `bbui = { git = "https://github.com/urothis/bbui", features = ["terminal"] }`. Add `TerminalView` to a BBUI layout node; it supplies the focus and raw keyboard components. Feed output into `TerminalView::terminal.feed`; drain `TerminalInputQueue` for PTY input and `TerminalResizeQueue` for PTY size changes. The [native demo](../crates/bbui/examples/terminal_demo.rs) shows the complete mount path. Its [capture](screenshots/terminal-demo.png) is produced by Bevy's offscreen renderer without a browser.

The PTY owner should feed output into the matching view by entity, and send each drained queue entry back to that entity's PTY. A resize entry is `(entity, columns, rows)`; apply it to the PTY before expecting full-screen applications to repaint. Call `Terminal::paste` for committed clipboard text so bracketed-paste mode is honored. The widget never starts a shell or chooses a user account.

The model uses [`rio-vt` 0.5.32](https://github.com/raphamorim/rio/tree/main/rio-vt) with its PTY feature disabled. `bbui_terminal` retains one BBUI paint fragment per terminal row and updates only rows marked dirty by Rio. The cursor follows Rio's block, beam, underline, and hidden shapes; it is hidden while browsing scrollback. Pixel wheel deltas accumulate until they amount to a full row of scrolling. Contiguous cells with the same style share a text primitive; wide glyphs begin a new primitive so the next cell stays at its grid coordinate. Fragments inherit the layout's parent clip and camera surface. The included DejaVu Sans Mono faces support regular, bold, and oblique text under the [DejaVu font license](../crates/bbui_terminal/assets/LICENSE-DejaVu). Hosts can supply a different `FontSource` and matching cell metrics.

## Compatibility checks

Recorded output tests compare visible cell characters from Rio and [`alacritty_terminal` 0.26.0](https://github.com/alacritty/alacritty/tree/master/alacritty_terminal) after sequences containing plain output, SGR, cursor movement, erase, alternate screen, wide glyphs, and combining marks. Separate tests cover SGR paint, application cursor mode, bracketed paste, SGR and legacy mouse reports, drag motion, scrollback, synchronized output, row paint, and focused Control-D routing. The relevant behavior follows [xterm's control sequence reference](https://invisible-island.net/xterm/ctlseqs/ctlseqs.html).

`rio-vt` and the BBUI facade compile for `wasm32-unknown-unknown`. The current Alacritty core compiles natively but fails a browser WASM check through its `polling` and `home` dependencies. It remains a native test reference only.

## Measurements

Measurements below are from one local x86-64 run on 2026-11-29. CPU values use optimized builds; they are useful for relative comparisons on this machine, not capacity guarantees. The GPU pass values are medians from 22 steady frames on Mesa's software Vulkan adapter. A hardware GPU should be measured separately.

| Grid | Rio parse + initialization | Alacritty parse + initialization | Rio live allocation | Alacritty live allocation | BBUI full CPU paint | Cursor CPU paint | BBUI UI GPU pass |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 120×40 | 0.382 ms | 1.000 ms | 1.12 MB | 5.28 MB | 0.143 ms | 0.004 ms | 1.526 ms |
| 240×80 | 0.584 ms | 2.066 ms | 2.32 MB | 8.85 MB | 0.511 ms | 0.007 ms | 4.486 ms |

Rio stores 8 bytes per grid cell; Alacritty stores 24 bytes. The paint prototype emits 80 items for a uniform 120×40 grid and 160 for 240×80, with one text and one background primitive per row. A cursor move publishes two rows. Varying ANSI styles add more text and background runs.

Reproduce the checks:

```sh
cargo test -p bbui_terminal
cargo clippy -p bbui_terminal --all-targets -- -D warnings
cargo check -p bbui --features terminal --target wasm32-unknown-unknown
cargo run -p bbui_terminal --features native-compare --example core_compare --release
cargo run -p bbui_terminal --features native-compare --example terminal_bench --release
cargo test -p bbui --features terminal --example terminal_demo -- --ignored --nocapture
```

The ignored native tests require a Vulkan adapter with timestamp queries. On a machine without a GPU, a software Vulkan ICD such as Mesa lavapipe can run them. The capture writes `docs/screenshots/terminal-demo.png`.

## Current limits

- The host must provide measured cell width and height for its chosen font, size, and DPI. The demo uses 9.64×20 logical pixels at 16 px. A general font metric negotiation API is still needed. Invalid metrics, font sizes, and paint bounds suppress rendering until corrected; the VT model retains its pending damage.
- Grid size is capped at 4,096 columns, 2,048 rows, and 1,048,576 cells. The view clamps dimensions to these limits before requesting a PTY resize.
- Kitty keyboard protocol, some modified xterm keys, selection/copy, and graphical terminal protocols such as Sixel are not yet painted or encoded. Bracketed paste and the common VT input path work.
- Curly, dotted, and dashed underlines currently render as a straight line. The paint adapter uses Bevy UI text nodes, so heavy per-cell style variation can raise node count. A dedicated batched glyph layer should be evaluated if real terminal workloads exceed the measured budget.
- The screenshot and GPU timings use a software renderer. Visual testing on hardware GPUs and browser WASM remains necessary.
