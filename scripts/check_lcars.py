#!/usr/bin/env python3
"""Check the LCARS method inventory, local visual evidence and animation timing."""
from pathlib import Path
import re

from PIL import Image
from eva.capture_animations import encoded_durations

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs/lcars"


def main() -> None:
    coverage = (DOCS / "coverage.md").read_text()
    table = coverage.split("## Frame comparison")[0]
    inventory = set(re.findall(r"`([a-z_]+)`", table))
    methods = {
        name
        for source in (ROOT / "crates/bbui_lcars/src").rglob("*.rs")
        for name in re.findall(r"^\s*pub fn (\w+)", source.read_text(), re.MULTILINE)
    }
    if methods != inventory:
        raise ValueError(f"Undocumented {methods - inventory}, stale {inventory - methods}")
    for link in set(re.findall(r"\]\(([^)]+)\)", coverage)):
        path = DOCS / link
        if not path.is_file():
            raise FileNotFoundError(path)
        if path.suffix in {".jpg", ".png"}:
            with Image.open(path) as image:
                image.verify()
    for name, seconds in (("diagnostics", 4), ("stations", 8)):
        path = DOCS / f"{name}.webp"
        if encoded_durations(path) != [17, 17, 16] * (seconds * 20):
            raise ValueError(f"Incorrect 60 fps timing in {path}")
        with Image.open(path) as image:
            if image.size != (1120, 720) or image.info.get("loop") != 0:
                raise ValueError(f"Check station resolution and loop in {path}")
    print(f"LCARS covers {len(methods)} public method names and two 60 fps loops")


if __name__ == "__main__":
    main()
