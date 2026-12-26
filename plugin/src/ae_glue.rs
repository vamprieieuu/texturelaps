use after_effects as ae;
use std::sync::OnceLock;
use crate::retratone_presets;

extern "C" {
    fn texturelabs_distressor_set_pattern(index: i32, width: i32, height: i32, pixels: *const u8, length: usize) -> i32;
    fn texturelabs_distressor_patterns_ready() -> i32;
    fn texturelabs_distressor_render_rgba(rgba: *mut f32, width: i32, height: i32, params: *const f32, frame: i32) -> i32;
    fn texturelabs_retratone_render_rgba(rgba: *mut f32, width: i32, height: i32, params: *const f32, frame: i32) -> i32;
}

// Embedded source-derived PSD patterns. These are loaded once and remain immutable.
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
                .map_err(|e| format!("Pattern {index} decode failed: {e}"))?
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
struct Sequence { _reserved: u8 }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum ParamID {
    GroupStart(u8),
    GroupEnd(u8),
    Distressor(u16),
    Retratone(u16),
}

ae::define_effect!(Plugin, Sequence, ParamID);

const INPUT_CHECKOUT_ID: u32 = 1;
const MAX_RENDER_PIXELS: usize = 10 * 1024 * 1024;

const DISTRESS_STYLE: [&str; 14] = [
    "Grainy", "Rolled", "Stamp", "Rough", "Perlin", "Block", "Press",
    "Vintage", "News", "Spray", "Inked", "Copier", "Weather", "Halftone",
];
const DISTRESS_FADE: [&str; 5] = ["Print", "Grunge", "Grain", "Dust", "Paint"];
const RETRO_PATTERNS: [&str; 13] = [
    "Print Dots", "Positive Dots", "Negative Dots", "Lines", "Broken Lines",
    "Cross Lines", "Waves", "Broken Waves", "Cross Waves", "Fan Dots",
    "Negative Fan Dots", "Solid Colors", "Smooth Colors",
];
const RETRO_ANGLES: [&str; 6] = ["0°", "22.5°", "30°", "45°", "60°", "90°"];
const RETRO_INK_STYLES: [&str; 2] = ["Color Match", "Tint"];
const RETRO_ALPHA: [&str; 3] = ["Automatic", "On", "Off"];

fn add_float(
    params: &mut ae::Parameters<ParamID>,
    id: ParamID,
    ui_id: i32,
    label: &str,
    min: f64,
    max: f64,
    default: f64,
    precision: i16,
) -> Result<(), ae::Error> {
    params.add_customized(id, label, ae::FloatSliderDef::setup(|f| {
        f.set_slider_min(min as f32);
        f.set_valid_min(min as f32);
        f.set_slider_max(max as f32);
        f.set_valid_max(max as f32);
        f.set_default(default);
        f.set_value(default);
        f.set_precision(precision);
    }), |d| { d.set_id(ui_id); -1 })
}

fn add_popup(
    params: &mut ae::Parameters<ParamID>, id: ParamID, ui_id: i32,
    label: &str, options: &[&str], default: usize,
) -> Result<(), ae::Error> {
    params.add_customized(id, label, ae::PopupDef::setup(|d| {
        d.set_options(options);
        d.set_default(default as i32 + 1);
        d.set_value(default as i32 + 1);
    }), |d| { d.set_id(ui_id); -1 })
}

fn add_checkbox(
    params: &mut ae::Parameters<ParamID>, id: ParamID, ui_id: i32,
    label: &str, default: bool,
) -> Result<(), ae::Error> {
    params.add_customized(id, label, ae::CheckBoxDef::setup(|d| {
        d.set_label(" ");
        d.set_default(default);
        d.set_value(default);
    }), |d| { d.set_id(ui_id); -1 })
}

fn add_color(
    params: &mut ae::Parameters<ParamID>, id: ParamID, ui_id: i32,
    label: &str, rgb: (u8,u8,u8),
) -> Result<(), ae::Error> {
    let pixel = ae::Pixel8 { alpha: 255, red: rgb.0, green: rgb.1, blue: rgb.2 };
    params.add_customized(id, label, ae::ColorDef::setup(|d| {
        d.set_default(pixel);
        d.set_value(pixel);
    }), |d| { d.set_id(ui_id); -1 })
}

fn add_distressor_group(params: &mut ae::Parameters<ParamID>) -> Result<(), ae::Error> {
    params.add_group(ParamID::GroupStart(0), ParamID::GroupEnd(0), "Distressor", false, |p| {
        // Preserve the original ten Distressor parameter IDs for existing projects.
        add_popup(p, ParamID::Distressor(0), 1, "Distress Style", &DISTRESS_STYLE, 0)?;
        add_float(p, ParamID::Distressor(1), 2, "Scale", 25.0, 300.0, 100.0, 0)?;
        add_float(p, ParamID::Distressor(2), 3, "Shape Melt", 0.0, 100.0, 25.0, 1)?;
        add_float(p, ParamID::Distressor(3), 4, "Shape Distress", 0.0, 100.0, 50.0, 1)?;
        add_float(p, ParamID::Distressor(4), 5, "Shape Choker", -20.0, 20.0, 0.0, 1)?;
        add_float(p, ParamID::Distressor(5), 6, "Inner Distress", 0.0, 100.0, 50.0, 1)?;
        add_float(p, ParamID::Distressor(6), 7, "Inner Edge Size", 0.0, 100.0, 10.0, 1)?;
        add_float(p, ParamID::Distressor(7), 8, "Fade Amount", 0.0, 100.0, 25.0, 1)?;
        add_popup(p, ParamID::Distressor(8), 9, "Fade Style", &DISTRESS_FADE, 0)?;
        add_float(p, ParamID::Distressor(9), 10, "Random Seed", 0.0, 25.0, 0.0, 0)?;
        add_float(p, ParamID::Distressor(10), 11, "Texture Strength", 0.0, 100.0, 75.0, 1)?;
        add_checkbox(p, ParamID::Distressor(11), 12, "Enable Distressor", true)?;
        Ok(())
    })
}

fn add_retratone_group(params: &mut ae::Parameters<ParamID>) -> Result<(), ae::Error> {
    params.add_group(ParamID::GroupStart(1), ParamID::GroupEnd(1), "Retratone", true, |p| {
        add_checkbox(p, ParamID::Retratone(0), 100, "Enable Retratone", false)?;
        add_popup(p, ParamID::Retratone(28), 128, "Built-in Preset", &retratone_presets::PRESET_NAMES, 0)?;
        add_popup(p, ParamID::Retratone(1), 101, "Pattern", &RETRO_PATTERNS, 0)?;
        add_popup(p, ParamID::Retratone(2), 102, "Offset Angle", &RETRO_ANGLES, 1)?;
        add_float(p, ParamID::Retratone(3), 103, "Scale", 25.0, 400.0, 75.0, 1)?;
        add_float(p, ParamID::Retratone(4), 104, "Roughness", 0.0, 100.0, 50.0, 1)?;
        add_float(p, ParamID::Retratone(5), 105, "Brightness", -50.0, 50.0, 0.0, 1)?;
        add_float(p, ParamID::Retratone(6), 106, "Contrast", -50.0, 50.0, 0.0, 1)?;
        add_popup(p, ParamID::Retratone(7), 107, "Ink Style", &RETRO_INK_STYLES, 0)?;
        add_float(p, ParamID::Retratone(8), 108, "Ink Multiply", 0.0, 100.0, 50.0, 1)?;
        add_float(p, ParamID::Retratone(9), 109, "Ink Fade", 0.0, 100.0, 60.0, 1)?;
        add_float(p, ParamID::Retratone(10), 110, "Dust & Scratches", 0.0, 100.0, 15.0, 1)?;
        add_float(p, ParamID::Retratone(11), 111, "Plate Drift", 0.0, 100.0, 0.0, 1)?;
        add_checkbox(p, ParamID::Retratone(12), 112, "Opaque Bottom Ink", false)?;
        add_popup(p, ParamID::Retratone(13), 113, "Halftone Alpha", &RETRO_ALPHA, 0)?;
        add_float(p, ParamID::Retratone(14), 114, "Rotation", -359.9, 359.9, 0.0, 1)?;
        add_color(p, ParamID::Retratone(15), 115, "Ink A", (197,130,72))?;
        add_color(p, ParamID::Retratone(16), 116, "Ink B", (159,152,145))?;
        add_color(p, ParamID::Retratone(17), 117, "Ink C", (107,164,164))?;
        add_color(p, ParamID::Retratone(18), 118, "Ink D", (52,32,32))?;
        add_color(p, ParamID::Retratone(19), 119, "Background", (251,235,210))?;
        add_checkbox(p, ParamID::Retratone(20), 120, "Use Ink A", true)?;
        add_checkbox(p, ParamID::Retratone(21), 121, "Use Ink B", true)?;
        add_checkbox(p, ParamID::Retratone(22), 122, "Use Ink C", true)?;
        add_checkbox(p, ParamID::Retratone(23), 123, "Use Ink D", true)?;
        add_float(p, ParamID::Retratone(24), 124, "Tint Position A", 0.0, 100.0, 76.3, 1)?;
        add_float(p, ParamID::Retratone(25), 125, "Tint Position B", 0.0, 100.0, 53.3, 1)?;
        add_float(p, ParamID::Retratone(26), 126, "Tint Position C", 0.0, 100.0, 42.6, 1)?;
        add_float(p, ParamID::Retratone(27), 127, "Tint Position D", 0.0, 100.0, 13.9, 1)?;
        Ok(())
    })
}

fn popup(params: &ae::Parameters<ParamID>, id: ParamID) -> Result<f32, ae::Error> {
    Ok((params.get(id)?.as_popup()?.value() - 1).max(0) as f32)
}
fn slider(params: &ae::Parameters<ParamID>, id: ParamID) -> Result<f32, ae::Error> {
    Ok(params.get(id)?.as_float_slider()?.value() as f32)
}
fn checkbox(params: &ae::Parameters<ParamID>, id: ParamID) -> Result<f32, ae::Error> {
    Ok(if params.get(id)?.as_checkbox()?.value() { 1.0 } else { 0.0 })
}
fn color(params: &ae::Parameters<ParamID>, id: ParamID) -> Result<[f32;3], ae::Error> {
    let c = params.get(id)?.as_color()?.value();
    Ok([c.red as f32/255.0,c.green as f32/255.0,c.blue as f32/255.0])
}

fn read_distressor(params: &ae::Parameters<ParamID>) -> Result<([f32;11], bool), ae::Error> {
    let values = [
        popup(params,ParamID::Distressor(0))?, slider(params,ParamID::Distressor(1))?,
        slider(params,ParamID::Distressor(2))?, slider(params,ParamID::Distressor(3))?,
        slider(params,ParamID::Distressor(4))?, slider(params,ParamID::Distressor(5))?,
        slider(params,ParamID::Distressor(6))?, slider(params,ParamID::Distressor(7))?,
        popup(params,ParamID::Distressor(8))?, slider(params,ParamID::Distressor(9))?,
        slider(params,ParamID::Distressor(10))?,
    ];
    Ok((values,checkbox(params,ParamID::Distressor(11))? >= 0.5))
}

fn read_retratone(params: &ae::Parameters<ParamID>) -> Result<([f32;37], bool), ae::Error> {
    let mut v=[0.0f32;37];
    v[0]=popup(params,ParamID::Retratone(1))?;
    v[1]=popup(params,ParamID::Retratone(2))?;
    v[2]=slider(params,ParamID::Retratone(3))?;
    v[3]=slider(params,ParamID::Retratone(4))?;
    v[4]=slider(params,ParamID::Retratone(5))?;
    v[5]=popup(params,ParamID::Retratone(7))?;
    v[6]=slider(params,ParamID::Retratone(9))?;
    v[7]=slider(params,ParamID::Retratone(8))?;
    v[8]=slider(params,ParamID::Retratone(6))?;
    v[9]=popup(params,ParamID::Retratone(13))?;
    v[10]=slider(params,ParamID::Retratone(14))?;
    v[11]=slider(params,ParamID::Retratone(10))?;
    v[12]=slider(params,ParamID::Retratone(11))?;
    v[13]=checkbox(params,ParamID::Retratone(12))?;
    let colors=[color(params,ParamID::Retratone(15))?,color(params,ParamID::Retratone(16))?,
        color(params,ParamID::Retratone(17))?,color(params,ParamID::Retratone(18))?,color(params,ParamID::Retratone(19))?];
    for (i,c) in colors.iter().enumerate() {
        let base=14+i*3;
        v[base]=c[0]; v[base+1]=c[1]; v[base+2]=c[2];
    }
    v[29]=checkbox(params,ParamID::Retratone(20))?;
    v[30]=checkbox(params,ParamID::Retratone(21))?;
    v[31]=checkbox(params,ParamID::Retratone(22))?;
    v[32]=checkbox(params,ParamID::Retratone(23))?;
    v[33]=slider(params,ParamID::Retratone(24))?;
    v[34]=slider(params,ParamID::Retratone(25))?;
    v[35]=slider(params,ParamID::Retratone(26))?;
    v[36]=slider(params,ParamID::Retratone(27))?;
    // Preset index 0 is Custom. Built-ins replace the complete Retratone
    // renderer state with the exact decoded v1.0.5 settings tuple.
    let preset_index = popup(params, ParamID::Retratone(28))? as usize;
    if preset_index > 0 {
        v = retratone_presets::decode(preset_index - 1).ok_or(ae::Error::Generic)?;
    }
    Ok((v,checkbox(params,ParamID::Retratone(0))? >= 0.5))
}

#[derive(Clone, Copy, Debug)]
enum PixelLayout { Argb8, Argb16, Argb32f }
impl PixelLayout {
    fn bytes_per_pixel(self)->usize { match self { Self::Argb8=>4,Self::Argb16=>8,Self::Argb32f=>16 } }
    fn bytes_per_channel(self)->usize { self.bytes_per_pixel()/4 }
}
fn pixel_layout(f: ae::PixelFormat)->Result<PixelLayout,ae::Error> {
    match f { ae::PixelFormat::Argb32=>Ok(PixelLayout::Argb8),ae::PixelFormat::Argb64=>Ok(PixelLayout::Argb16),
        ae::PixelFormat::Argb128=>Ok(PixelLayout::Argb32f),_=>Err(ae::Error::BadCallbackParameter) }
}
fn row_start(layer:&ae::Layer,y:usize)->Option<usize> {
    let stride=layer.buffer_stride();
    if layer.row_bytes()<0 { layer.height().checked_sub(1)?.checked_sub(y)?.checked_mul(stride) }
    else { y.checked_mul(stride) }
}
fn read_channel(buf:&[u8],at:usize,layout:PixelLayout)->Option<f32> {
    match layout {
        PixelLayout::Argb8=>buf.get(at).map(|v|*v as f32/255.0),
        PixelLayout::Argb16=>{let b=buf.get(at..at.checked_add(2)?)?;Some(u16::from_ne_bytes([b[0],b[1]]) as f32/32768.0)},
        PixelLayout::Argb32f=>{let b=buf.get(at..at.checked_add(4)?)?;let v=f32::from_ne_bytes([b[0],b[1],b[2],b[3]]);Some(if v.is_finite(){v}else{0.0})}
    }
}
fn write_channel(buf:&mut [u8],at:usize,layout:PixelLayout,value:f32)->bool {
    let v=if value.is_finite(){value}else{0.0};
    match layout {
        PixelLayout::Argb8=>if let Some(d)=buf.get_mut(at){*d=(v.clamp(0.0,1.0)*255.0+0.5) as u8;true}else{false},
        PixelLayout::Argb16=>if let Some(d)=buf.get_mut(at..at.saturating_add(2)){if d.len()==2{d.copy_from_slice(&((v.clamp(0.0,1.0)*32768.0+0.5) as u16).to_ne_bytes());true}else{false}}else{false},
        PixelLayout::Argb32f=>if let Some(d)=buf.get_mut(at..at.saturating_add(4)){if d.len()==4{d.copy_from_slice(&v.to_ne_bytes());true}else{false}}else{false}
    }
}

struct RgbaFrame { pixels: Vec<f32>, gain: Vec<f32> }
fn to_rgba_frame(input:&ae::Layer,layout:PixelLayout,out_w:usize,out_h:usize)->Result<RgbaFrame,ae::Error> {
    let count=out_w.checked_mul(out_h).ok_or(ae::Error::Generic)?;
    if count>MAX_RENDER_PIXELS { return Err(ae::Error::Generic); }
    let mut pixels=vec![0.0f32;count*4];
    let mut gain=vec![1.0f32;count];
    let o=input.origin();let ox=o.h as i64;let oy=o.v as i64;
    let sx0=if ox<0{(-ox) as usize}else{0};let sy0=if oy<0{(-oy) as usize}else{0};
    let dx0=if ox>0{ox as usize}else{0};let dy0=if oy>0{oy as usize}else{0};
    if sx0>=input.width()||sy0>=input.height()||dx0>=out_w||dy0>=out_h {return Ok(RgbaFrame{pixels,gain});}
    let cw=input.width().saturating_sub(sx0).min(out_w-dx0);
    let ch=input.height().saturating_sub(sy0).min(out_h-dy0);
    let bpc=layout.bytes_per_channel();let src=input.buffer();
    for y in 0..ch {
        let Some(row)=row_start(input,y+sy0) else {continue};
        for x in 0..cw {
            let Some(at)=(x+sx0).checked_mul(layout.bytes_per_pixel()).and_then(|v|row.checked_add(v)) else {break};
            let Some(a)=read_channel(src,at,layout) else {break};
            let Some(r)=read_channel(src,at+bpc,layout) else {break};
            let Some(g)=read_channel(src,at+2*bpc,layout) else {break};
            let Some(b)=read_channel(src,at+3*bpc,layout) else {break};
            let o=(y+dy0)*out_w+(x+dx0);let base=o*4;
            let alpha=a.clamp(0.0,1.0);
            if alpha>1.0e-6 {
                let ur=r/alpha;let ug=g/alpha;let ub=b/alpha;
                let hdr=ur.max(ug).max(ub).max(1.0).min(64.0);
                gain[o]=hdr;
                pixels[base]= (ur/hdr).clamp(0.0,1.0);
                pixels[base+1]=(ug/hdr).clamp(0.0,1.0);
                pixels[base+2]=(ub/hdr).clamp(0.0,1.0);
            }
            pixels[base+3]=alpha;
        }
    }
    Ok(RgbaFrame{pixels,gain})
}
fn write_rgba_frame(frame:&RgbaFrame,output:&mut ae::Layer,layout:PixelLayout)->Result<(),ae::Error> {
    let w=output.width();let h=output.height();let count=w.checked_mul(h).ok_or(ae::Error::Generic)?;
    if count>frame.gain.len()||frame.pixels.len()<count*4{return Err(ae::Error::BadCallbackParameter);}
    let stride=layout.bytes_per_pixel();let bpc=layout.bytes_per_channel();
    let starts:Vec<Option<usize>>=(0..h).map(|y|row_start(output,y)).collect();
    let dst=output.buffer_mut();
    for y in 0..h {
        let Some(row)=starts[y] else {continue};
        for x in 0..w {
            let o=y*w+x;let base=o*4;let Some(at)=x.checked_mul(stride).and_then(|v|row.checked_add(v)) else {break};
            let a=frame.pixels[base+3].clamp(0.0,1.0);let gain=frame.gain[o];
            let r=frame.pixels[base]*gain*a;let g=frame.pixels[base+1]*gain*a;let b=frame.pixels[base+2]*gain*a;
            if !write_channel(dst,at,layout,a)||!write_channel(dst,at+bpc,layout,r)||
               !write_channel(dst,at+2*bpc,layout,g)||!write_channel(dst,at+3*bpc,layout,b) {break;}
        }
    }
    Ok(())
}

impl AdobePluginGlobal for Plugin {
    fn params_setup(&self,params:&mut ae::Parameters<ParamID>,_:ae::InData,_:ae::OutData)->Result<(),ae::Error> {
        add_distressor_group(params)?;
        add_retratone_group(params)?;
        Ok(())
    }
    fn handle_command(&mut self,command:ae::Command,_:ae::InData,mut out:ae::OutData,_:&mut ae::Parameters<ParamID>)->Result<(),ae::Error> {
        if let ae::Command::About=command {out.set_return_msg("TextureLaps\rDistressor + Retratone native texture engine");}
        Ok(())
    }
}

impl AdobePluginInstance for Sequence {
    fn flatten(&self)->Result<(u16,Vec<u8>),ae::Error>{Ok((1,Vec::new()))}
    fn unflatten(_:u16,_:&[u8])->Result<Self,ae::Error>{Ok(Self::default())}
    fn render(&self,_:&mut PluginState<'_,'_,'_,'_>,input:&ae::Layer,output:&mut ae::Layer)->Result<(),ae::Error>{output.copy_from(input,None,None)}
    fn handle_command(&mut self,plugin:&mut PluginState<'_,'_,'_,'_>,command:ae::Command)->Result<(),ae::Error>{
        match command {
            ae::Command::SmartPreRender{mut extra}=>{
                // Every Smart Pre-Render response must explicitly set both rectangles.
                let mut request=extra.output_request();
                request.channel_mask=ae::sys::PF_ChannelMask_ARGB as _;
                let cb=extra.callbacks();
                let input=cb.checkout_layer(0,INPUT_CHECKOUT_ID as i32,&request,
                    plugin.in_data.current_time(),plugin.in_data.time_step(),plugin.in_data.time_scale())?;
                extra.set_result_rect(input.result_rect.into());
                extra.set_max_result_rect(input.max_result_rect.into());
                unsafe {
                    let out=extra.as_mut().output;
                    if out.is_null(){return Err(ae::Error::BadCallbackParameter);}
                    (*out).solid=0;
                }
            }
            ae::Command::SmartRender{extra}=>{
                ensure_patterns()?;
                let cb=extra.callbacks();
                let input=cb.checkout_layer_pixels(INPUT_CHECKOUT_ID)?;
                let output=cb.checkout_output();
                let result=(||->Result<(),ae::Error>{
                    match (input,output) {
                        (Some(input),Ok(Some(mut output)))=>{
                            let inf=input.pixel_format()?;let outf=output.pixel_format()?;
                            if inf!=outf{return Err(ae::Error::BadCallbackParameter);}
                            let layout=pixel_layout(inf)?;
                            let (distress,distress_on)=read_distressor(plugin.params)?;
                            let (retro,retro_on)=read_retratone(plugin.params)?;
                            let w=output.width();let h=output.height();
                            if w==0||h==0{return Ok(());}
                            let pixels=w.checked_mul(h).ok_or(ae::Error::Generic)?;
                            if pixels>MAX_RENDER_PIXELS||w>i32::MAX as usize||h>i32::MAX as usize{return Err(ae::Error::Generic);}
                            let mut frame=to_rgba_frame(&input,layout,w,h)?;
                            let time=plugin.in_data.current_time().max(0);
                            if distress_on {
                                let status=unsafe{texturelabs_distressor_render_rgba(frame.pixels.as_mut_ptr(),w as i32,h as i32,distress.as_ptr(),time)};
                                if status==0{return Err(ae::Error::Generic);}
                            }
                            if retro_on {
                                let status=unsafe{texturelabs_retratone_render_rgba(frame.pixels.as_mut_ptr(),w as i32,h as i32,retro.as_ptr(),time)};
                                if status==0{return Err(ae::Error::Generic);}
                            }
                            write_rgba_frame(&frame,&mut output,layout)?;
                            Ok(())
                        }
                        (_,Ok(None))|(None,Ok(Some(_)))=>Ok(()),
                        (_,Err(e))=>Err(e),
                    }
                })();
                let checkin=cb.checkin_layer_pixels(INPUT_CHECKOUT_ID);
                result?;checkin?;
            }
            _=>{}
        }
        Ok(())
    }
}
