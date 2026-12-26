# Texturelabs Distressor — native After Effects port

Windows x64 native After Effects port of **Texturelabs Distressor v1.0.7**. DitherTone Pro and Retratone remain outside this first stage. The untouched original add-on archive is kept separately as `Distressor v1.0.7.zip`; it contains the original PSDs, `images/`, `index.html`, `index.js`, manifest and installer files. The native build project does not duplicate those large reference files.

## Native project

- `plugin/native/` — host-independent C++ alpha/texture engine.
- `plugin/src/` — After Effects SmartFX adapter and parameter definitions.
- `plugin/assets/compact_patterns/` — 31 compact WebP pattern resources embedded in the AEX.
- `plugin/assets/patterns_manifest.json` — original source PSD/channel identifiers, original dimensions and SHA-256 values, compact asset hashes and encoding metadata.
- `tests/` — native C++ smoke tests.
- `tools/verify_compact_assets.py` — checks every embedded WebP file and the resource budget.
- `tools/test_real_assets.py` — loads all 31 textures through the C ABI and exercises all 70 Distress Style × Fade Style combinations.
- `.github/workflows/build.yml` — Windows 2022/MSVC/Rust build based on the successful `VHS.M` native-AEX workflow.

## 20 MiB target and image-fidelity trade-off

The 31 lossless grayscale PNG extracts from the original PSD channels total **54,081,846 bytes**. Embedding those original-resolution PNGs directly in one AEX would exceed the requested 20 MiB limit before the native code is added; lossless repacking does not bring them below that limit.

The embedded runtime textures therefore use WebP at **70% linear dimensions and quality 95**. All 31 runtime assets total **16,398,076 bytes**. Relative texture tiling/scaling is preserved in the sampling equations. At the reduced dimensions, WebP encoding itself adds at most 8 grayscale levels of per-pixel error (mean codec error about 1.15).

This is a deliberate compromise: source PSDs and lossless extracts remain unchanged in the original/source archive, but very fine detail removed by 70% resampling is not present in the compact AEX. RGB pixels from the input footage are copied unchanged; only alpha is processed, including 16/32-bpc alpha paths. The Windows build rejects any AEX at or above 20 MiB.

## Build

The workflow uses Windows 2022 and the Visual Studio 2022/MSVC environment, Rust stable and the same pinned `after-effects` / `pipl` crate revisions as `VHS.M`. It verifies the embedded resources, builds and tests the C++ engine, exercises every style/fade combination, runs Rust workspace tests, builds the `.aex`, validates the PE/x64 architecture and Adobe exports, enforces the 20 MiB cap, and uploads the standalone AEX artifact.

Local C++ engine checks:

```powershell
cmake -S . -B build-native -DCMAKE_BUILD_TYPE=Release
cmake --build build-native --config Release --parallel
ctest --test-dir build-native -C Release --output-on-failure
python tools/verify_compact_assets.py
python tools/test_real_assets.py --library build-native/Release/distressor_engine.dll
```

Native plug-in build (Windows x64):

```powershell
rustup target add x86_64-pc-windows-msvc
cargo test --release --target x86_64-pc-windows-msvc --workspace -- --test-threads=1
cargo build --release --target x86_64-pc-windows-msvc -p texturelabs-distressor-ae
```

## Verification boundary

C++ tests verify resource decoding, finite/bounded/deterministic alpha output and the 70 style/fade combinations. They do not prove pixel-for-pixel parity with Photoshop's full renderer. The original UXP script invokes Photoshop-specific Pattern Fill, Hard Mix, Gradient Shape Burst, layer effects, blend ranges, transforms and masks. Those stages still require reference renders from Photoshop for a parity assessment. A successful Windows Actions build and an After Effects host-load test remain separate acceptance checks.
