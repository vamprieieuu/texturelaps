#!/usr/bin/env python3
"""Verify all compact WebP pattern resources embedded by the AEX."""
from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "plugin" / "assets"
MANIFEST = ASSETS / "patterns_manifest.json"


def main() -> int:
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    entries = manifest.get("patterns", [])
    if manifest.get("psd_files") != 19 or manifest.get("pattern_count") != 31 or len(entries) != 31:
        raise SystemExit("manifest must describe the 19 source PSD files and all 31 extracted patterns")

    total = 0
    seen: set[str] = set()
    for index, entry in enumerate(entries):
        rel = entry.get("compact_asset")
        if not rel or rel in seen:
            raise SystemExit(f"missing or duplicate compact asset at index {index}")
        seen.add(rel)
        path = ASSETS / rel
        if not path.is_file():
            raise SystemExit(f"missing compact pattern: {path}")
        payload = path.read_bytes()
        total += len(payload)
        if hashlib.sha256(payload).hexdigest() != entry.get("compact_sha256"):
            raise SystemExit(f"compact pattern hash mismatch: {path.name}")
        with Image.open(path) as image:
            if image.format != "WEBP" or image.size != (entry.get("compact_width"), entry.get("compact_height")):
                raise SystemExit(f"compact pattern format/dimensions mismatch: {path.name}")
        if entry.get("compact_scale") != 0.70 or entry.get("compact_quality") != 95:
            raise SystemExit(f"unexpected compact encoding settings: {path.name}")
        if entry.get("compact_max_codec_error", 999) > 8:
            raise SystemExit(f"WebP codec error exceeds limit: {path.name}")

    files = {p.relative_to(ASSETS).as_posix() for p in (ASSETS / "compact_patterns").glob("*.webp")}
    if files != seen:
        raise SystemExit(f"compact folder differs from manifest: missing={sorted(seen-files)} extra={sorted(files-seen)}")
    if total >= 17_000_000:
        raise SystemExit(f"embedded resource budget exceeded: {total} bytes")
    print(f"Verified {len(seen)} compact WebP patterns: {total} bytes; maximum codec error <= 8 at encoded dimensions.")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (KeyError, OSError, ValueError, json.JSONDecodeError) as exc:
        print(f"compact pattern verification failed: {exc}", file=sys.stderr)
        raise SystemExit(1)
