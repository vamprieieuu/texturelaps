use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR missing"));
    println!("cargo:rerun-if-changed=native/distressor_engine.cpp");
    println!("cargo:rerun-if-changed=native/distressor_engine.hpp");
    println!("cargo:rerun-if-changed=assets/compact_patterns");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        cc::Build::new()
            .cpp(true)
            .std("c++17")
            .opt_level(2)
            .include(manifest.join("native"))
            .file(manifest.join("native/distressor_engine.cpp"))
            .warnings(true)
            .extra_warnings(true)
            .compile("texturelabs_distressor_engine");
        println!("cargo:rustc-cfg=catch_panics");
        use pipl::*;
        pipl::plugin_build(vec![
            Property::Kind(PIPLType::AEEffect),
            Property::Name("Texturelabs Distressor"),
            Property::Category("Texturelabs"),
            Property::CodeWin64X86("EffectMain"),
            Property::AE_PiPL_Version { major: 2, minor: 0 },
            Property::AE_Effect_Spec_Version { major: 13, minor: 28 },
            Property::AE_Effect_Version { version: 1, subversion: 0, bugversion: 7, stage: Stage::Develop, build: 1 },
            Property::AE_Effect_Info_Flags(0),
            Property::AE_Effect_Global_OutFlags(OutFlags::DeepColorAware | OutFlags::WideTimeInput),
            Property::AE_Effect_Global_OutFlags_2(
                OutFlags2::SupportsSmartRender |
                OutFlags2::FloatColorAware |
                OutFlags2::AutomaticWideTimeInput |
                OutFlags2::SupportsThreadedRendering
            ),
            Property::AE_Effect_Match_Name("Texturelabs Distressor"),
            Property::AE_Reserved_Info(0),
            Property::AE_Effect_Support_URL("https://github.com/vamprieieuu/texturelaps"),
        ]);
    }
}
