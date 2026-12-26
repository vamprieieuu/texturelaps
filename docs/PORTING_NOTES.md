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

- Smart Pre-Render now checks out input layer index 0 with positive checkout ID 1, requests ARGB, and explicitly initializes both `result_rect` and `max_result_rect` from the source `PF_CheckoutResult`. The effect does not expand pixels, so it inherits the source bounds and leaves `solid` false.
- Smart Render uses the same checkout ID 1 for `checkout_layer_pixels` and `checkin_layer_pixels`, validates pixel formats, checks the layer buffers and checks pixels back in on all paths.
- The engine works on a float alpha plane. The adapter copies the source layer into the output first and writes back only alpha. This preserves original RGB/HDR samples and avoids reducing 16/32-bpc alpha to 8-bit.
- ARGB 8-, 16- and 32-bpc source formats are supported by explicit alpha conversion; non-finite float alpha is sanitized. PSD pattern textures remain 8-bit because that is the original resource format.
- Row stride, negative row bytes, origin offsets, dimension multiplication and maximum frame allocations are bounded to 10,485,760 pixels (enough for 3840×2160 UHD) to avoid pathological memory use on low-memory systems.
- Native C++ catches exceptions at the exported C ABI boundary. Embedded patterns become immutable after initialization.

## After Effects adapter audit against VHS.M

The native adapter now follows the same plug-in lifecycle shape as VHS.M:

- The effect macro uses Plugin + Sequence + ParamID with a real, non-zero-sized sequence type rather than the unit type.
- The initial comparison against VHS.M exposed an important omission in both adapters: their SmartFX command handlers handled `SmartRender` but not `SmartPreRender`. Texturelabs now fills the required output rectangles and performs the matching input checkout rather than inheriting that omission.
- Sequence::render is the safe classic Render fallback and copies the input layer to the output.
- Sequence::handle_command owns SmartRender: checkout input, checkout output, validate pixel formats, copy the input frame, process alpha, then check input pixels back in even if processing returns an error.
- Global setup owns parameter construction and the About message. The pinned after-effects revision is 0e0b197, with bundled bindings and the same PiPL build mechanism used by VHS.M.
- ARGB 8/16/32f formats are handled explicitly. RGB samples are copied unchanged; only alpha is transformed. Negative rowbytes, row stride and per-row buffer bounds are checked.
- Threaded rendering / Multi-Frame Rendering is deliberately not advertised. The adapter has not been validated under AE concurrent render scheduling, so claiming thread-safe MFR would be unsafe.

Windows x64 CI validation completed on 2026-12-26:
- GitHub Actions run 51970813029 (Build, conclusion success).
- CMake native engine build, smoke test, all 31 embedded-pattern checks and 70 Style/Fade combinations passed.
- Rust workspace tests passed.
- The resulting PE is x64 and exports EffectMain and PluginDataEntryFunction2.
- The single raw Release asset is Texturelabs.Distressor.aex (16,914,432 bytes; SHA-256 91e4f791d66b6351bbe0cd2b0c67d04c67e5cde64388ad6ca2b94c4c44633f44).

This validates compilation and the tested engine paths. It is not an After Effects host launch test. The plug-in has not yet been loaded in AE 23 on a real host.

## Resource fidelity audit

The repository currently embeds 31 compact WebP pattern channels. They are not byte-identical to the original PSD resources: the WebP images are downscaled to 70% linear dimensions and encoded with lossy compression. The repository does not currently track the original PSD files or the 31 lossless PNG channel extracts.

The extracted PNGs are preserved separately in the prepared lossless pattern bundle. Their manifest carries source PSD names, Photoshop resource names/GUIDs, dimensions and channel hashes. Replacing compact WebP with those PNGs would make the embedded pattern pixels exact, but would increase the AEX size and still would not make the rendering algorithm itself pixel-identical to Photoshop.

## Known parity and host-test gaps

- No Photoshop-generated golden render set exists yet. To prove parity, capture reference outputs from the original Distressor v1.0.7 for all 14 Styles x 5 Fade Styles, default and boundary values, transparency edges, scale/rotation, masks, and 8/16/32-bpc documents.
- Shape Choker is not parity-complete. The native output is finally multiplied by the original alpha, and zero-alpha source pixels are cleared in the inner pass. Consequently, negative Choker cannot create opaque pixels outside the original silhouette, unlike an expanding choke operation.
- Hard Mix is currently calculated into a local value and then discarded. It does not participate in the output mask. The original Photoshop Pattern Fill uses Hard Mix plus Blend Range.
- Shape Melt currently uses a box-blur approximation, not the original pair of zero-distance drop-shadow layers and their rasterize/transform sequence.
- misfire is approximated by a secondary texture sample/attenuation rather than duplicating, rotating and merging the distress layer.
- Fade uses interpolated scalar attenuation. It does not yet reproduce the original Normal/Darken/Multiply pattern layer, Blend Range, and 50% white 5-pixel Inner Glow exactly.
- Photoshop Shape Burst gradient, layer-style choke/blur kernels, rasterization/interpolation, Smart Object transforms and group merge order still need to be reproduced and compared against golden renders.

Do not describe the current implementation as 100% visually identical until those gaps are resolved and the parity suite passes.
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


## TextureLaps combined-engine update

The single Effect Controls entry is displayed as **TextureLaps** under the **TextureLaps** category. Its groups are ordered Distressor first and Retratone second. The internal match name intentionally remains `Texturelabs Distressor` so existing Distressor projects continue to resolve to the same effect identity.

Distressor now has a separate full-colour pass. The engine applies the selected PSD-derived outer/inner pattern channels as a visible print/ink texture to RGB and also retains its alpha-shape distress pass. `Texture Strength` adjusts the RGB texture contribution independently from Shape Distress. This addresses the earlier alpha-only output that looked almost unchanged on opaque footage.

Retratone v1.0.5 is integrated as a second native renderer in the same AEX. It exposes dot, line, broken-line, cross-line, wave, fan-dot, solid-colour and smooth-colour modes; plate angles; four editable ink colours; CMYK-like plate coverage; Color Match/Tint mode; dust/scratches; and plate drift. Its group is below Distressor and is disabled by default.

Both colour engines process unpremultiplied float RGBA internally. The AE adapter converts ARGB8/16/32f host buffers, carries alpha, restores premultiplication, and preserves source bit depth subject to each format's range. The RGBA engines are deterministic for a given input frame and parameters. Retratone's screen functions are native mathematical reconstructions, not Adobe Photoshop's exact proprietary rasterization/blend stack.

The original SmartFX bounds fix remains: Smart Pre-Render checks out layer 0 using checkout ID 1 and explicitly sets both `result_rect` and `max_result_rect`; Smart Render uses the same checkout ID and checks it in afterward.


## Retratone v1.0.5 — 100 built-in presets

The original Retratone package supplied in the working library contains
`presets-default.json` with exactly 100 named records. Their original 28-field
comma-delimited values have been carried into `plugin/src/retratone_presets.rs`
without regenerating or normalizing the source values. The native popup
contains Custom followed by those 100 names in the original order; selecting a
built-in preset replaces the full 37-float renderer state, while Custom uses
the effect controls directly.

The source's pattern IDs are sparse settings-map identifiers, not the native
popup positions. The port maps printdots=17, posdots=0, negdots=21, lines=1,
brokenlines=20, crosslines=16, waves=18, brokenwaves=2, crosswaves=19,
fandots=3, negfandots=23, nonepattern=4, and nonepatternsmooth=22 to native
modes 0 through 12. Original angle IDs 9..14 map to the six source angles
0°, 22.5°, 30°, 45°, 60°, and 90°. Ink enables are stored in source order
B/C/A/D and remapped to native A/B/C/D; source colors and all four tint
positions are retained.

The source package's `data-value` metadata confirms pattern-scale factors:
dots=2.0, lines=1.96, waves=2.7, fan dots=3.4, and no-pattern modes=2.5.
The native renderer already uses these mode-specific multipliers.

The new automated tests enforce all 100 names are nonempty and unique, every
record has 28 fields, every record decodes, and the original sparse pattern
IDs are mapped to the expected native pattern indices.

Parity boundary: the source Photoshop implementation is a multi-layer UXP
`batchPlay` workflow (separate ink layers, Photoshop halftone/shape layer
styles, blend-if ranges, rasterization, knockout groups, and image-processing
steps). The supplied Retratone package does not include its referenced PSD
pattern folder, and After Effects returns one composited frame from this AEX.
The native mathematical renderer and presets now reproduce the exposed source
settings, but pixel-identical Photoshop output and four independently editable
AE timeline layers are not claimed. Those require source pattern PSDs and
Photoshop golden renders for side-by-side parity testing.
