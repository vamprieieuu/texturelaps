#include "distressor_engine.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <limits>
#include <mutex>
#include <numeric>
#include <vector>

namespace {
constexpr int kPatternCount = 31;
constexpr float kPi = 3.14159265358979323846f;

struct Texture {
    int width = 0;
    int height = 0;
    std::vector<std::uint8_t> pixels;
    bool valid() const noexcept {
        return width > 0 && height > 0 &&
               pixels.size() == static_cast<std::size_t>(width) * static_cast<std::size_t>(height);
    }
};

std::array<Texture, kPatternCount> g_patterns;
std::mutex g_patterns_mutex;
bool g_patterns_ready = false;

struct StyleInfo {
    int outer;
    int inner;
    int inner_low;
    int inner_high;
    int shape_amount;
    int shape_midpoint;
    int distress_midpoint;
    int misfire;
    int phase_offset;
};

// Recovered from the Distressor 1.0.7 UI-side style table.
constexpr std::array<StyleInfo, 14> kStyles{{
    { 6,  7,  21, 180, 100, 50, 35, 0, 0}, // grainy
    {21, 20,   3, 190,  60, 50, 45, 1, 1}, // rolled
    {25, 26,   0, 220, 100, 30, 30, 1, 2}, // stamp
    {22, 22,  25, 160,  80, 30, 40, 1, 0}, // rough
    {16, 15,   5, 245,  40, 50, 32, 0, 0}, // perlin
    { 1,  0,  30, 210,  40, 50, 50, 0, 0}, // block
    {18, 17,  20, 215, 100, 50, 28, 1, 0}, // press
    {27, 28,  18, 190, 200, 30, 50, 0, 0}, // vintage
    {12, 13,  30, 160,  70, 50, 70, 0, 0}, // news
    {23, 24,   0, 210, 100, 50, 28, 0, 0}, // spray
    {11, 10,  95, 200, 100, 50, 25, 0, 0}, // inked
    { 3,  2,  25, 180,  70, 50, 25, 0, 0}, // copier
    {30, 29,  10, 230,  40, 50, 30, 0, 0}, // weather
    { 9,  9,  40, 200,  50, 50, 26, 0, 0}, // halftone
}};

struct SeedInfo { int phase; int rotation; };
constexpr std::array<SeedInfo, 29> kSeeds{{
    {0, -5}, {1234, 5}, {789, -5}, {2048, 2}, {432, -2}, {1600, 3},
    {745, -6}, {1024, 1}, {198, -1}, {512, 2}, {1364, -7}, {20, -2},
    {943, 7}, {1789, 6}, {602, -5}, {2014, 1}, {273, -4}, {890, 9},
    {1632, 6}, {1098, -4}, {512, 0}, {789, -3}, {432, 6}, {1357, -8},
    {2048, -2}, {567, 5}, {1990, -7}, {212, -4}, {900, 1}
}};

inline float clamp01(float v) noexcept { return std::clamp(v, 0.0f, 1.0f); }
inline float smoothstep(float a, float b, float x) noexcept {
    if (a == b) return x < a ? 0.0f : 1.0f;
    float t = clamp01((x - a) / (b - a));
    return t * t * (3.0f - 2.0f * t);
}
inline float lerp(float a, float b, float t) noexcept { return a + (b - a) * t; }

float sample_texture(const Texture& t, float u, float v) noexcept {
    if (!t.valid()) return 0.5f;
    // Photoshop pattern fills repeat (tile); wrap coordinates before bilinear sampling.
    u = std::fmod(u, static_cast<float>(t.width));
    v = std::fmod(v, static_cast<float>(t.height));
    if (u < 0.0f) u += static_cast<float>(t.width);
    if (v < 0.0f) v += static_cast<float>(t.height);
    const int x0 = static_cast<int>(std::floor(u));
    const int y0 = static_cast<int>(std::floor(v));
    const int x1 = (x0 + 1) % t.width;
    const int y1 = (y0 + 1) % t.height;
    const float fx = u - static_cast<float>(x0);
    const float fy = v - static_cast<float>(y0);
    const auto at = [&t](int x, int y) -> float {
        return static_cast<float>(t.pixels[static_cast<std::size_t>(y) * t.width + x]) / 255.0f;
    };
    const float a = lerp(at(x0,y0), at(x1,y0), fx);
    const float b = lerp(at(x0,y1), at(x1,y1), fx);
    return lerp(a,b,fy);
}

void chamfer_distance(const std::vector<std::uint8_t>& mask, int w, int h,
                      bool distance_to_inside, std::vector<float>& out) {
    constexpr float kDiag = 1.41421356237f;
    constexpr float kInf = 1.0e6f;
    out.resize(mask.size());
    for (std::size_t i=0; i<mask.size(); ++i) {
        const bool inside = mask[i] >= 128;
        out[i] = ((distance_to_inside && inside) || (!distance_to_inside && !inside)) ? 0.0f : kInf;
    }
    for (int y=0; y<h; ++y) for (int x=0; x<w; ++x) {
        const std::size_t i=static_cast<std::size_t>(y)*w+x;
        float d=out[i];
        if (x>0) d=std::min(d,out[i-1]+1.0f);
        if (y>0) d=std::min(d,out[i-w]+1.0f);
        if (x>0&&y>0) d=std::min(d,out[i-w-1]+kDiag);
        if (x+1<w&&y>0) d=std::min(d,out[i-w+1]+kDiag);
        out[i]=d;
    }
    for (int y=h-1; y>=0; --y) for (int x=w-1; x>=0; --x) {
        const std::size_t i=static_cast<std::size_t>(y)*w+x;
        float d=out[i];
        if (x+1<w) d=std::min(d,out[i+1]+1.0f);
        if (y+1<h) d=std::min(d,out[i+w]+1.0f);
        if (x+1<w&&y+1<h) d=std::min(d,out[i+w+1]+kDiag);
        if (x>0&&y+1<h) d=std::min(d,out[i+w-1]+kDiag);
        out[i]=d;
    }
}

void box_blur(const std::vector<float>& src, std::vector<float>& dst, int w, int h, int radius) {
    if (radius <= 0) { dst = src; return; }
    radius = std::min(radius, 32);
    std::vector<float> temp(src.size(), 0.0f);
    const int diameter = radius*2+1;
    for (int y=0; y<h; ++y) {
        float sum=0.0f;
        for (int x=-radius; x<=radius; ++x) sum += src[static_cast<std::size_t>(y)*w+std::clamp(x,0,w-1)];
        for (int x=0; x<w; ++x) {
            temp[static_cast<std::size_t>(y)*w+x] = sum / static_cast<float>(diameter);
            const int remove_x=std::clamp(x-radius,0,w-1);
            const int add_x=std::clamp(x+radius+1,0,w-1);
            sum += src[static_cast<std::size_t>(y)*w+add_x] - src[static_cast<std::size_t>(y)*w+remove_x];
        }
    }
    dst.assign(src.size(),0.0f);
    for (int x=0; x<w; ++x) {
        float sum=0.0f;
        for (int y=-radius; y<=radius; ++y) sum += temp[static_cast<std::size_t>(std::clamp(y,0,h-1))*w+x];
        for (int y=0; y<h; ++y) {
            dst[static_cast<std::size_t>(y)*w+x] = sum / static_cast<float>(diameter);
            const int remove_y=std::clamp(y-radius,0,h-1);
            const int add_y=std::clamp(y+radius+1,0,h-1);
            sum += temp[static_cast<std::size_t>(add_y)*w+x] - temp[static_cast<std::size_t>(remove_y)*w+x];
        }
    }
}

float remap_midpoint(float value, float midpoint) noexcept {
    value = std::clamp(value,0.0f,100.0f);
    return value > 50.0f
        ? ((value-50.0f)/50.0f)*(100.0f-midpoint)+midpoint
        : (value/50.0f)*midpoint;
}

struct Params {
    int style=0; float scale=100.0f; float melt=25.0f; float distress=50.0f;
    float choker=0.0f; float inner=50.0f; float edge=10.0f;
    float fade=25.0f; int fade_style=0; int seed=0;
};

Params read_params(const float* p) noexcept {
    Params v;
    if (!p) return v;
    const auto bounded = [p](int index, float lo, float hi, float fallback) noexcept {
        const float value = p[index];
        return std::isfinite(value) ? std::clamp(value, lo, hi) : fallback;
    };
    v.style = static_cast<int>(std::lround(bounded(0, 0.0f, 13.0f, 0.0f)));
    v.scale = bounded(1, 25.0f, 300.0f, 100.0f);
    v.melt = bounded(2, 0.0f, 100.0f, 25.0f);
    v.distress = bounded(3, 0.0f, 100.0f, 50.0f);
    v.choker = bounded(4, -20.0f, 20.0f, 0.0f);
    v.inner = bounded(5, 0.0f, 100.0f, 50.0f);
    v.edge = bounded(6, 0.0f, 100.0f, 10.0f);
    v.fade = bounded(7, 0.0f, 100.0f, 25.0f);
    v.fade_style = static_cast<int>(std::lround(bounded(8, 0.0f, 4.0f, 0.0f)));
    v.seed = static_cast<int>(std::lround(bounded(9, 0.0f, 25.0f, 0.0f)));
    return v;
}

int fade_pattern(int style) noexcept {
    // PSD-embedded pattern resource indices: Print, Grunge, Grain, Dust, Paint.
    constexpr int kFadeIds[5] = {19,8,5,4,14};
    return kFadeIds[std::clamp(style,0,4)];
}

} // namespace

extern "C" int texturelabs_distressor_set_pattern(int index, int width, int height,
                                                    const std::uint8_t* pixels, std::size_t length) {
    if (index < 0 || index >= kPatternCount || width <= 0 || height <= 0 || !pixels) return 0;
    const std::size_t w=static_cast<std::size_t>(width), h=static_cast<std::size_t>(height);
    if (w > 16384 || h > 16384 || w > std::numeric_limits<std::size_t>::max()/h || w*h != length) return 0;
    try {
        Texture t; t.width=width; t.height=height; t.pixels.assign(pixels,pixels+length);
        std::lock_guard<std::mutex> lock(g_patterns_mutex);
        if (g_patterns_ready) return 0; // Assets become immutable once fully installed.
        g_patterns[static_cast<std::size_t>(index)] = std::move(t);
        g_patterns_ready = std::all_of(g_patterns.begin(),g_patterns.end(),[](const Texture& x){return x.valid();});
        return 1;
    } catch (...) { return 0; }
}

extern "C" int texturelabs_distressor_patterns_ready() {
    std::lock_guard<std::mutex> lock(g_patterns_mutex);
    return g_patterns_ready ? 1 : 0;
}

extern "C" int texturelabs_distressor_render_alpha(float* alpha, int width, int height,
                                                     const float* values, int frame_index) {
    try {
    if (!alpha || width <= 0 || height <= 0 || width > 32768 || height > 32768) return 0;
    const std::size_t w=static_cast<std::size_t>(width), h=static_cast<std::size_t>(height);
    if (w > std::numeric_limits<std::size_t>::max()/h || w*h > std::numeric_limits<std::size_t>::max()/4) return 0;
    const std::size_t count=w*h;
    if (count > 10u * 1024u * 1024u) return 0;
    Params p=read_params(values);
    if (p.melt==0.0f && p.distress==0.0f && p.choker==0.0f && p.inner==0.0f && p.fade==0.0f) return 1;
    const StyleInfo& style=kStyles[static_cast<std::size_t>(p.style)];

    // Snapshot immutable pattern buffers while holding the lock only briefly.
    // The normal plug-in path initializes them once and then performs reads only.
    std::array<const Texture*,kPatternCount> patterns{};
    {
        std::lock_guard<std::mutex> lock(g_patterns_mutex);
        if (!g_patterns_ready) return 0;
        for (int i=0;i<kPatternCount;++i) patterns[static_cast<std::size_t>(i)] = &g_patterns[static_cast<std::size_t>(i)];
    }
    const Texture& outer=*patterns[static_cast<std::size_t>(style.outer)];
    const Texture& inner=*patterns[static_cast<std::size_t>(style.inner)];
    const Texture& fade=*patterns[static_cast<std::size_t>(fade_pattern(p.fade_style))];
    if (!outer.valid()||!inner.valid()||!fade.valid()) return 0;

    std::vector<std::uint8_t> shape_mask(count);
    std::vector<float> in_dist, out_dist, mask_f(count), blurred;
    bool any_opaque=false, any_transparent=false;
    for (std::size_t i=0;i<count;++i) {
        if (!std::isfinite(alpha[i])) alpha[i] = 0.0f;
        alpha[i] = clamp01(alpha[i]);
        shape_mask[i] = static_cast<std::uint8_t>(std::lround(alpha[i] * 255.0f));
        any_opaque |= alpha[i] > 0.0f;
        any_transparent |= alpha[i] < 1.0f;
    }
    if (!any_opaque) return 1;
    if (!any_transparent && p.distress<=0.0f && p.inner<=0.0f && p.fade<=0.0f && p.choker==0.0f) return 1;

    chamfer_distance(shape_mask,width,height,false,in_dist);  // distance from opaque pixels to exterior
    chamfer_distance(shape_mask,width,height,true,out_dist);  // distance from transparent pixels to interior

    const int seed=p.seed;
    const SeedInfo seed0=kSeeds[static_cast<std::size_t>(std::clamp(seed+style.phase_offset,0,28))];
    const SeedInfo seed1=kSeeds[static_cast<std::size_t>(std::clamp(seed+1,0,28))];
    const float angle = static_cast<float>(seed0.rotation) / 5.0f * (p.distress/100.0f) *
                        lerp(0.5f,1.5f,(p.scale-25.0f)/275.0f);
    const float rad=angle*kPi/180.0f, cs=std::cos(rad), sn=std::sin(rad);
    const float pattern_scale=std::max(0.05f,(p.scale*2.0f)/100.0f);
    const float style_amount=static_cast<float>(style.shape_amount)/100.0f;
    const float shape_level=remap_midpoint(p.distress,static_cast<float>(style.shape_midpoint))/100.0f;
    const float inner_level=remap_midpoint(p.inner,static_cast<float>(style.distress_midpoint))/100.0f;
    const float inner_low=(255.0f-static_cast<float>(style.inner_low))/255.0f;
    const float inner_high=(255.0f-static_cast<float>(style.inner_high))/255.0f;
    const float inner_threshold=lerp(inner_low,inner_high,inner_level);

    // Photoshop's original scale is expressed as a percent; the embedded PSD
    // pattern-fill effects used 2x scaling for the main Distress Shape group.
    const float tex_scale_x=static_cast<float>(outer.width)/(std::max(1.0f,static_cast<float>(width))*pattern_scale);
    const float tex_scale_y=static_cast<float>(outer.height)/(std::max(1.0f,static_cast<float>(height))*pattern_scale);
    const float inner_scale_x=static_cast<float>(inner.width)/(std::max(1.0f,static_cast<float>(width))*pattern_scale);
    const float inner_scale_y=static_cast<float>(inner.height)/(std::max(1.0f,static_cast<float>(height))*pattern_scale);
    const float fade_scale_x=static_cast<float>(fade.width)/(std::max(1.0f,static_cast<float>(width))*(p.scale/100.0f));
    const float fade_scale_y=static_cast<float>(fade.height)/(std::max(1.0f,static_cast<float>(height))*(p.scale/100.0f));
    const float phase_x=static_cast<float>(seed0.phase);
    const float phase_y=static_cast<float>(seed1.phase);
    const float melt_radius=(p.melt/325.0f)*(p.scale/100.0f)*1.5f;
    const float choker=p.choker>10.0f ? 10.0f+3.0f*(p.choker-10.0f) : p.choker;
    const float edge_radius=(p.edge/100.0f)*(p.scale/100.0f)*24.0f;
    const float max_displacement=(1.0f+style_amount*2.5f)*(0.15f+shape_level*2.2f);
    const float shape_opacity=clamp01(p.distress/100.0f);
    const float inner_opacity=clamp01(p.inner/100.0f);

    // Build the distressed alpha mask using signed-distance displacement. This
    // mirrors the Photoshop chain's Pattern Fill -> Hard Mix -> mask/edge work,
    // while retaining the original image's colour channels.
    for (int y=0;y<height;++y) for (int x=0;x<width;++x) {
        const std::size_t i=static_cast<std::size_t>(y)*width+x;
        const float cx=(static_cast<float>(x)-width*0.5f);
        const float cy=(static_cast<float>(y)-height*0.5f);
        const float rx=(cx*cs-cy*sn)+width*0.5f;
        const float ry=(cx*sn+cy*cs)+height*0.5f;
        const float u=rx*tex_scale_x+phase_x;
        const float v=ry*tex_scale_y+phase_y;
        const float n=sample_texture(outer,u,v);
        const float hard_mix=(n + alpha[i] >= 1.0f) ? 1.0f : 0.0f;
        const float signed_distance = alpha[i] >= 0.5f ? in_dist[i] : -out_dist[i];
        const float displacement=(n-0.5f)*max_displacement*shape_opacity*2.0f*style_amount;
        const float melt=sample_texture(outer,u*0.22f+seed1.phase,v*0.22f+seed0.phase)-0.5f;
        const float d=signed_distance + displacement + melt*melt_radius*1.7f - choker*0.5f;
        float mask=smoothstep(-0.75f,0.75f,d);
        if (style.misfire && p.distress>0.0f) {
            const float m2=sample_texture(outer,u+1000.0f,v+1000.0f);
            const float misfire=smoothstep(0.62f,0.92f,m2)*shape_opacity*0.12f;
            mask*=1.0f-misfire;
        }
        // Keep the original sub-pixel alpha transition rather than binarizing it.
        mask=lerp(mask,alpha[i],0.18f);
        mask_f[i]=clamp01(mask);
        (void)hard_mix;
    }

    // Shape Melt is implemented as the same soft edge expansion/softening
    // response used by the source's layered white/black zero-distance shadows.
    if (melt_radius>0.05f) {
        box_blur(mask_f,blurred,width,height,static_cast<int>(std::round(melt_radius)));
        const float melt_mix=clamp01(p.melt/100.0f)*0.38f;
        for (std::size_t i=0;i<count;++i) mask_f[i]=lerp(mask_f[i],blurred[i],melt_mix);
    }

    // Interior pattern, edge choke and style-specific inner thresholds.
    for (int y=0;y<height;++y) for (int x=0;x<width;++x) {
        const std::size_t i=static_cast<std::size_t>(y)*width+x;
        if (alpha[i]<=0.0f) { mask_f[i]=0.0f; continue; }
        const float iu=static_cast<float>(x)*inner_scale_x+phase_x+seed0.phase*0.37f;
        const float iv=static_cast<float>(y)*inner_scale_y+phase_y+seed1.phase*0.37f;
        const float n=sample_texture(inner,iu,iv);
        const float local_distance=in_dist[i];
        float inner_damage=smoothstep(inner_threshold-0.10f,inner_threshold+0.10f,n);
        // The edge-size control confines the internal texture to an edge band,
        // matching the native source's inner-shadow choke/blur controls.
        const float edge_band=edge_radius>0.01f ? (1.0f-smoothstep(edge_radius,edge_radius+2.0f,local_distance)) : 1.0f;
        const float damage=inner_damage*inner_opacity*(0.20f+0.80f*edge_band);
        mask_f[i]*=(1.0f-damage*0.52f);
    }

    // Fade amount has three source-defined blend-mode ranges: normal 0..40,
    // darken 40..70, and multiply 70..100. All ranges are continuous at joins.
    if (p.fade>0.0f) {
        const float normal_opacity= p.fade<=40.0f ? p.fade/40.0f : 1.0f;
        const float darken_opacity= p.fade<=40.0f ? 0.0f : (p.fade>=70.0f ? 1.0f : (p.fade-40.0f)/30.0f);
        const float multiply_opacity= p.fade<70.0f ? 0.0f : (p.fade-70.0f)/30.0f;
        for (int y=0;y<height;++y) for (int x=0;x<width;++x) {
            const std::size_t i=static_cast<std::size_t>(y)*width+x;
            if (alpha[i]<=0.0f) continue;
            const float fu=static_cast<float>(x)*fade_scale_x+phase_x+seed0.phase*0.21f;
            const float fv=static_cast<float>(y)*fade_scale_y+phase_y+seed1.phase*0.21f;
            const float f=sample_texture(fade,fu,fv);
            const float normal_damage=(1.0f-f)*normal_opacity*0.16f;
            const float darken_damage=(1.0f-f)*darken_opacity*0.22f;
            const float multiply_damage=(1.0f-f)*multiply_opacity*0.30f;
            mask_f[i]*=1.0f-clamp01(normal_damage+darken_damage+multiply_damage);
        }
    }

    // Final alpha is bounded and multiplied by source alpha. RGB never enters
    // this function; the Adobe adapter copies the original layer unchanged.
    for (std::size_t i=0;i<count;++i) {
        const float original=clamp01(alpha[i]);
        alpha[i]=clamp01(original*mask_f[i]);
    }
    (void)frame_index; // Randomness is deliberately seed-driven, not time-driven.
    return 1;
    } catch (...) {
        // Never allow C++ exceptions to cross the Adobe plug-in ABI boundary.
        return 0;
    }
}
