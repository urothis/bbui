# Eva package migration

The architecture migration belongs to the single Eva draft PR. The target is a themed `bbui_eva` package built on the same typed retained widget contract that external packages use. `bbui_widgets` should contain reusable controls, layout, event routing, and paint utilities, with no Eva-specific branches. Breaking API changes are permitted in this PR.

## Milestones

- [x] Register external `WidgetDefinition` components through declarative `WidgetNode::widget` and `bbui! { widget(...) }`, with the same component and package systems used by direct ECS insertion.
- [x] Add inherited semantic themes and typed package tokens, independent font registration, and external GPU material registration. `bbui_ext_fixture` exercises input, paint, scoped tokens, and a custom shader.
- [x] Move overlays, Hex Field, Solenoid Graph, Waveform, and SyncView models and retained painters into `bbui_eva`. Their idle paint path uses summary ticks; changed entities are passed directly to painters.
- [x] Move Eva control and display composition builders into `bbui_eva`. Reusable tab, dropdown, and radio geometry and visual treatments now use typed widget data instead of Eva role strings.
- [ ] Move remaining Eva-specific model, composition, input, paint, accessibility, fonts, and GPU material code out of `bbui_widgets`, `bbui`, and `bbui_render`, replacing the underlying behavior with reusable extension hooks.
- [ ] Verify the complete 42-entry inventory in Original, Modern, and Mono on dark and light surfaces; run core, package, external fixture, and GPU tests.
- [ ] Measure same-machine idle and one-change CPU targets and all 22 hardware Vulkan galleries against the 120 Hz offscreen budget; refresh screenshots and 60 fps WebP media only after validation.

## Performance checkpoint

Criterion quick mode on the same ARM host, 48 mounted views. The pre-migration column is commit `f2270db`; the package column is commit `aa84afe` with direct changed-ID painting. Times are microseconds per app update. This is a local checkpoint, not the final package gate.

| Workload | Pre-migration | Package |
| --- | ---: | ---: |
| Signals idle | 19.393 | 19.298 |
| Signals change one, 32 samples | 31.328 | 29.621 |
| Signals change one, 240 samples | 68.011 | 63.190 |
| Waveform idle | 19.729 | 19.365 |
| Waveform change one | 24.347 | 22.168 |
| Hex Field idle | 19.891 | 19.210 |
| Hex Field change one | 23.160 | 20.364 |

The moved Signal gallery measured 5.949 ms per offscreen frame over 120 frames on the NVIDIA GB10 Vulkan adapter. This includes app updates, render submission, GPU completion, and a final readback; it excludes window presentation and media encoding. The 8.33 ms budget applies to every gallery, so this one result does not complete the full gate.

The generic segmented treatment was compared with the same pre-migration commit on this machine in Criterion quick mode, with 48 mounted controls. Idle was 21.972 µs before and 21.707 µs after; one changed selection was 81.013 µs before and 80.865 µs after. These short local samples show no repeatable regression, but the full control and gallery gates are still pending.
