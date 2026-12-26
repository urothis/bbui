# Solenoid Graph visual study

The two supplied film screenshots guide this separate reference study. `EvaWaveform` uses a projected circular winding around a sine-shaped centerline, guided by the supplied film screenshots. The published ff.bio oval ring marks were rejected as a visual reference. `EvaSolenoidGraph` is a separate full-turn study with a configurable local neck, creating two visible winding directions across a circular section.

## Geometry

For each fragment, the GPU inverts the sine strand equation to find the nearest discrete strands on both sides of the circular section. It evaluates three neighboring strands per side, so shader work stays bounded as strand density grows. The signed distance is measured perpendicular to each strand's tangent; a circular cross-section shades its line width. Optional light ribs modulate this shading along the axis.

A Gaussian fold changes both the section's position and scale. The inverse lookup, strand position, and tangent use the same transform, so windings continue through the bend. In the [paired view](../visuals/eva/examples/solenoid-gallery-dark.png), the green tube keeps its left edge while its right edge narrows; the red tube does the reverse. In the [horizontal close-up](../visuals/eva/examples/solenoid-closeup-dark.png), the upper edge bends down while the lower field stays occupied. The examples use separate density, phase, fold, color, and callout settings.

This is a clean projected interpretation of the supplied raster images. The film screenshots have softer optics, irregular line weight, and color registration that the current shader does not reproduce. The close-up's crossing lines and neck are still more regular than the reference.

## Host API

`EvaSolenoidGraph` exposes orientation, mirroring, phase, speed and pause, strand count and span, amplitude, fold center/width/shift/scale, rib spacing/strength, line width, optional carrier and offset layers, frame, markers, CRT strength, callouts, and per-part colors. The host publishes `phase` when it wants motion; an unchanged graph has no internal animation clock. `advance` is a pure helper for a host clock. Dark and light examples use the same geometry.

## Evidence

- [Paired 60 fps clip](../visuals/eva/animations/solenoid-gallery.webp) and [horizontal 60 fps clip](../visuals/eva/animations/solenoid-closeup.webp): 120 distinct native GPU samples over two seconds, with encoded 16/17 ms frame delays.
- [Paired dark](../visuals/eva/examples/solenoid-gallery-dark.png), [paired light](../visuals/eva/examples/solenoid-gallery-light.png), [close-up dark](../visuals/eva/examples/solenoid-closeup-dark.png), and [close-up light](../visuals/eva/examples/solenoid-closeup-light.png) stills.
- Release offscreen benchmark on the NVIDIA GB10 Vulkan adapter, 120 animated frames: paired gallery **0.876 ms/frame** and close-up **0.679 ms/frame**. The measured wall time includes app updates, render submission, GPU completion, and one final readback amortized over the run. It excludes window presentation and media encoding.

Regenerate the media with `python3 scripts/eva/capture_animations.py --solenoid` and `python3 scripts/eva/capture_animations.py --solenoid-closeup`. The capture script checks occupied tube and neck regions over image areas, all 120 changing frames, and the encoded 60 fps timing.
