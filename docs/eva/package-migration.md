# Eva package migration

The architecture migration belongs to the single Eva draft PR. The target is a themed `bbui_eva` package built on the same typed retained widget contract that external packages use. `bbui_widgets` should contain reusable controls, layout, event routing, and paint utilities, with no Eva-specific branches. Breaking API changes are permitted in this PR.

## Milestones

- [x] Register external `WidgetDefinition` components through declarative `WidgetNode::widget` and `bbui! { widget(...) }`, with the same component and package systems used by direct ECS insertion.
- [x] Add inherited semantic themes and typed package tokens, independent font registration, and external GPU material registration. `bbui_ext_fixture` exercises input, paint, scoped tokens, and a custom shader.
- [x] Move overlays, Hex Field, Solenoid Graph, Waveform, and SyncView models and retained painters into `bbui_eva`. Their idle paint path uses summary ticks; changed entities are passed directly to painters.
- [x] Move Eva control and display composition builders into `bbui_eva`. Reusable tab, dropdown, and radio geometry and visual treatments now use typed widget data instead of Eva role strings.
- [x] Move Eva-specific model, composition, input, paint, accessibility, fonts, and GPU material code out of the production `bbui_widgets`, `bbui`, and `bbui_render` paths. `bbui_eva::EvaPlugin` registers those paths through reusable typed widget, theme, accessibility, and GPU material hooks.
- [x] Mount the complete 42-entry component inventory in Original, Modern, and Mono on dark and light surfaces; run core, package, external fixture, and GPU tests.
- [x] Measure same-machine idle and one-change CPU targets and all hardware Vulkan galleries against the 120 Hz offscreen budget for the package migration checkpoint.
- [x] Complete the separate [published-source parity audit](source-audit.md) for all 43 entries and clear its CPU gates.
- [x] Refresh final screenshots and 60 fps WebP media after source parity and performance validation.

Applications install `BbuiPlugin` and then `EvaPlugin`. `bbui` has an Eva development dependency for its galleries and benchmarks; the generic crates do not depend on Eva in production. A small `#[cfg(test)]` source fixture remains in `bbui_widgets` so its existing integration tests can exercise the shared controls with Eva compositions without creating a circular crate dependency. It is absent from library builds.

External packages use `WidgetDefinition` with `WidgetNode::widget`, typed `UiThemeScope` tokens, `register_accessibility_node_provider`, and `register_ui_paint_material`. Eva package painters resolve deferred GPU recipes into `CustomMaterial` handles before publishing keyed fragments, so each change reaches the display list once. Declarative `UiPaint` recipes use a separate package resolver; a sparse package marker prevents unrelated paint changes from waking it. Both caches update material assets in place and retire them when their owners disappear. The generic renderer retains draw nodes and never interprets Eva shader uniforms.

Package registration, source audit, and inventory coverage are complete milestones. The final media pass recaptured changed galleries after code review; the [final performance gate](../performance.md#eva-source-completion-gate) measures the affected hardware paths. A checked-in capture is evidence for its recorded source revision only.

## Performance checkpoint

Criterion on the same ARM host, with 48 mounted views for Signal, Waveform, and Hex Field and 12 mounted views for the other lean targets. The pre-migration binary is Eva PR commit `f2270db`; the package binary includes the one-pass GPU painter and removal of redundant fragment revision bookkeeping. Each paired target used 20 samples, a 250 ms warmup, and a 750 ms measurement window. Values are the median microseconds per `app.update()`. Lean scenes disable accessibility on both sides; the full-plugin Connectors scene includes the normal plugin path.

| Workload | Pre-migration | Package |
| --- | ---: | ---: |
| Signal idle | 18.974 | 18.778 |
| Signal change one plot | 31.898 | 30.144 |
| Waveform idle | 19.059 | 18.575 |
| Waveform change one | 23.968 | 22.939 |
| Hex Field idle | 19.198 | 18.834 |
| Hex Field change one | 22.537 | 21.484 |
| Connectors idle, lean | 21.323 | 20.232 |
| Connectors change one, lean | 28.422 | 28.246 |
| Logic Flow idle, lean | 21.443 | 20.330 |
| Logic Flow change one, lean | 24.886 | 24.831 |
| System Map idle, lean | 21.400 | 20.288 |
| System Map change one, lean | 24.670 | 24.165 |
| Connectors idle, full plugin | 37.592 | 34.730 |
| Connectors change one, full plugin | 215.960 | 161.590 |

All seven measured idle paths and all seven one-change paths are below their same-machine pre-migration values. The narrow Logic Flow and lean Connectors one-change differences are within the noise expected from short local samples; the preceding paired run also showed no regression. The full-plugin Connectors change path improved by 25.2%. The package avoids idle paint scheduling, resolves GPU material handles before publishing a changed fragment, and changes material uniforms in place without replacing render nodes.

The release hardware Vulkan gallery sweep measures 120 offscreen frames per gallery on the NVIDIA GB10. Each measurement includes app updates, render submission, GPU completion, and a final readback. It excludes window presentation and media encoding. The per-gallery results and reproduction command are in [Performance and benchmarks](../performance.md).
