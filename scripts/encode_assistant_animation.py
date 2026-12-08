"""Encode assistant showcase frames sampled at 60 Hz as an animated WebP."""

from pathlib import Path
import sys

from PIL import Image


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: encode_assistant_animation.py FRAME_DIR OUTPUT.webp", file=sys.stderr)
        return 2
    frames = sorted(Path(sys.argv[1]).glob("frame-*.png"))
    if len(frames) not in (120, 240):
        print(f"expected 120 or 240 frames; found {len(frames)}", file=sys.stderr)
        return 1
    images = []
    source_size = None
    output_size = None
    for path in frames:
        with Image.open(path) as frame:
            if source_size is None:
                source_size = frame.size
                output_size = (840, round(frame.height * 840 / frame.width))
            elif frame.size != source_size:
                print(f"frame size changed: {path}: {frame.size} != {source_size}", file=sys.stderr)
                return 1
            images.append(frame.convert("RGB").resize(output_size, Image.Resampling.LANCZOS))
    # Each group of three frames lasts 50 ms: 60 samples per second.
    durations = [16 if index % 3 == 0 else 17 for index in range(len(frames))]
    images[0].save(
        sys.argv[2],
        format="WEBP",
        save_all=True,
        append_images=images[1:],
        duration=durations,
        loop=0,
        quality=82,
        method=6,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
