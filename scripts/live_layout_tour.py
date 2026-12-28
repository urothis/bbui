"""Encode the live Chromium viewport, selection and shortcut captures."""
import json
from pathlib import Path

from PIL import Image

source = Path("target/live-layout")
durations = json.loads((source / "durations.json").read_text())
frames = []
for index in range(len(durations)):
    with Image.open(source / f"{index}.png") as capture:
        # Preserve logical pixel widths while the browser window resizes.
        frame = Image.new("RGB", (1400, 880), "#060a10")
        frame.paste(capture, (0, 0))
        frames.append(frame)

frames[0].save(
    "docs/visuals/site/live-layout.webp",
    save_all=True,
    append_images=frames[1:],
    duration=durations,
    loop=0,
    lossless=True,
    method=4,
)
