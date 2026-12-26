use after_effects as ae;
use std::sync::OnceLock;

extern "C" {
    fn texturelabs_distressor_set_pattern(index: i32, width: i32, height: i32, pixels: *const u8, length: usize) -> i32;
    fn texturelabs_distressor_patterns_ready() -> i32;
    fn texturelabs_distressor_render_alpha(alpha: *mut f32, width: i32, height: i32, params: *const f32, frame_index: i32) -> i32;
}

// These are compact, high-quality WebP encodings of the 31 original PSD pattern channels.
// The lossless PNG extracts and original PSD files remain in the source/reference tree.
static PATTERN_ASSETS: [&[u8]; 31] = [
    include_bytes!("../assets/compact_patterns/innerblock.webp"),
    include_bytes!("../assets/compact_patterns/outerblock.webp"),
    include_bytes!("../assets/compact_patterns/innercopier.webp"),
    include_bytes!("../assets/compact_patterns/outercopier.webp"),
    include_bytes!("../assets/compact_patterns/dust.webp"),
    include_bytes!("../assets/compact_patterns/grain.webp"),
    include_bytes!("../assets/compact_patterns/outergrain.webp"),
    include_bytes!("../assets/compact_patterns/innergrain.webp"),
    include_bytes!("../assets/compact_patterns/grunge.webp"),
    include_bytes!("../assets/compact_patterns/halftone.webp"),
    include_bytes!("../assets/compact_patterns/innerink.webp"),
    include_bytes!("../assets/compact_patterns/outerink.webp"),
    include_bytes!("../assets/compact_patterns/outernews.webp"),
    include_bytes!("../assets/compact_patterns/innernews.webp"),
    include_bytes!("../assets/compact_patterns/paint.webp"),
    include_bytes!("../assets/compact_patterns/innerperlin.webp"),
    include_bytes!("../assets/compact_patterns/outerperlin.webp"),
    include_bytes!("../assets/compact_patterns/innerpress.webp"),
    include_bytes!("../assets/compact_patterns/outerpress.webp"),
    include_bytes!("../assets/compact_patterns/print.webp"),
    include_bytes!("../assets/compact_patterns/innerrolled.webp"),
    include_bytes!("../assets/compact_patterns/outerrolled.webp"),
    include_bytes!("../assets/compact_patterns/rough.webp"),
    include_bytes!("../assets/compact_patterns/spraypaint.webp"),
    include_bytes!("../assets/compact_patterns/spray.webp"),
    include_bytes!("../assets/compact_patterns/outernewstamp.webp"),
    include_bytes!("../assets/compact_patterns/innernewstamp.webp"),
    include_bytes!("../assets/compact_patterns/outervintage.webp"),
    include_bytes!("../assets/compact_patterns/innervintage.webp"),
    include_bytes!("../assets/compact_patterns/innerweather.webp"),
    include_bytes!("../assets/compact_patterns/outerweather.webp"),
];

static PATTERN_INIT: OnceLock<Result<(), String>> = OnceLock::new();

fn ensure_patterns() -> Result<(), ae::Error> {
    let result = PATTERN_INIT.get_or_init(|| {
        for (index, encoded) in PATTERN_ASSETS.iter().enumerate() {
            let decoded = image::load_from_memory(encoded)
                .map_err(|e| format!("PNG pattern {index} decode failed: {e}"))?
                .to_luma8();
            let (width, height) = decoded.dimensions();
            let ok = unsafe {
                texturelabs_distressor_set_pattern(
                    index as i32,
                    width as i32,
                    height as i32,
                    decoded.as_raw().as_ptr(),
                    decoded.as_raw().len(),
                )
            };
            if ok == 0 { return Err(format!("Native pattern upload failed at index {index}")); }
        }
        if unsafe { texturelabs_distressor_patterns_ready() } == 0 {
            return Err("Native engine did not confirm all 31 patterns".to_string());
        }
        Ok(())
    });
    result.as_ref().map(|_| ()).map_err(|_| ae::Error::Generic)
}

#[derive(Default)]
struct Plugin {}

#[derive(Default)]
struct Sequence {
    // The after-effects macro requires a non-zero-sized sequence type.
    _reserved: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum ParamID {
    Knob(u16),
}

ae::define_effect!(Plugin, Sequence, ParamID);

const PARAMS: [(&str, f64, f64, f64, f64); 10] = [
    ("Distress Style", 0.0, 13.0, 0.0, 1.0),
    ("Scale", 25.0, 300.0, 100.0, 1.0),
    ("Shape Melt", 0.0, 100.0, 25.0, 1.0),
    ("Shape Distress", 0.0, 100.0, 50.0, 1.0),
    ("Shape Choker", -20.0, 20.0, 0.0, 1.0),
    ("Inner Distress", 0.0, 100.0, 50.0, 1.0),
    ("Inner Edge Size", 0.0, 100.0, 10.0, 1.0),
    ("Fade Amount", 0.0, 100.0, 25.0, 1.0),
    ("Fade Style", 0.0, 4.0, 0.0, 1.0),
    ("Random Seed", 0.0, 25.0, 0.0, 1.0),
];

const STYLE_OPTIONS: [&str; 14] = [
    "Grainy", "Rolled", "Stamp", "Rough", "Perlin", "Block", "Press",
    "Vintage", "News", "Spray", "Inked", "Copier", "Weather", "Halftone",
];
const FADE_OPTIONS: [&str; 5] = ["Print", "Grunge", "Grain", "Dust", "Paint"];

fn add_param(params: &mut ae::Parameters<ParamID>, index: usize) -> Result<(), ae::Error> {
    let (label, min, max, default, _scale) = PARAMS[index];
    let id = ParamID::Knob(index as u16);
    let flags = |d: &mut ae::ParamDef| { d.set_id(index as i32 + 1); -1 };
    if index == 0 || index == 8 {
        let options = if index == 0 { STYLE_OPTIONS.as_slice() } else { FADE_OPTIONS.as_slice() };
        params.add_customized(id, label, ae::PopupDef::setup(|d| {
            d.set_options(options);
            d.set_default(default as i32 + 1);
            d.set_value(default as i32 + 1);
        }), flags)
    } else {
        params.add_customized(id, label, ae::FloatSliderDef::setup(|f| {
            f.set_slider_min(min as f32);
            f.set_valid_min(min as f32);
            f.set_slider_max(max as f32);
            f.set_valid_max(max as f32);
            f.set_default(default);
            f.set_value(default);
            f.set_precision(if index == 1 { 0 } else { 1 });
        }), flags)
    }
}

fn read_params(params: &ae::Parameters<ParamID>) -> Result<[f32; 10], ae::Error> {
    let mut values = [0.0f32; 10];
    for (i, value) in values.iter_mut().enumerate() {
        let p = params.get(ParamID::Knob(i as u16))?;
        *value = if i == 0 || i == 8 {
            (p.as_popup()?.value() - 1).max(0) as f32
        } else {
            p.as_float_slider()?.value() as f32
        };
    }
    Ok(values)
}

#[derive(Clone, Copy, Debug)]
enum PixelLayout { Argb8, Argb16, Argb32f }
impl PixelLayout {
    fn bytes_per_pixel(self) -> usize { match self { Self::Argb8 => 4, Self::Argb16 => 8, Self::Argb32f => 16 } }
    fn channel_bytes(self) -> usize { self.bytes_per_pixel() / 4 }
}
fn pixel_layout(f: ae::PixelFormat) -> Result<PixelLayout, ae::Error> {
    match f {
        ae::PixelFormat::Argb32 => Ok(PixelLayout::Argb8),
        ae::PixelFormat::Argb64 => Ok(PixelLayout::Argb16),
        ae::PixelFormat::Argb128 => Ok(PixelLayout::Argb32f),
        _ => Err(ae::Error::BadCallbackParameter),
    }
}

const INPUT_CHECKOUT_ID: u32 = 1; // Positive, stable SmartFX checkout ID shared by Pre-Render and Smart Render.
const MAX_RENDER_PIXELS: usize = 10 * 1024 * 1024; // 4K UHD fits; pathological frames are rejected before allocation.

fn row_start(layer: &ae::Layer, y: usize) -> Option<usize> {
    let stride = layer.buffer_stride();
    let row = if layer.row_bytes() < 0 {
        layer.height().checked_sub(1)?.checked_sub(y)?.checked_mul(stride)?
    } else {
        y.checked_mul(stride)?
    };
    Some(row)
}

fn read_alpha(buf: &[u8], at: usize, layout: PixelLayout) -> Option<f32> {
    match layout {
        PixelLayout::Argb8 => buf.get(at).map(|v| *v as f32 / 255.0),
        PixelLayout::Argb16 => {
            let bytes = buf.get(at..at.checked_add(2)?)?;
            Some((u16::from_ne_bytes([bytes[0], bytes[1]]) as f32 / 32768.0).clamp(0.0, 1.0))
        }
        PixelLayout::Argb32f => {
            let bytes = buf.get(at..at.checked_add(4)?)?;
            let value = f32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            Some(if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 })
        }
    }
}

fn write_alpha(buf: &mut [u8], at: usize, layout: PixelLayout, value: f32) -> bool {
    let v = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
    match layout {
        PixelLayout::Argb8 => match buf.get_mut(at) {
            Some(dst) => { *dst = (v * 255.0 + 0.5) as u8; true },
            None => false,
        },
        PixelLayout::Argb16 => match buf.get_mut(at..at.saturating_add(2)) {
            Some(dst) if dst.len() == 2 => { dst.copy_from_slice(&((v * 32768.0 + 0.5) as u16).to_ne_bytes()); true },
            _ => false,
        },
        PixelLayout::Argb32f => match buf.get_mut(at..at.saturating_add(4)) {
            Some(dst) if dst.len() == 4 => { dst.copy_from_slice(&v.to_ne_bytes()); true },
            _ => false,
        },
    }
}

// The C++ engine only operates on the alpha silhouette. Keep alpha as float
// so 16/32-bpc alpha precision survives; RGB is copied directly host-to-host.
fn to_alpha_frame(input: &ae::Layer, layout: PixelLayout, out_w: usize, out_h: usize) -> Result<Vec<f32>, ae::Error> {
    let pixel_count = out_w.checked_mul(out_h).ok_or(ae::Error::Generic)?;
    if pixel_count > MAX_RENDER_PIXELS { return Err(ae::Error::Generic); }
    let mut alpha = vec![0.0f32; pixel_count];
    let origin = input.origin();
    let origin_x = origin.h as i64;
    let origin_y = origin.v as i64;
    let src_x0 = if origin_x < 0 { (-origin_x) as usize } else { 0 };
    let src_y0 = if origin_y < 0 { (-origin_y) as usize } else { 0 };
    let dst_x0 = if origin_x > 0 { origin_x as usize } else { 0 };
    let dst_y0 = if origin_y > 0 { origin_y as usize } else { 0 };
    if src_x0 >= input.width() || src_y0 >= input.height() || dst_x0 >= out_w || dst_y0 >= out_h {
        return Ok(alpha);
    }

    let copy_w = input.width().saturating_sub(src_x0).min(out_w - dst_x0);
    let copy_h = input.height().saturating_sub(src_y0).min(out_h - dst_y0);
    let stride = layout.bytes_per_pixel();
    let src = input.buffer();
    for y in 0..copy_h {
        let Some(row) = row_start(input, y + src_y0) else { continue };
        for x in 0..copy_w {
            let Some(pixel_offset) = (x + src_x0).checked_mul(stride).and_then(|v| row.checked_add(v)) else { break };
            let Some(sample) = read_alpha(src, pixel_offset, layout) else { break };
            let out_pixel = (y + dst_y0) * out_w + (x + dst_x0);
            alpha[out_pixel] = sample;
        }
    }
    Ok(alpha)
}

fn write_alpha_frame(alpha: &[f32], output: &mut ae::Layer, layout: PixelLayout) -> Result<(), ae::Error> {
    let (w, h) = (output.width(), output.height());
    let expected = w.checked_mul(h).ok_or(ae::Error::Generic)?;
    if expected > alpha.len() { return Err(ae::Error::BadCallbackParameter); }
    let stride = layout.bytes_per_pixel();
    let starts: Vec<Option<usize>> = (0..h).map(|y| row_start(output, y)).collect();
    let dst = output.buffer_mut();
    for y in 0..h {
        let Some(row) = starts[y] else { continue };
        for x in 0..w {
            let Some(at) = x.checked_mul(stride).and_then(|v| row.checked_add(v)) else { break };
            let o = y * w + x;
            if !write_alpha(dst, at, layout, alpha[o]) { break; }
        }
    }
    Ok(())
}

impl AdobePluginGlobal for Plugin {
    fn params_setup(&self, params: &mut ae::Parameters<ParamID>, _: ae::InData, _: ae::OutData) -> Result<(), ae::Error> {
        for i in 0..PARAMS.len() {
            add_param(params, i)?;
        }
        Ok(())
    }

    fn handle_command(
        &mut self,
        command: ae::Command,
        _: ae::InData,
        mut out_data: ae::OutData,
        _: &mut ae::Parameters<ParamID>,
    ) -> Result<(), ae::Error> {
        if let ae::Command::About = command {
            out_data.set_return_msg("Texturelabs Distressor 1.0.7\rNative After Effects effect");
        }
        Ok(())
    }
}

// Match VHS.M's lifecycle model: a real per-effect sequence object provides a
// safe classic Render fallback, while SmartRender remains the primary path.
// Multi-Frame Rendering is deliberately not advertised by this plug-in.
impl AdobePluginInstance for Sequence {
    fn flatten(&self) -> Result<(u16, Vec<u8>), ae::Error> {
        Ok((1, Vec::new()))
    }

    fn unflatten(_version: u16, _bytes: &[u8]) -> Result<Self, ae::Error> {
        Ok(Self::default())
    }

    fn render(
        &self,
        _: &mut PluginState<'_, '_, '_, '_>,
        input: &ae::Layer,
        output: &mut ae::Layer,
    ) -> Result<(), ae::Error> {
        output.copy_from(input, None, None)
    }

    fn handle_command(
        &mut self,
        plugin: &mut PluginState<'_, '_, '_, '_>,
        command: ae::Command,
    ) -> Result<(), ae::Error> {
        match command {
            ae::Command::SmartPreRender { mut extra } => {
                // SmartFX requires both output rectangles to be initialized on every
                // PF_Cmd_SMART_PRE_RENDER call. This effect does not expand or move
                // pixels, so the correct bounds are exactly the checked-out source bounds.
                let mut request = extra.output_request();
                request.channel_mask = ae::sys::PF_ChannelMask_ARGB as _;
                let callbacks = extra.callbacks();
                let input = callbacks.checkout_layer(
                    0,
                    INPUT_CHECKOUT_ID as i32,
                    &request,
                    plugin.in_data.current_time(),
                    plugin.in_data.time_step(),
                    plugin.in_data.time_scale(),
                )?;

                extra.set_result_rect(input.result_rect.into());
                extra.set_max_result_rect(input.max_result_rect.into());

                // The output is not guaranteed opaque; never advertise the solid optimization.
                unsafe {
                    let output = extra.as_mut().output;
                    if output.is_null() {
                        return Err(ae::Error::BadCallbackParameter);
                    }
                    (*output).solid = 0;
                }
            }
            ae::Command::SmartRender { extra } => {
                ensure_patterns()?;
                let callbacks = extra.callbacks();
                let input = callbacks.checkout_layer_pixels(INPUT_CHECKOUT_ID)?;
                let output = callbacks.checkout_output();
                let result = (|| -> Result<(), ae::Error> {
                    match (input, output) {
                        (Some(input), Ok(Some(mut output))) => {
                            let input_format = input.pixel_format()?;
                            let output_format = output.pixel_format()?;
                            if input_format != output_format {
                                return Err(ae::Error::BadCallbackParameter);
                            }
                            let layout = pixel_layout(input_format)?;
                            let values = read_params(plugin.params)?;
                            let w = output.width();
                            let h = output.height();
                            if w == 0 || h == 0 {
                                return Ok(());
                            }
                            let pixels = w.checked_mul(h).ok_or(ae::Error::Generic)?;
                            if pixels > MAX_RENDER_PIXELS || w > i32::MAX as usize || h > i32::MAX as usize {
                                return Err(ae::Error::Generic);
                            }

                            // Preserve the entire input frame (including RGB/HDR)
                            // before changing only the alpha samples.
                            output.copy_from(&input, None, None)?;
                            let mut alpha = to_alpha_frame(&input, layout, w, h)?;
                            let frame = plugin.in_data.current_time().max(0);
                            let status = unsafe {
                                texturelabs_distressor_render_alpha(
                                    alpha.as_mut_ptr(),
                                    w as i32,
                                    h as i32,
                                    values.as_ptr(),
                                    frame,
                                )
                            };
                            if status == 0 {
                                return Err(ae::Error::Generic);
                            }
                            write_alpha_frame(&alpha, &mut output, layout)?;
                            Ok(())
                        }
                        (_, Ok(None)) | (None, Ok(Some(_))) => Ok(()),
                        (_, Err(error)) => Err(error),
                    }
                })();
                // Match the VHS.M checkout/checkin discipline: always check in
                // after a successful checkout, even when processing returns an error.
                let checkin = callbacks.checkin_layer_pixels(INPUT_CHECKOUT_ID);
                result?;
                checkin?;
            }
            _ => {}
        }
        Ok(())
    }
}
