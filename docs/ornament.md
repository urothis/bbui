# Procedural ornaments

Run `cargo run -p bbui --example ornament_gallery` to see six static BBUI surfaces. The top row shows Gilded, Porcelain and Verdant. The bottom row shows Nocturne, Circuit and Illuminated.

![Six ornament designs](visuals/ornament/gallery.png)

The material also supports host-driven animation. This capture uses Verdant with the Moss palette.

![Verdant growth](visuals/ornament/growth.webp)

## Continuous S-curves

| Previous clusters | Shared S-curves |
| --- | --- |
| ![Previous vines](visuals/ornament/verdant-clusters.png) | ![Sweeping vines](visuals/ornament/verdant-detail.png) |

Both use Verdant, seed 42 and density 10.5. Flowers is 0.297 before and 0.299 after. The replay uses the new Moss palette.

Runs of five or more edges bend in alternating directions, aiming for one cycle per eight edges. The planner limits movement near tight corners and recomputes growth timing before fitting Hobby splines. Leaf length and curl direction follow each bend. Short branches retain their local curves.

| Moss | Moss at hue 0.308, density 6.59 and Flowers 0.213 |
| --- | --- |
| ![Moss](visuals/ornament/moss.png) | ![Mint and violet](visuals/ornament/moss-violet.png) |

## Sweeping stems and clusters

| Previous composition | Curved stalks and nested blooms |
| --- | --- |
| ![Before](visuals/ornament/verdant-sprigs.png) | ![After](visuals/ornament/verdant-clusters.png) |

Longer paths carry heavier stems. The shader bends flower stalks toward the side with more room and samples that same curve for the growing bud and its side leaf. Some broad leaf cells grow a spray of small flowers. A secondary fork branches from the midpoint of a lateral stem and opens last. `Ornament.flowers` controls cluster frequency.

The planner connects isolated cells to an existing vine along a path with the fewest polygon edges. It protects occupied endpoints from curling. For roots on an edge, a short bridge joins the straight midpoint to the animated spline. The shader preserves these connections across the gutter around each vine. Tight cells can still clip the edges of a bloom.

![Iris palette](visuals/ornament/iris.png)

## Compound foliage

| Single blades | Mixed foliage |
| --- | --- |
| ![Previous leaves](visuals/ornament/verdant-folds.png) | ![Sprays, ferns and tendrils](visuals/ornament/verdant-sprigs.png) |

The shader uses the fitted midrib as a stem. Compound leaves carry three staggered pairs of broad leaflets, ferns carry seven slender pairs, and ornamental tendrils split into four curling forks. Each has a terminal blade. During replay the leaflets open from the base outward and the forks wind into spirals. These are BBUI variations inspired by Huang’s botanical forms.

![Ember palette](visuals/ornament/ember.png)

## Leaf silhouettes and palettes

| Previous leaves | New leaves |
| --- | --- |
| ![Previous outlines](visuals/ornament/verdant-spacing.png) | ![Lobed, curled and folded leaves](visuals/ornament/verdant-folds.png) |

These captures use Verdant at seed 42, density 10.5 and Flowers 0.297. The shader bends each outline along the midrib and scales its two margins independently to fit the available space. Short or narrow blades keep a simple outline.

| Plum | Linen | Lagoon |
| --- | --- | --- |
| ![Plum](visuals/ornament/plum.png) | ![Linen](visuals/ornament/linen.png) | ![Lagoon](visuals/ornament/lagoon.png) |

Use `Ornament.hue` to rotate colors without changing the layout. Set `Ornament.palette` to `Palette::Original`, `Palette::Plum`, `Palette::Linen`, `Palette::Lagoon`, `Palette::Ember`, `Palette::Iris` or `Palette::Moss`.

## Scale and spacing

| Previous flower detailing | Revised composition |
| --- | --- |
| ![Previous Verdant](visuals/ornament/verdant-detail-before.png) | ![Verdant with varied motif sizes and fitted leaves](visuals/ornament/verdant-spacing.png) |

Both frames use Verdant, seed 42, density 10.5, Flowers 0.297 and default stroke and curvature. Changing the sampler changes the layout even at a fixed seed. The new composition reserves interior space for a few large flowers. Smaller motifs fill the spaces between them. Buds on longer stalks can grow a second leaf.

Each side of a leaf has two independent Bézier control offsets. The planner samples eleven cross sections along the midrib, testing the polygon and a contour traced along the surrounding Hobby curves. It reserves more space next to flower cells. The shader adds a narrow outer margin on the botanical designs. These are sampled constraints, so very tight bends and animated intermediate shapes can still intersect.

## Branch ends and flower detail

| Previous branching build | Revised tips and blossoms |
| --- | --- |
| ![Previous Verdant with bare tips](visuals/ornament/verdant-branching.png) | ![Verdant with tapered tips and layered blooms](visuals/ornament/verdant-detail-before.png) |

Watch for the small buds opening at the ends of branches, followed by clusters of gold stamens inside the larger flowers.

## Branching comparison

| Previous bottom-up routing | Branching traversal and shuffled petals |
| --- | --- |
| ![Previous Verdant](visuals/ornament/verdant-before.png) | ![Branching Verdant](visuals/ornament/verdant-branching.png) |

Both captures use seed 42, density 10.5 and Flowers at 0.297. Across seeds 35–49 at density 10.5, the vertical component of the graph fell from 62.8% to 49.8% before the S-curve pass. With that pass enabled it measures 51.1%. The test sums squared vertical displacement divided by edge length, then divides by total length. A balanced graph scores 50%. This measures the unsmoothed graph, excluding the petals and leaves.

## Visual reference

The color study below uses the [MIT Media Lab project](https://www.media.mit.edu/projects/non-overlapping-floral-patterns/overview/) as a visual reference. The original image is served by MIT. The two layouts use different seeds, shape boundaries and routing.

| Lingdong Huang, MIT Media Lab | BBUI Verdant |
| --- | --- |
| ![Huang’s color example](https://dam-prod.media.mit.edu/thumb/2026/07/21/Screenshot%202026-06-23%20at%206.24.51PM.png.1400x1400.png) | ![Verdant detail](visuals/ornament/verdant-detail.png) |

## Inspect or animate the material

Set `Ornament.stage` to `Stage::Seeds`, `Stage::Cells`, `Stage::Branches` or `Stage::Placement` to inspect the generator. The default is `Stage::Finished`.

To animate growth, advance `Ornament.growth` from 0 to 1 and supply the elapsed time in `Ornament.seconds`. Update the material using the same handle each frame.

## Embed a surface

Add a path dependency on `crates/bbui_ornament` and register `OrnamentPlugin` after `BbuiPlugin`. Attach the paint to a sized BBUI node in your layout tree.

```rust
use bbui_ornament::{Design, Ornament, OrnamentMaterial, ornament_paint};
use bevy::prelude::*;

fn decorate(world: &mut World, node: Entity) -> Handle<OrnamentMaterial> {
    let art = Ornament { design: Design::Nocturne, ..default() };
    let handle = world.resource_mut::<Assets<OrnamentMaterial>>()
        .add(OrnamentMaterial::from(art));
    world.entity_mut(node).insert(ornament_paint(handle.clone()));
    handle
}
```

Keep the handle and your Ornament settings. Replace the asset contents with `material.updated(settings)` when parameters change. The host supplies elapsed seconds and optional local pointer coordinates in the unit square. For static artwork leave both at their defaults. See the [gallery source](../crates/bbui/examples/ornament_gallery.rs) for a static example.

## Comparison with Huang’s generator

The reference is [ornalt.dh](https://github.com/LingDong-/dither-sketches/blob/8e7a1cbf91fa9736179eba0953e79dc49867f74a/ornalt.dh). The [Rust planner](../crates/bbui_ornament/src/plan.rs) and [shader](../crates/bbui_ornament/src/ornament.wesl) divide the work.

| Step | BBUI implementation |
| --- | --- |
| Sampling (lines 41–63, 1169–1180) | Test 16 candidates against all prior sites. Huang gives the first tenth weight two. BBUI uses four weights of 3.05, 1.68, 1.20 and 0.88, with extra clearance from the frame for large sites. Squared distance divided by squared weight preserves the ranking. The PRNG and sample count differ. |
| Turn and distance (116–124, 144–165) | Same signed atan2 of cross and dot, and perpendicular distance to the infinite line. |
| Relaxation (483–505, 1236–1251) | Rebuild a second Voronoi diagram over shared corners three times. Move interior corners halfway toward their dual polygon centroid, plus outward displacement proportional to the excess weight per adjacent heavy site, capped at 14.5%. Keep boundary cells fixed and recompute area centroids. |
| Splines (223–334) | The [geometry module](../crates/bbui_ornament/src/geometry.rs) solves the unit-curl Hobby angle system. The shader samples each cubic in 20 steps. BBUI uses visited corners as knots, limits extreme handles and starts a new spline at each side branch. |
| Routing (388–481) | Start at an unassigned heavy cell. Follow unvisited neighbors with signed turns strictly between −45° and 90° at default Branching. End at a forward-facing heavy site when possible. Restart at interior forks before starting a new tree. BBUI excludes rectangle boundary vertices. |
| Placement (507–539, 1305–1345) | Reserve the largest forward-facing free cell for a terminal bud. Prefer long leaf diagonals passing near the centroid, then fit the two margins independently. Short stalks connect edge midpoints to the smoothed curve. |
| Terminals and buds (786–913) | Check both ends of the graph for an available neighboring cell. Draw split buds, a fan of three petals or a colored center framed by paired sepals. Where no cell fits, BBUI tapers the free tip and curves it away from the straight edge. Circuit keeps its squared routing. |
| Fan petals (914–995) | Cast 32 forward rays, discard short rays and trim the outer pair when possible. Shuffle the survivors per seed and cell, then draw up to eight in order. Later petals receive a shorter reach. BBUI falls back to the longest ray for an empty set and renders narrow fans as buds. |
| Radial petals (996–1160) | Sample 12 directions around a point 90% of the way to the centroid. Mix each ray length with the mean and shorten foreground petals on the broad variant. Cap the reach to stay inside the sampled boundary. |
| Leaf outlines | The scalloped and three-lobed leaves adapt Huang’s `make_leaf02` and `make_leaf03` to fitted margins. The inward curl and overlapping fold are BBUI variations. |
| Stamens | Scatter eight or twelve seeded tips around each flower center. The shader draws the filaments and anthers after the petals open. BBUI mixes flower styles per cell and draws this detail above the petals. |

Run `cargo test -p bbui_ornament` for metric fixtures, partition and timing checks. These are independent numerical checks. The Dither program was not executed for pixel comparison.

For resizable panels, call `material.updated_for_size(settings, Vec2::new(rect.width, rect.height))` with the measured layout size. Wider panels get more cells at the same density, up to 160 cells. Changing only the scale reuses the geometry. The planner supports aspect ratios from 1:2 to 6:1 and densities up to 10.5. Fixed plans default to 856 × 616. The shader centers a mismatched plan and scales it uniformly. The shader searches the site and corner arrays per pixel. Illuminated masks a capital B after layout. Arbitrary outline packing and guaranteed collision avoidance remain outside this implementation.
