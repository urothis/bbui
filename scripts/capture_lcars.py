#!/usr/bin/env python3
"""Render LCARS at 60 fps and verify both lossless WebP loops. Requires Pillow and a GPU."""

import os
from pathlib import Path
import subprocess
import tempfile

from PIL import Image
from eva.capture_animations import encoded_durations

ROOT = Path(__file__).resolve().parents[1]


def encode(directory: Path, name: str, start: int, seconds: int) -> None:
    durations = [17, 17, 16] * (20 * seconds)
    frames = []
    for i in range(start, start + len(durations)):
        pixels = (directory / f"{i:03}.rgba").read_bytes()
        frame = Image.frombytes("RGBA", (1120, 720), pixels).convert("RGB")
        if frames and frame.tobytes() == frames[-1].tobytes():
            raise RuntimeError(f"{name}: duplicate frame {i}")
        frames.append(frame)

    output = directory / f"{name}.webp"
    frames[0].save(
        output, save_all=True, append_images=frames[1:], duration=durations,
        loop=0, lossless=True, method=4,
    )
    if encoded_durations(output) != durations:
        raise RuntimeError(f"{name}: incorrect 60 fps timing")
    with Image.open(output) as animation:
        for i, frame in enumerate(frames):
            animation.seek(i)
            if animation.convert("RGB").tobytes() != frame.tobytes():
                raise RuntimeError(f"{name}: pixel mismatch at frame {i}")
    (ROOT / "docs/lcars" / output.name).write_bytes(output.read_bytes())
    print(f"{name}: {len(frames)} verified frames in {seconds} seconds")


def main() -> None:
    with tempfile.TemporaryDirectory() as temp:
        subprocess.run(
            ["cargo", "test", "--locked", "-p", "bbui_lcars", "--example", "console",
             "capture_console", "--", "--ignored"],
            cwd=ROOT, env={**os.environ, "BBUI_LCARS_FRAMES": temp}, check=True,
        )
        encode(Path(temp), "diagnostics", 0, 4)
        encode(Path(temp), "stations", 240, 8)


if __name__ == "__main__":
    main()
