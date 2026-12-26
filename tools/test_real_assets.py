#!/usr/bin/env python3
"""Feed the 31 compact PSD-derived WebP textures into the native C ABI and exercise all styles."""
from __future__ import annotations

import argparse
import ctypes
import json
import math
from pathlib import Path

from PIL import Image, ImageDraw


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--library", type=Path, required=True)
    ap.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    args = ap.parse_args()
    root = args.root.resolve()
    manifest = json.loads((root / "plugin/assets/patterns_manifest.json").read_text(encoding="utf-8"))

    lib = ctypes.CDLL(str(args.library.resolve()))
    u8p = ctypes.POINTER(ctypes.c_uint8)
    f32p = ctypes.POINTER(ctypes.c_float)
    lib.texturelabs_distressor_set_pattern.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_int, u8p, ctypes.c_size_t]
    lib.texturelabs_distressor_set_pattern.restype = ctypes.c_int
    lib.texturelabs_distressor_patterns_ready.argtypes = []
    lib.texturelabs_distressor_patterns_ready.restype = ctypes.c_int
    lib.texturelabs_distressor_render_alpha.argtypes = [f32p, ctypes.c_int, ctypes.c_int, f32p, ctypes.c_int]
    lib.texturelabs_distressor_render_alpha.restype = ctypes.c_int

    for index, entry in enumerate(manifest["patterns"]):
        path = root / "plugin/assets" / entry.get("compact_asset", entry["asset"])
        with Image.open(path) as image:
            gray = image.convert("L")
            width, height = gray.size
            if "compact_width" in entry and (width, height) != (entry["compact_width"], entry["compact_height"]):
                raise SystemExit(f"compact texture dimensions mismatch: {entry['name']}")
            raw = gray.tobytes()
        backing = (ctypes.c_uint8 * len(raw)).from_buffer_copy(raw)
        result = lib.texturelabs_distressor_set_pattern(index, width, height, backing, len(raw))
        if result != 1:
            raise SystemExit(f"native rejected pattern {index}: {entry['name']}")
    if lib.texturelabs_distressor_patterns_ready() != 1:
        raise SystemExit("native engine did not report all 31 real pattern resources ready")

    width, height = 320, 240
    image = Image.new("L", (width, height), 0)
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle((28, 24, 292, 216), radius=24, fill=255)
    draw.ellipse((85, 64, 235, 202), fill=224)
    source_values = [value / 255.0 for value in image.tobytes()]
    source_values[(height // 2) * width + width // 2] = 0.375  # preserve fractional alpha too
    source = (ctypes.c_float * len(source_values))(*source_values)

    exercised = 0
    for style in range(14):
        for fade_style in range(5):
            values = (ctypes.c_float * 10)(
                float(style), 100.0, 25.0, 82.0, 0.0, 64.0, 18.0,
                78.0, float(fade_style), 7.0,
            )
            frame_a = (ctypes.c_float * len(source_values))(*source_values)
            frame_b = (ctypes.c_float * len(source_values))(*source_values)
            if lib.texturelabs_distressor_render_alpha(frame_a, width, height, values, 13) != 1:
                raise SystemExit(f"native render failed: style={style}, fade={fade_style}")
            if lib.texturelabs_distressor_render_alpha(frame_b, width, height, values, 13) != 1:
                raise SystemExit(f"repeat native render failed: style={style}, fade={fade_style}")
            if bytes(frame_a) != bytes(frame_b):
                raise SystemExit(f"non-deterministic render: style={style}, fade={fade_style}")
            output = list(frame_a)
            if any(not math.isfinite(v) or v < 0.0 or v > 1.0 for v in output):
                raise SystemExit(f"invalid alpha sample: style={style}, fade={fade_style}")
            if output == list(source):
                raise SystemExit(f"no alpha change observed: style={style}, fade={fade_style}")
            exercised += 1

    print(f"Exercised {exercised} style/fade combinations with all 31 compact PSD-derived patterns; float alpha output is deterministic and bounded.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
