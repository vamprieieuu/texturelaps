#pragma once
#include <cstddef>
#include <cstdint>

#ifdef _WIN32
#  define TL_EXPORT __declspec(dllexport)
#else
#  define TL_EXPORT __attribute__((visibility("default")))
#endif

extern "C" {
// Pattern data is copied into an immutable process-wide cache. Call once per
// pattern index before the first render. Pixels are 8-bit single-channel L.
TL_EXPORT int texturelabs_distressor_set_pattern(
    int index, int width, int height, const std::uint8_t* pixels, std::size_t length);
TL_EXPORT int texturelabs_distressor_patterns_ready();

// alpha is a tightly packed float alpha plane in [0, 1], modified in place.
// Keeping alpha in float preserves 16/32-bpc After Effects alpha precision.
// Params: style, scale, shape_melt, shape_distress, shape_choker,
//         inner_distress, inner_edge_size, fade_amount, fade_style, seed.
TL_EXPORT int texturelabs_distressor_render_alpha(
    float* alpha, int width, int height, const float* params, int frame_index);
// Full-colour TextureLaps rendering. Frames are packed unpremultiplied RGBA float pixels.
TL_EXPORT int texturelabs_distressor_render_rgba(
    float* rgba, int width, int height, const float* params, int frame_index);
TL_EXPORT int texturelabs_retratone_render_rgba(
    float* rgba, int width, int height, const float* params, int frame_index);
}
