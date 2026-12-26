#include "distressor_engine.hpp"
#ifdef NDEBUG
#undef NDEBUG
#endif
#include <array>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <iostream>
#include <vector>

int main() {
    // Stand-in textures exercise native cache/render ABI. The separate Python
    // integration test uploads all 31 original PSD-derived images.
    for (int id = 0; id < 31; ++id) {
        constexpr int w = 64, h = 64;
        std::vector<std::uint8_t> map(static_cast<std::size_t>(w * h));
        for (int y = 0; y < h; ++y) for (int x = 0; x < w; ++x) {
            const unsigned v = static_cast<unsigned>((x * 13 + y * 37 + id * 19) ^ ((x * y + id * 11) << 1));
            map[static_cast<std::size_t>(y) * w + x] = static_cast<std::uint8_t>(v & 255u);
        }
        assert(texturelabs_distressor_set_pattern(id, w, h, map.data(), map.size()) == 1);
    }
    assert(texturelabs_distressor_patterns_ready() == 1);

    constexpr int w = 96, h = 72;
    std::vector<float> source(static_cast<std::size_t>(w * h), 0.0f);
    for (int y = 0; y < h; ++y) for (int x = 0; x < w; ++x) {
        const float dx = (x - 48) / 31.0f, dy = (y - 36) / 24.0f;
        const bool inside = dx * dx + dy * dy < 1.0f;
        source[static_cast<std::size_t>(y) * w + x] = inside ? 1.0f : 0.0f;
    }
    // Include non-integer alpha samples to verify float preservation.
    source[static_cast<std::size_t>(36) * w + 48] = 0.375f;

    std::array<float, 10> identity{0, 100, 0, 0, 0, 0, 0, 0, 0, 0};
    auto unchanged = source;
    assert(texturelabs_distressor_render_alpha(unchanged.data(), w, h, identity.data(), 0) == 1);
    assert(unchanged == source);

    std::array<float, 10> params{0, 100, 25, 50, 0, 50, 10, 25, 0, 7};
    auto a = source, b = source;
    assert(texturelabs_distressor_render_alpha(a.data(), w, h, params.data(), 17) == 1);
    assert(texturelabs_distressor_render_alpha(b.data(), w, h, params.data(), 17) == 1);
    assert(a == b);
    bool changed = false;
    for (float value : a) {
        assert(std::isfinite(value));
        assert(value >= 0.0f && value <= 1.0f);
    }
    for (std::size_t i = 0; i < a.size(); ++i) changed |= a[i] != source[i];
    assert(changed);

    // Every style and fade choice must resolve a valid original-pattern slot.
    for (int style = 0; style < 14; ++style) for (int fade = 0; fade < 5; ++fade) {
        params[0] = static_cast<float>(style);
        params[8] = static_cast<float>(fade);
        auto frame = source;
        assert(texturelabs_distressor_render_alpha(frame.data(), w, h, params.data(), 21) == 1);
    }

    assert(texturelabs_distressor_render_alpha(nullptr, w, h, params.data(), 0) == 0);
    assert(texturelabs_distressor_render_alpha(source.data(), 0, h, params.data(), 0) == 0);
    // Reject oversized frames before reading or allocating their pixel planes.
    assert(texturelabs_distressor_render_alpha(source.data(), 4096, 3072, params.data(), 0) == 0);
    std::cout << "Distressor native alpha-engine smoke tests passed.\n";
    return 0;
}
