# Distressor v1.0.7 reverse-port notes

## Scope and source preservation

Only Distressor v1.0.7 is in this port. The supplied original folder is kept intact under `source/Distressor_v1.0.7/`; generated native assets are separate from those originals. No attempt is made to run Photoshop UXP or `batchPlay` from After Effects.

## Recovered controls

The source UI defines these controls in this order:

| Index | Control | Values | Default |
|---:|---|---:|---:|
| 0 | Distress Style | 14 named choices | Grainy |
| 1 | Scale | 25–300 | 100 |
| 2 | Shape Melt | 0–100 | 25 |
| 3 | Shape Distress | 0–100 | 50 |
| 4 | Shape Choker | -20–20 | 0 |
| 5 | Inner Distress | 0–100 | 50 |
| 6 | Inner Edge Size | 0–100 | 10 |
| 7 | Fade Amount | 0–100 | 25 |
| 8 | Fade Style | Print, Grunge, Grain, Dust, Paint | Print |
| 9 | Random Seed | 0–25 | 0 |

Distress Style choices: Grainy, Rolled, Stamp, Rough, Perlin, Block, Press, Vintage, News, Spray, Inked, Copier, Weather and Halftone.

## PSD pattern extraction

The source PSD files store named Photoshop Pattern resources in tagged Layer & Mask Information blocks (`Patt` / `Pat2` / `Pat3`). They are not merely flattened previews. The extractor reads the resource header, pattern ID/name, dimensions, channel list, per-channel compression and pixel depth. All 19 supplied PSDs contain 31 usable named grayscale pattern channels in total. The extracted channels in this set are 8-bit and stored in one written channel each; source compression encountered was RAW and PackBits RLE. No generated/noise substitutes were used for the 31 extracted textures.

The PNG manifest records each pattern's source PSD, Photoshop resource name and GUID, dimensions, original decompressed channel SHA-256, and output PNG SHA-256. Both `Inner` and `Outer` resources from a PSD are stored separately where present.

## Recovered Photoshop processing stages

The JavaScript is an orchestration layer around Photoshop actions, not a portable per-pixel shader. The following operations are explicit in the UXP `batchPlay` calls:

1. Read the two selected PSD files (Distress Style and Fade Style) and the existing Photoshop layer/effect state.
2. Build a temporary process group from the selected Smart Object / shape and preserve its transforms and mask/filter state.
3. Create a Distress Shape group using a black Solid Fill and a centered Gradient Frame Effect with `gradientType: shapeburst`; its three grayscale stops are white, gray and black. The gray stop location is `2048 - 12 * adjustedShapeChoker`.
4. Build a Melt Shape group from zero-distance white and black drop shadows. Both use blur/choke parameters derived from Shape Melt and the input Scale; the group is rasterized and transformed to 200%.
5. Apply selected PSD Pattern Fill resources in Hard Mix mode, at a scale of `2 * effectScale` (with a separate `2 / 1.5` branch for one inner pass), with seed-derived phase offsets. Blend Range settings restrict which source luminance values are affected.
6. For styles with `misfire`, duplicate and rotate the generated distress layer using the seed's selected rotation, then merge it into the distress group.
7. Build an inner-distress layer with Solid Fill, white Inner Shadow, then apply the selected inner PSD pattern through Hard Mix. Additional inner-edge effects include Inner Glow and Inner Shadow with fixed choke/blur settings.
8. Build Fade from the selected fade PSD pattern, using normal blend for Fade 0–40, Darken for 40–70, and Multiply for 70–100. Fade layer scale remains 100%; its pattern phase is seeded separately. The fade layer also receives a 50% white Inner Glow (5 px blur).
9. Merge the temporary processing group and restore the original Smart Object transform, visibility, filters and user mask.

The seed table, style-specific inner thresholds, shape amount, midpoints, misfire flags and phase offsets were recovered from the JavaScript and represented in the native engine source. The C++ implementation currently contains a spatial/alpha approximation of these stages; it is not yet a verified implementation of Photoshop's exact blend-range, shape-burst gradient, layer-style rasterization or compositing behavior.

## Native adapter safety

- Smart Render checks out the source pixels and output world, validates pixel formats, checks the layer buffers and checks pixels back in on all paths.
- The engine works on a float alpha plane. The adapter copies the source layer into the output first and writes back only alpha. This preserves original RGB/HDR samples and avoids reducing 16/32-bpc alpha to 8-bit.
- ARGB 8-, 16- and 32-bpc source formats are supported by explicit alpha conversion; non-finite float alpha is sanitized. PSD pattern textures remain 8-bit because that is the original resource format.
- Row stride, negative row bytes, origin offsets, dimension multiplication and maximum frame allocations are bounded to 10,485,760 pixels (enough for 3840×2160 UHD) to avoid pathological memory use on low-memory systems.
- Native C++ catches exceptions at the exported C ABI boundary. Embedded patterns become immutable after initialization.

## Known gaps before an AEX can be called complete

- The Adobe Rust adapter still needs a Windows x64 CI compile and PE/export validation. The CMake DLL test validates the C ABI on the current host, not the Adobe SDK adapter.
- The plugin must be installed and smoke-tested in After Effects 23 (the intended host target).
- The Photoshop-to-native parity suite does not yet exist. Reference renders must cover all 14 Distress Styles, all 5 Fade Styles, default values, control extremes, transparency edges, rotated/non-uniform Smart Objects, masks, and representative 8/16/32-bpc documents.
- Current C++ maths is an approximation of the original Photoshop layer stack. In particular, exact Hard Mix/Blend Range compositing, Photoshop's Gradient Shape Burst, layer-style choke/blur kernels, rasterization/interpolation and layer-group merge order remain to be validated and refined from reference outputs.

Do not describe the current implementation as 100% visually identical until those tests pass.

## Exact style metadata recovered from the source table

The following fields are copied from the JavaScript style records. `outer` and `inner` are indices in the 31-resource manifest order used by `distressor_engine.cpp`.

| Style | Outer index | Inner index | innerLow | innerHigh | shapeAmount | shapeMidpoint | distressMidpoint | misfire | seed offset |
|---|---:|---:|---:|---:|---:|---:|---:|---|---:|
| Grainy | 6 | 7 | 21 | 180 | 100 | 50 | 35 | No | 0 |
| Rolled | 21 | 20 | 3 | 190 | 60 | 50 | 45 | Yes | 1 |
| Stamp | 25 | 26 | 0 | 220 | 100 | 30 | 30 | Yes | 2 |
| Rough | 22 | 22 | 25 | 160 | 80 | 30 | 40 | Yes | 0 |
| Perlin | 16 | 15 | 5 | 245 | 40 | 50 | 32 | No | 0 |
| Block | 1 | 0 | 30 | 210 | 40 | 50 | 50 | No | 0 |
| Press | 18 | 17 | 20 | 215 | 100 | 50 | 28 | Yes | 0 |
| Vintage | 27 | 28 | 18 | 190 | 200 | 30 | 50 | No | 0 |
| News | 12 | 13 | 30 | 160 | 70 | 50 | 70 | No | 0 |
| Spray | 23 | 24 | 0 | 210 | 100 | 50 | 28 | No | 0 |
| Inked | 11 | 10 | 95 | 200 | 100 | 50 | 25 | No | 0 |
| Copier | 3 | 2 | 25 | 180 | 70 | 50 | 25 | No | 0 |
| Weather | 30 | 29 | 10 | 230 | 40 | 50 | 30 | No | 0 |
| Halftone | 9 | 9 | 40 | 200 | 50 | 50 | 26 | No | 0 |

`innerLow` / `innerHigh`, the midpoint remaps, misfire flags and seed offsets are sourced from the JavaScript data table. The outer/inner resource indexes are matched to the named PSD pattern resource GUIDs recorded in `patterns_manifest.json`.
