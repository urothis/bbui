#!/usr/bin/env python3
"""Capture a full two-second, 60 fps cycle of indicator borders and glows."""

from __future__ import annotations

import os
from pathlib import Path
import subprocess
import tempfile

from PIL import Image, ImageChops


ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "docs/visuals/animations/indicators-gradient.webp"
FRAME_COUNT = 120
SIZE = (850, 460)
CROP = (184, 292, 590, 390)
FILL_POINTS = {"tag": (21, 63), "badge": (146, 63), "hint": (181, 63)}


def encoded_durations(path: Path) -> list[int]:
    data = path.read_bytes()
    if data[:4] != b"RIFF" or data[8:12] != b"WEBP":
        raise RuntimeError(f"{path}: invalid WebP container")
    durations = []
    offset = 12
    while offset + 8 <= len(data):
        kind = data[offset : offset + 4]
        size = int.from_bytes(data[offset + 4 : offset + 8], "little")
        if kind == b"ANMF":
            durations.append(int.from_bytes(data[offset + 20 : offset + 23], "little"))
        offset += 8 + size + (size & 1)
    return durations


def encode(frames_dir: Path) -> None:
    paths = sorted(frames_dir.glob("[0-9][0-9][0-9].png"))
    if len(paths) != FRAME_COUNT:
        raise RuntimeError(f"expected {FRAME_COUNT} frames, found {len(paths)}")
    frames = []
    for path in paths:
        with Image.open(path) as raw:
            if raw.size != SIZE:
                raise RuntimeError(f"{path}: expected {SIZE}, found {raw.size}")
            frames.append(raw.convert("RGB").crop(CROP))
    changed = sum(
        ImageChops.difference(previous, current).getbbox() is not None
        for previous, current in zip(frames, frames[1:])
    )
    if changed < 110:
        raise RuntimeError(f"only {changed} of 119 frame transitions changed")
    for label, point in FILL_POINTS.items():
        fill_changes = sum(
            previous.getpixel(point) != current.getpixel(point)
            for previous, current in zip(frames, frames[1:])
        )
        if fill_changes < 110:
            raise RuntimeError(f"{label} fill changed on only {fill_changes} of 119 transitions")
    durations = [(17, 17, 16)[index % 3] for index in range(FRAME_COUNT)]
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    frames[0].save(
        OUTPUT, format="WEBP", save_all=True, append_images=frames[1:],
        duration=durations, loop=0, lossless=True, method=5,
    )
    stored = encoded_durations(OUTPUT)
    if len(stored) != FRAME_COUNT or sum(stored) != 2000 or set(stored) != {16, 17}:
        raise RuntimeError(f"{OUTPUT}: incorrect 60 fps timing or frame count")
    print(f"Wrote {OUTPUT.relative_to(ROOT)} ({len(stored)} frames, {sum(stored)} ms)")


def main() -> None:
    with tempfile.TemporaryDirectory(prefix="bbui-indicators-") as directory:
        env = os.environ.copy()
        env["BBUI_INDICATOR_FRAMES_DIR"] = directory
        subprocess.run(
            ["cargo", "test", "-p", "bbui", "--example", "indicators",
             "capture_indicators_gradient_animation", "--locked", "--", "--ignored"],
            cwd=ROOT, env=env, check=True,
        )
        encode(Path(directory))


if __name__ == "__main__":
    main()
