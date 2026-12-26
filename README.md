# TextureLaps — native After Effects texture engines

Windows x64 native After Effects effect combining two independent Texturelabs-style print engines inside one effect and one AE category named **TextureLaps**.

## Effect Controls

- **Distressor** — shape distress, edge/melt controls, PSD-derived outer and inner print textures, fade texture, random seed, and Texture Strength. Texture is applied to RGB as ink/paper patterning as well as to the distressed alpha silhouette; this is not an alpha-only mask.
- **Retratone** — halftone and line-screen patterns, plate angles, scale, roughness, brightness/contrast, Color Match or Tint, four ink plates, ink fade/multiply, dust/scratches, plate drift, and alpha/opaque-bottom controls. It is disabled by default and its controls sit below Distressor in the same effect.

The internal effect match name remains `Texturelabs Distressor` to preserve existing Distressor project references. The displayed effect name and category are `TextureLaps`.

## Build and download

GitHub Actions builds the Windows x64 `.aex`, publishes one raw `TextureLaps.aex` Release asset, and uploads an Actions artifact named `TextureLaps-AE-Windows-x64`.

## Compatibility notes

The native engine is CPU-based and supports ARGB 8-, 16-, and 32-bpc worlds. RGB/alpha conversion preserves premultiplication, row stride, negative row bytes, non-zero layer origins, and a bounded 4K-sized working frame. Multi-Frame Rendering is not advertised.

This is a native reconstruction, not a pixel-identical Photoshop implementation. Distressor applies PSD-derived textures to RGB and shape alpha; Retratone renders native dot/line/wave screens and plate separations. Final visual comparison inside After Effects 23 against the original Photoshop/UXP versions remains necessary.
