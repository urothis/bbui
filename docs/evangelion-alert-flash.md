# Alert Flash source adapter

`overlays::alert_flash_source` renders the published Emergency, Danger, and Alert compositions. `AlertFlashOptions` supplies the host-owned open state, viewport, variant, wording, alignment, speed, blink rate, duration, and reduced-motion preference. The three preset palettes are available in both dark and BBUI light contexts. `EvangelionVisuals` overrides the semantic background, foreground, accent, and rule colors.

Mount a full-window card in a window layout root. For a preview or embedded card, set `contained = true` and pass the parent box size as `viewport`. The card exposes an assertive, atomic alert label. The host owns dismissal: call `completion_due()` when its clock advances, and `escape_requests_completion()` from its Escape handler. When either returns true, close the view and issue the host's completion action. Escape does not dismiss a contained card.

For 60 Hz motion, mount the card once and bind `AlertFlashHandle` to its entity after the first layout update. Pass a new `elapsed` snapshot to `handle.advance(world, &options)` on each host clock tick. The handle updates retained GPU tape parameters, text opacity, and layout translations; it measures the marquee's word advance from the mounted text instead of estimating glyph width. Rebuild and rebind when the variant, wording, alignment, theme, visuals, or viewport changes. Stop clock ticks while the card is closed or the application is idle.

The source caps blinking at three cycles per second. Reduced motion makes tapes, words, and plates still and fully visible; the inverse caution surface stays hidden. A zero speed or center alignment stops the marquee while allowing the variant's blink or fade behavior.

The [gallery example](../crates/bbui/examples/evangelion_alert_flash_gallery.rs) lays out all three variants across Original, Modern, and Mono. Its ignored capture test writes dark and light GPU screenshots. Final animation media is deferred until the complete source audit passes.

Release benchmark on this branch, three 390×240 cards on one 1280×240 root: first paint **5.51 ms**, idle update **28.19 µs**, full tree rebuild at 60 Hz **883 µs**, retained update at 60 Hz **736 µs**. The retained path is faster, but the three-card motion still uses CPU layout and paint work each frame. Further reduction remains an optimization target before final parity sign-off.
