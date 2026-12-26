# Eva source cards

`EvaShowCard` represents the published [Card](https://www.ff.bio/ui/evangelion/components/card) archetypes as typed BBUI data. The host owns the data and any transitions.

| Archetype | Data | Behavior |
| --- | --- | --- |
| Episode | kicker, Japanese title, subtitle | Static display card with serif kicker and action subtitle. |
| Monolith | council line, number, label | Static display card with a glyph-shaped GPU outline on the number. |
| Chamber | code, name, `ChamberVote` | Native focusable button. Activation emits `WidgetEvent::Activated`; the host supplies the next vote state. |

```rust
use bbui_eva::cards::{ChamberVote, EvaShowCard};

let card = EvaShowCard::chamber(
    &theme,
    "NODE-02 · CLICK TO CYCLE",
    "CORTEX·2",
    ChamberVote::Approved,
    &visuals,
)
.view()
.with_key("chamber-02");
```

On activation, the host can call `vote.next()` and reconcile a card with the same key. The card does not mutate its vote during paint or perform an idle update. `EvaVisuals` supplies per-card foreground, background, border, and gradient colors. A gradient border is static until the host changes `with_gradient_phase(phase)`; the chamber's clipped border is shaded by one GPU primitive. Keyboard focus adds a silhouette-matched outline. Disabling the Chamber with `UiEnabled(false)` dims its surface and border, including caller-supplied gradient alpha, while keeping the text legible and removing the focus outline. Episode and Monolith remain display cards.

Original, Modern, and Mono have dark and light presentation in `eva_cards_gallery`. The deterministic capture now shows focus on the Original Chamber and a disabled period for all three presets without interrupting the separate gradient cycle; temporary dark focus and disabled frames were inspected. The light presentation is a BBUI adaptation because the published presets are dark. The source Episode, Monolith, and Chamber structures and all three dark preset previews were compared directly with the published page and `eva-ui` CSS. Original uses a filled vote surface. Modern and Mono use a raised dark interior with a vote-colored outline. A GPU material regression verifies that theme palette changes and explicit per-card backgrounds take effect. The checked-in gallery media still needs a final refresh.

Latest isolated release CPU benchmark medians: constructing all three archetypes **1.064 µs**, settled update of nine Chamber cards **18.106 µs**, toggling focus on one of nine **36.344 µs**, changing one vote among nine **34.771 µs**, changing one gradient phase among nine **34.069 µs**. These benchmarks measure construction and ECS/paint update, not physical GPU frame time. The local GPU captures use llvmpipe and validate appearance, not hardware throughput.
