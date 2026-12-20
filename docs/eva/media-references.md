# Evangelion screen references

These are frames from *Neon Genesis Evangelion* episode 13, collected for visual review of the Eva widgets. The images are reference material, not BBUI assets. The [ff.bio component collection](https://www.ff.bio/ui/evangelion) is a component inventory and implementation example; its recreations do not establish visual accuracy against the show.

The six files below retain the images' original resolution and format. [Wrong Every Time’s episode 13 review](https://wrongeverytime.com/2019/09/16/neon-genesis-evangelion-episode-13/) links the monitor, graph, hex field, and alert frames. The [episode 13 rewatch discussion](https://www.reddit.com/r/anime/comments/1o8ia6k/rewatch_30th_anniversary_neon_genesis_evangelion/) links the MAGI and intruder frames. These are third-party captures of show footage; episode identification comes from the pages hosting them.

| Local reference | Original image | Relevant Eva work | Visible design evidence |
| --- | --- | --- | --- |
| [MAGI decision screen](../visuals/eva/media-references/ep13-magi.png) | [Imgur](https://i.imgur.com/FmKMzVo.png) | System Map, status plates | Three large, asymmetrical system panels; broad orange connections; dense metadata; red and blue breach regions inside one panel. |
| [Angel analysis monitors](../visuals/eva/media-references/ep13-monitor.jpg) | [Imgur](https://i.imgur.com/RYPe33J.jpg) | Topographic Map, Connectors | Dense green terrain contours and a separate yellow node diagram; large black text plates overlay the visualizations. |
| [Protein wall deterioration](../visuals/eva/media-references/ep13-design.jpg) | [Imgur](https://i.imgur.com/LlzO43M.jpg) | Hex Field, Emergency | A full-viewport, fine outline hex lattice with sparse red cells and a localized red bloom; large bilingual warning plates. |
| [Five signal traces](../visuals/eva/media-references/ep13-graph.jpg) | [Imgur](https://i.imgur.com/g2Fh56Z.jpg) | Scope, Waveform, signal views | Five independent vertical traces with different frequency and noise, broad channel bands, a shared horizontal red scan, and an orange ruler. This is a different screen design from the solenoid/woven waveform. |
| [Alert takeover](../visuals/eva/media-references/ep13-alert.png) | [Imgur](https://i.imgur.com/klBBrwB.png) | Alert Flash | A single enormous black word on a saturated red field, framed by heavy inward chevrons. |
| [Subcomputer intrusion](../visuals/eva/media-references/ep13-intruder.png) | [Imgur](https://i.imgur.com/NsD1quA.png) | Logic Flow, Emergency | Five tall color-coded partitions; a red breach advances across them; oversized outlined vertical and horizontal warning labels. This is a distinct view from the register-stack logic display. |

Reference scope: these frames support comparisons for the listed screen families. They do not validate all 43 Eva entries or establish the source of the user-provided solenoid images. For a component without an identified show frame, mark its media parity unverified instead of treating similarity to the React library as proof.

## BBUI comparison after the film-guided revision

| Screen family | BBUI evidence | Status against saved frame |
| --- | --- | --- |
| Protein wall | [Hex Field gallery](../visuals/eva/examples/hex-field-gallery-dark.png) and [60 Hz capture](../visuals/eva/animations/hex-field-gallery.webp) | Added a broad outline lattice with sparse red cells, local bloom, host-controlled progression, and scanner/navigation labels inside the field. The frame has finer geometry and different typography; this is a film-derived mode, not a frame match. |
| Neural diagnostics | [Signal gallery](../visuals/eva/examples/signal-gallery-dark.png) and [60 Hz capture](../visuals/eva/animations/signal-gallery.webp) | Added five independent vertical GPU traces, broad channel bands, a shared horizontal scan, and an orange ruler. Their waveforms are authored extensions; no claim of matching the episode's exact signals. |
| MAGI | [System Map gallery](../visuals/eva/examples/system-map-gallery-dark.png) and [60 Hz capture](../visuals/eva/animations/system-map-gallery.webp) | Added blue Casper/Balthasar, red Melchior, orange routes, and host-owned partial Balthasar breach. The gallery's node labels and metadata remain much smaller than the film screen, and its diagram proportions differ. |
| Alert | [Full-window alert](../visuals/eva/examples/alert-flash-takeover-gallery-dark.png) and [60 Hz capture](../visuals/eva/animations/alert-flash-takeover-gallery.webp) | The default takeover now uses a saturated red field, one enormous black word, and inward chevrons. Flash timing is a BBUI choice, not a measured reproduction. |
| Terrain analysis | [Separate analysis view](../visuals/eva/examples/topography-analysis-dark.png) | Added a dense, flat, green contour presentation with black bed colors, preserving the original 3D terrain and its height-axis scan. The film monitor also contains a large, separate yellow circuit diagram and text plates; those are **still open**. |
| Intrusion partitions | [Dedicated intrusion view](../visuals/eva/examples/intrusion-gallery-dark.png) and [60 Hz capture](../visuals/eva/animations/intrusion-gallery.webp) | Added five tall color partitions, a host-driven stepped red front, and native rotated warning typography. The register-style Logic Flow remains a separate BBUI extension. Exact film typography and breach timing are **unverified**. |

The user-provided solenoid frames are the reference for the wound cylindrical waveform. The ff.bio implementation is not evidence for its shape or winding direction. Components without an identified anime frame remain media parity **unverified** even if their published-library implementation audit passes.
