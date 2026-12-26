#!/usr/bin/env python3
"""Regenerate BBUI's Eva font subsets from official OFL sources.

Requires ``fonttools==4.61.1``. The Mincho subset also contains Japanese glyphs
used by BBUI's source examples. Hosts can replace a role with a full font when
they need arbitrary Japanese text.
This script is only for asset maintenance and is not part of the build.
"""

import argparse
from io import BytesIO
from pathlib import Path
from urllib.request import urlopen

from fontTools import subset
from fontTools.ttLib import TTFont


REVISION = "97b86ff6f36da243cc5de16185f9e82eebec2970"
SOURCE = f"https://raw.githubusercontent.com/google/fonts/{REVISION}/ofl"
FONT_ROOT = Path(__file__).resolve().parents[2] / "assets/fonts"
FONTS = {
    "barlow-condensed-medium": ("barlowcondensed", "BarlowCondensed-Medium.ttf"),
    "barlow-condensed-bold": ("barlowcondensed", "BarlowCondensed-Bold.ttf"),
    "shippori-mincho-extra-bold": ("shipporiminchob1", "ShipporiMinchoB1-ExtraBold.ttf"),
    "newsreader": ("newsreader", "Newsreader[opsz,wght].ttf"),
    "league-gothic": ("leaguegothic", "LeagueGothic[wdth].ttf"),
    "share-tech-mono": ("sharetechmono", "ShareTechMono-Regular.ttf"),
    "archivo": ("archivo", "Archivo[wdth,wght].ttf"),
    "courier-prime-regular": ("courierprime", "CourierPrime-Regular.ttf"),
    "courier-prime-bold": ("courierprime", "CourierPrime-Bold.ttf"),
    "geist": ("geist", "Geist[wght].ttf"),
    "geist-mono": ("geistmono", "GeistMono[wght].ttf"),
}


def source_bytes(slug: str, filename: str) -> bytes:
    with urlopen(f"{SOURCE}/{slug}/{filename}", timeout=60) as response:
        return response.read()


def static_japanese_chars() -> str:
    """Collect source-example glyphs without shipping an unused 15 MB face."""
    root = Path(__file__).resolve().parents[2]
    characters = set()
    for path in sorted((root / "crates").glob("**/*.rs")):
        for character in path.read_text(encoding="utf-8"):
            codepoint = ord(character)
            if (
                0x3000 <= codepoint <= 0x30FF
                or 0x3400 <= codepoint <= 0x9FFF
                or 0xFF00 <= codepoint <= 0xFFEF
            ):
                characters.add(character)
    return "".join(sorted(characters))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mincho-only", action="store_true", help="update just the source Japanese face")
    args = parser.parse_args()
    chars = "".join(chr(codepoint) for codepoint in range(32, 383))
    chars += "—–•…°±×÷←→↑↓≤≥≠∞□■△▲▽▼◆◇○●＋－ー％｜：．，・"
    for name, (slug, filename) in FONTS.items():
        if args.mincho_only and name != "shippori-mincho-extra-bold":
            continue
        font = TTFont(BytesIO(source_bytes(slug, filename)), recalcTimestamp=False)
        options = subset.Options()
        options.layout_features = ["*"]
        options.name_IDs = ["*"]
        options.name_legacy = True
        options.name_languages = ["*"]
        subsetter = subset.Subsetter(options=options)
        subsetter.populate(
            text=chars + (static_japanese_chars() if name == "shippori-mincho-extra-bold" else "")
        )
        subsetter.subset(font)
        destination = FONT_ROOT / ("barlow" if slug == "barlowcondensed" else "eva")
        destination.mkdir(parents=True, exist_ok=True)
        font.save(destination / f"{name}.ttf")
        license_path = destination / f"OFL-{slug}.txt"
        if not license_path.exists():
            license_path.write_bytes(source_bytes(slug, "OFL.txt"))


if __name__ == "__main__":
    main()
