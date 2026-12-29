"""Encode the live Chromium viewport, selection and shortcut captures."""
import json
import argparse
from pathlib import Path

from PIL import Image

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--links", action="store_true", help="Encode the link gesture tour")
parser.add_argument("--interactions", action="store_true")
parser.add_argument("--continuous", action="store_true")
parser.add_argument("--anchors", action="store_true")
args = parser.parse_args()
name = next((name for enabled, name in [
    (args.anchors, "anchors"),
    (args.continuous, "continuous"),
    (args.interactions, "interactions"),
    (args.links, "link-selection"),
] if enabled), "live-layout")
source = Path("target") / name
durations = json.loads((source / "durations.json").read_text())
frames = []
for index in range(len(durations)):
    with Image.open(source / f"{index}.png") as capture:
        if args.anchors:
            frames.append(capture.convert("RGB"))
            continue
        # Preserve logical pixel widths while the browser window resizes.
        frame = Image.new("RGB", (1400, 880), "#060a10")
        frame.paste(capture, (0, 0))
        frames.append(frame)

frames[0].save(
    f"docs/visuals/site/{name}.webp",
    save_all=True,
    append_images=frames[1:],
    duration=durations,
    loop=0,
    lossless=True,
    method=4,
)
