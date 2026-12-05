#!/usr/bin/env python3
"""Capture and encode the real BBUI skeleton pulse at 60 fps."""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import tempfile

from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parent.parent
FRAMES = 120


def encode(frames_dir: Path, output: Path) -> None:
    paths = sorted(frames_dir.glob("[0-9][0-9][0-9].png"))
    if len(paths) != FRAMES:
        raise RuntimeError(f"expected {FRAMES} frames, got {len(paths)}")
    images = []
    for path in paths:
        with Image.open(path) as source:
            if source.size != (1000, 640):
                raise RuntimeError(f"unexpected frame size: {path}")
            images.append(source.convert("RGB"))
    changes = sum(
        ImageChops.difference(previous, current).getbbox() is not None
        for previous, current in zip(images, images[1:], strict=False)
    )
    if changes < 110:
        raise RuntimeError(f"only {changes} of 119 frame transitions changed")
    output.parent.mkdir(parents=True, exist_ok=True)
    durations = [(17, 17, 16)[index % 3] for index in range(FRAMES)]
    images[0].save(
        output,
        format="WEBP",
        save_all=True,
        append_images=images[1:],
        duration=durations,
        loop=0,
        lossless=True,
        method=5,
    )
    print(f"{output}: {FRAMES} frames over 2 seconds, {changes} changing transitions")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--frames-dir", type=Path)
    args = parser.parse_args()
    output = ROOT / "docs/visuals/animations/skeleton-pulse.webp"
    if args.frames_dir:
        encode(args.frames_dir, output)
        return
    with tempfile.TemporaryDirectory(prefix="bbui-skeleton-") as temporary:
        frames_dir = Path(temporary)
        subprocess.run(
            [
                "cargo", "test", "-p", "bbui", "--example", "skeleton_gallery",
                "capture_animation", "--locked", "--", "--ignored", "--nocapture",
            ],
            cwd=ROOT,
            env={**os.environ, "BBUI_SKELETON_CAPTURE_DIR": str(frames_dir)},
            check=True,
        )
        encode(frames_dir, output)


if __name__ == "__main__":
    main()
