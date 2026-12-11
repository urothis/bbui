#!/usr/bin/env python3
"""Regenerate BBUI's Latin Evangelion font subsets from official OFL sources.

Requires ``fonttools==4.61.1``. The source uses Next's Latin subset; hosts can
replace a role path with a full font when they need broader script coverage.
This script is only for asset maintenance and is not part of the build.
"""

from io import BytesIO
from pathlib import Path
from urllib.request import urlopen

from fontTools import subset
from fontTools.ttLib import TTFont


REVISION = "97b86ff6f36da243cc5de16185f9e82eebec2970"
SOURCE = f"https://raw.githubusercontent.com/google/fonts/{REVISION}/ofl"
DESTINATION = Path(__file__).resolve().parents[1] / "assets/fonts/evangelion"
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


def main() -> None:
    destination = DESTINATION
    destination.mkdir(parents=True, exist_ok=True)
    chars = "".join(chr(codepoint) for codepoint in range(32, 383))
    chars += "—–•…°±×÷←→↑↓≤≥≠∞□■△▲▽▼◆◇○●＋－ー％｜：．，・"
    for name, (slug, filename) in FONTS.items():
        font = TTFont(BytesIO(source_bytes(slug, filename)))
        options = subset.Options()
        options.layout_features = ["*"]
        options.name_IDs = ["*"]
        options.name_legacy = True
        options.name_languages = ["*"]
        subsetter = subset.Subsetter(options=options)
        subsetter.populate(text=chars)
        subsetter.subset(font)
        font.save(destination / f"{name}.ttf")
        license_path = destination / f"OFL-{slug}.txt"
        if not license_path.exists():
            license_path.write_bytes(source_bytes(slug, "OFL.txt"))


if __name__ == "__main__":
    main()
