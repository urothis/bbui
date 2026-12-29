# BBUI website release measurements

The website ships one gzip-compressed WebAssembly module. All six former lesson screenshots were removed. The lessons use real BBUI components, including the live world-space projection. The standalone native 3D example is available through Cargo. The reusable Markdown image API still works in applications.

## Results

These are local measurements on Linux Arm64 with Rust 1.99, Chrome 159 and software WebGPU. The baseline is the Pages release of `3683df0`. Both builds were served over localhost, using fresh Chromium launches, touch emulation at 390 × 844 and the same driver. Times run from navigation start and exclude browser launch. They include local transfer, decompression and compilation. They do not predict a particular phone's network or GPU performance.

| Metric | Previous | New |
|---|---:|---:|
| Raw WASM | 132.40 MiB | 31.68 MiB |
| Compressed WASM | 22.03 MiB | 9.64 MiB |
| First canvas GPU submission completed | 2,317 ms | 1,366 ms |
| First successful touch navigation | 3,232 ms | 1,507 ms |
| Motion demo GPU submissions per second | 44 | 44 |

Each timing is the median of three runs. The benchmark taps Get started once the overview has submitted three frames and checks the destination title. It then opens Motion and taps Play transitions. Submission rate measures render work over one second, not physical display refresh. The HTML and JS host are excluded from the WASM byte counts.

### Compiler comparison

All four builds used thin LTO with five Cargo jobs each in concurrent clean target directories. Times include dependency compilation and linking, excluding bindgen and compression. These exploratory builds omitted screenshot data, extra EVA fonts, video decoding and the PBR plugin, before removing the PBR dependency and extra raster formats. They used wasm-bindgen stripping and gzip level 6.

| Rust opt-level | Compile | Download | First GPU frame | Touch navigation | Submissions/s |
|---|---:|---:|---:|---:|---:|
| 2 | 5m 51s | 15.73 MiB | 1,405 ms | 1,596 ms | 44 |
| 3 | 6m 04s | 16.09 MiB | 1,475 ms | 1,605 ms | 43 |
| s | 5m 22s | 12.61 MiB | 1,403 ms | 1,534 ms | 43 |
| z | 4m 42s | 11.30 MiB | 1,411 ms | 1,563 ms | 44 |

### Final dependency set with Rust z and Binaryen 130

| wasm-opt | gzip 9 | libdeflate 12 | First GPU frame | Touch navigation | Submissions/s |
|---|---:|---:|---:|---:|---:|
| -O3 | 10.19 MiB | 9.76 MiB | 1,418 ms | 1,543 ms | 44 |
| -Os | 10.15 MiB | 9.73 MiB | 1,393 ms | 1,518 ms | 44 |
| -Oz | 10.06 MiB | 9.64 MiB | 1,366 ms | 1,507 ms | 44 |

The smallest output won. The timing differences between Binaryen passes are small enough to be run-to-run noise. Binaryen writes the final function index map before dropping debug names. Only the Pages workflow artifact retains the map. Both compressors produce standard gzip. The Pages host sends a static file and the existing loader can stream it directly through DecompressionStream. The test browser rejected both Brotli format names in this API. Shipping another decoder or another module would add work and complexity.

## Feature choices

- BBUI keeps `media` and `pbr` enabled by default. Its media feature includes the asset plugin and widget file previews. The site enables `terminal` with defaults off. The Assistant's SVG and diagram path remains available.
- `bbui_media` enables `video` and `raster-formats` by default. Video includes VP8, H.264, container handling and the Bevy media asset pipeline. Still image codecs also depend on Cargo feature unification. GIF and SVG remain available in minimal builds.
- EVA enables `terrain` and `full-fonts` by default. The site keeps Barlow Condensed Bold, Shippori Mincho and Geist for the hex field. Shared interface, symbol fallback and terminal fonts keep their glyph coverage.
- Build only `bbui_site` for release. A workspace build unifies features with the full native applications.

## Reproduce and monitor

Follow [site setup](site.md) and run the following with the local server active and Playwright Core on NODE_PATH.

```sh
python3 scripts/site_size.py
BBUI_SWIFTSHADER=1 RUNS=3 node scripts/bench_site.cjs
node scripts/test_site.cjs --phone
node scripts/test_site.cjs --desktop
```

The build checks the final package for one WASM module, debug metadata, common embedded image headers and Markdown images. Raw and compressed ceilings are 36 and 11 MiB. CI compares the payload against deployed main if reachable and reports the largest code contributors by the first Rust crate in each final function symbol. Shared generics limit attribution accuracy. The workflow retains the symbol map and JSON totals separately for 14 days. Timing is informational because hosted runner performance varies.
