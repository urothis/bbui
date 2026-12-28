"""Check the Chrome --defaults captures or refresh the references and tour."""
from pathlib import Path
import sys

from PIL import Image, ImageChops

source = Path("target/defaults")
references = Path("docs/visuals/site/defaults")
update = "--update" in sys.argv
references.mkdir(parents=True, exist_ok=True)
failed = []
for name in ("buttons", "assistant", "light", "markdown", "width-390", "width-320"):
    actual = Image.open(source / f"{name}.png").convert("RGB")
    reference = references / f"{name}.png"
    if update:
        actual.save(reference)
        continue
    expected = Image.open(reference).convert("RGB")
    if actual.size != expected.size:
        failed.append(name)
        continue
    diff = ImageChops.difference(actual, expected).convert("L")
    # Allow small antialiasing differences across Chromium builds.
    changed = sum(diff.histogram()[32:]) / (actual.width * actual.height)
    print(f"{name} changed by {changed:.2%}")
    if changed > 0.002:
        diff.save(source / f"{name}-diff.png")
        failed.append(name)
if failed:
    raise SystemExit(f"Review changed scenes in {source}: {failed}")

if update:
    frames, durations = [], []
    for path in sorted(source.glob("[0-9][0-9][0-9]-*.png")):
        frame = Image.new("RGB", (1400, 880), "#19232e")
        shot = Image.open(path).convert("RGB")
        frame.paste(shot, ((frame.width - shot.width) // 2, (frame.height - shot.height) // 2))
        frames.append(frame.resize((1120, 704), Image.Resampling.LANCZOS))
        durations.append(int(path.stem.split("-")[1]))
    frames[0].save(references / "tour.webp", save_all=True, append_images=frames[1:],
                   duration=durations, loop=0, quality=92)
