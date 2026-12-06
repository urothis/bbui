"""Encode the assistant showcase's 120 captured frames as a 60 fps WebP."""

from pathlib import Path
import sys

from PIL import Image


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: encode_assistant_animation.py FRAME_DIR OUTPUT.webp", file=sys.stderr)
        return 2
    frames = sorted(Path(sys.argv[1]).glob("frame-*.png"))
    if len(frames) != 120:
        print(f"expected 120 frames; found {len(frames)}", file=sys.stderr)
        return 1
    images = []
    for path in frames:
        with Image.open(path) as frame:
            images.append(frame.convert("RGB").resize((840, 585), Image.Resampling.LANCZOS))
    # 40 × 16 ms + 80 × 17 ms = exactly two seconds for 120 frames.
    durations = [16 if index % 3 == 0 else 17 for index in range(120)]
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
