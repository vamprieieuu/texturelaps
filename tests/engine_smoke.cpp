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
    // Stand-in textures exercise the native cache/render ABI. The separate
    // integration test uploads the PSD-derived pattern channels.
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

    // Every style and fade choice must resolve a valid source-pattern slot.
    for (int style = 0; style < 14; ++style) for (int fade = 0; fade < 5; ++fade) {
        params[0] = static_cast<float>(style);
        params[8] = static_cast<float>(fade);
        auto frame = source;
        assert(texturelabs_distressor_render_alpha(frame.data(), w, h, params.data(), 21) == 1);
    }

    assert(texturelabs_distressor_render_alpha(nullptr, w, h, params.data(), 0) == 0);
    assert(texturelabs_distressor_render_alpha(source.data(), 0, h, params.data(), 0) == 0);
    assert(texturelabs_distressor_render_alpha(source.data(), 4096, 3072, params.data(), 0) == 0);

    // Distressor must add clearly visible RGB texture, not only alter alpha.
    std::vector<float> rgba(static_cast<std::size_t>(w*h*4));
    for (int y=0;y<h;++y) for (int x=0;x<w;++x) {
        const auto i=static_cast<std::size_t>(y*w+x)*4;
        rgba[i]=static_cast<float>(x)/static_cast<float>(w-1);
        rgba[i+1]=static_cast<float>(y)/static_cast<float>(h-1);
        rgba[i+2]=0.45f;
        rgba[i+3]=1.0f;
    }
    const auto rgbaOriginal=rgba;
    std::array<float,11> dist{0,100,25,50,0,50,10,25,0,7,75};
    assert(texturelabs_distressor_render_rgba(rgba.data(),w,h,dist.data(),17)==1);
    std::size_t colorChanged=0;
    for(std::size_t i=0;i<rgba.size();i+=4) {
        for(int c=0;c<3;++c) {
            assert(std::isfinite(rgba[i+static_cast<std::size_t>(c)]));
            assert(rgba[i+static_cast<std::size_t>(c)]>=0.0f&&rgba[i+static_cast<std::size_t>(c)]<=1.0f);
        }
        if(rgba[i]!=rgbaOriginal[i]||rgba[i+1]!=rgbaOriginal[i+1]||rgba[i+2]!=rgbaOriginal[i+2]) ++colorChanged;
    }
    assert(colorChanged>static_cast<std::size_t>(w*h/3));

    // Retratone's four separated ink plates must visibly alter RGB and be deterministic.
    std::array<float,37> retro{{
        0,3,75,50,0,0,60,50,0,0,0,15,0,0,
        0.77f,0.51f,0.28f, 0.62f,0.59f,0.57f, 0.42f,0.64f,0.64f, 0.20f,0.13f,0.13f,
        0.98f,0.92f,0.82f, 1,1,1,1, 76.3f,53.3f,42.6f,13.9f
    }};
    auto retroA=rgbaOriginal, retroB=rgbaOriginal;
    assert(texturelabs_retratone_render_rgba(retroA.data(),w,h,retro.data(),23)==1);
    assert(texturelabs_retratone_render_rgba(retroB.data(),w,h,retro.data(),23)==1);
    assert(retroA==retroB);
    std::size_t retroChanged=0;
    for(std::size_t i=0;i<retroA.size();i+=4) {
        if(retroA[i]!=rgbaOriginal[i]||retroA[i+1]!=rgbaOriginal[i+1]||retroA[i+2]!=rgbaOriginal[i+2]) ++retroChanged;
    }
    assert(retroChanged>static_cast<std::size_t>(w*h/4));

    // Tint mode must honor the four independent ink toggles and thresholds.
    auto tintAll=retro;
    tintAll[5]=1.0f; // Tint
    auto tintResult=rgbaOriginal;
    assert(texturelabs_retratone_render_rgba(tintResult.data(),w,h,tintAll.data(),23)==1);
    auto tintOnlyA=tintAll;
    tintOnlyA[30]=0.0f;
    tintOnlyA[31]=0.0f;
    tintOnlyA[32]=0.0f;
    auto tintAResult=rgbaOriginal;
    assert(texturelabs_retratone_render_rgba(tintAResult.data(),w,h,tintOnlyA.data(),23)==1);
    assert((tintResult!=tintAResult) && "Tint mode must respect A/B/C/D enable toggles");

    std::cout << "TextureLaps full-colour Distressor and Retratone tests passed.\n";
    return 0;
}
