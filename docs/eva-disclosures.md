# Source Accordion and Collapsible

The published [Accordion](https://www.ff.bio/ui/evangelion/components/accordion) and [Collapsible](https://www.ff.bio/ui/evangelion/components/collapsible) pages and the shared `eva-ui` stylesheet drive these adapters. They use BBUI's native `Panel` state, reveal animation, clip, keyboard routing, and AccessKit expanded state. The host owns the initial state and receives native panel events. No disclosure clock runs while settled.

`display::accordion_with_japanese` takes `AccordionSection` values with stable IDs, source numbers, titles, optional Japanese marks, expansion state, and child widgets. The `multiple` flag controls whether opening one section closes its siblings. `display::accordion` remains a shorter compatibility builder that supplies numbers automatically.

`display::collapsible_with_japanese` accepts the source file eyebrow and renders a separate REVEAL/CONCEAL action. The pointer target matches that action rectangle; keyboard activation uses the native focusable panel. `display::collapsible` is the shorter form without an eyebrow. Callers can style palette, density, corners, borders, foreground, background, accent, and optional gradient border through `EvaTheme` and `EvaVisuals`.

The [GPU gallery](../crates/bbui/examples/eva_disclosures_gallery.rs) covers Original, Modern, and Mono in dark and light contexts. Local dark/light stills were inspected after correcting narrow-column title collisions. The release benchmark measured a three-row build at **2.758 µs**, an idle update with eight groups at **26.528 µs**, and one state change among 24 sections at **91.015 µs**. These are CPU costs and exclude GPU presentation. Final 60 fps media belongs to the last validated batch with the complete component set.
