"""Encode the actual Chrome captures from test_site.cjs --documents."""
from pathlib import Path
import sys

from PIL import Image


def capture(index):
    with Image.open(Path("target/document-frames") / f"{index:04d}.png") as image:
        return image.convert("RGB").resize((1120, 704), Image.Resampling.LANCZOS)


if __name__ == "__main__":
    frames = [capture(i) for i in range(int(sys.argv[1]))]
    frames[0].save(
        "docs/visuals/site/documents.webp",
        save_all=True,
        append_images=frames[1:],
        duration=[135] * (len(frames) - 1) + [950],
        loop=0,
        quality=88,
    )
