# Eva gallery elevation sample

`khumbu-terrain-256.u16le` is a 256 × 256 row-major elevation grid in whole
meters, stored as little-endian unsigned 16-bit values. The grid covers a
14 km radius around 27.9881° N, 86.9250° E. It is loaded once by the
Topographic Map gallery; BBUI performs no network request while rendering.

The sample was generated with `python3 scripts/eva/prepare_khumbu_dem.py` from
six [Mapzen Terrain Tiles](https://aws.amazon.com/marketplace/pp/prodview-x7vtai3hasf26)
Terrarium tiles at zoom 11 (x 1517–1519, y 857–858). Elevation data for this
region is from SRTM, courtesy of the U.S. Geological Survey. See the
[Mapzen attribution guidance](https://github.com/tilezen/joerd/blob/master/docs/attribution.md).
The script uses the published Eva Topographic Map's geo bounds, Terrarium
decode, and cross-tile bilinear sampling, then rounds to whole meters for a
small deterministic gallery asset.
