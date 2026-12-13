# Solenoid Graph visual study

The two film screenshots supplied for this work are the reference for this widget. They show a wrapped solenoid lattice, not the oval marks and sinusoidal traces in the published ff.bio Waveform. `EvaWaveform` therefore keeps its source behavior, while `EvaSolenoidGraph` is a separate component.

## Geometry

The shader treats each pixel as a camera ray through a cylindrical cross-section. The two angular intersections produce front and rear winding coordinates. A changing centerline and radius bend the entire surface, so the strands turn with the tube rather than ending at a flat silhouette. One GPU material computes both layers without per-strand CPU geometry or a texture upload on each clock sample.

The [paired capture](../visuals/eva/examples/solenoid-gallery-dark.png) uses independent profiles. The green tube narrows and moves toward the upper right, then develops a lower right notch. The red tube retains a broad upper field and turns inward on the left around mid-height. The [horizontal capture](../visuals/eva/examples/solenoid-closeup-dark.png) uses a shifted, narrowed section to bend the upper edge while keeping the lower field occupied. Front and rear colors and alpha differ so the winding directions need not read as an equally bright mesh.

The source images have film-era optical softness, irregular line weights, and layered color registration. The current BBUI output is a clean native rendering; the close-up fold and line overlap remain an interpretation, not a frame match. In particular, the close-up's blue layer is more regular and the neck has less depth variation than the supplied image. These are visual gaps to assess before treating the reference study as final art direction.

## Host API

`EvaSolenoidGraph` owns bounded settings for orientation, handedness, phase, speed/pause, strand count, turns, radius, bend center/width/strength, bend radius, end taper/offset, body opacity, frame, markers, CRT strength, callouts, and colors. The host publishes `phase` when it wants motion; an unchanged graph schedules no animation itself. `advance` is a pure helper for a host clock. The front, rear, accent, marker, frame, background, and callout inks are independent and work in light or dark contexts.

## Evidence

- [Paired 60 fps clip](../visuals/eva/animations/solenoid-gallery.webp) and [horizontal 60 fps clip](../visuals/eva/animations/solenoid-closeup.webp): 120 distinct native GPU samples over two seconds, with encoded 16/17 ms frame delays.
- [Paired dark](../visuals/eva/examples/solenoid-gallery-dark.png), [paired light](../visuals/eva/examples/solenoid-gallery-light.png), [close-up dark](../visuals/eva/examples/solenoid-closeup-dark.png), and [close-up light](../visuals/eva/examples/solenoid-closeup-light.png) stills.
- Release offscreen benchmark on the NVIDIA GB10 Vulkan adapter, 120 animated frames: paired gallery **0.861 ms/frame** and close-up **0.721 ms/frame**. This includes app updates, render submission, GPU completion, and one final readback amortized over the run. It excludes window presentation, PNG encoding, and WebP encoding.

Regenerate the media with `python3 scripts/eva/capture_animations.py --solenoid` and `python3 scripts/eva/capture_animations.py --solenoid-closeup`. The capture script checks the paired upper taper and red notch, the close-up's asymmetric fold, and all 120 frame durations.
