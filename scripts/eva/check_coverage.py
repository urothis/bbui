#!/usr/bin/env python3
"""Verify every Eva component has complete 60 Hz gallery media."""

from __future__ import annotations

import argparse
import json
import re
import urllib.request
from html.parser import HTMLParser
from pathlib import Path

from PIL import Image, ImageChops

from capture_animations import encoded_durations, frame_count_for


ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "docs/eva/source-audit.md"
MANIFEST = ROOT / "docs/eva/source-manifest.json"
COVERAGE = ROOT / "docs/eva/visual-coverage.md"
CLIP = re.compile(r"\(\.\./visuals/eva/animations/([^)]+\.webp)\)")
STILL = re.compile(r"\(\.\./visuals/eva/examples/([a-z0-9-]+\.png)\)")


def audited_components() -> dict[str, str]:
    return {
        match.group(1): match.group(2)
        for line in AUDIT.read_text().splitlines()
        if (match := re.match(r"\| \[([^]]+)\]\((https://www\.ff\.bio/ui/evangelion/(?:components|blocks)/[^)]+)\)", line))
    }


def source_inventory() -> tuple[dict[str, str], int]:
    manifest = json.loads(MANIFEST.read_text())
    rows = manifest["components"] + manifest["blocks"]
    if len(manifest["components"]) != 42 or len(manifest["blocks"]) != 1:
        raise ValueError("source manifest must have 42 components and one block")
    inventory = {row["name"]: row["url"] for row in rows}
    if len(inventory) != len(rows):
        raise ValueError("duplicate source manifest name")
    if any(row.get("parity") not in {"open", "verified", "media-adapted"} for row in rows):
        raise ValueError("every source entry needs explicit open/verified/media-adapted parity")
    return inventory, sum(row["parity"] == "verified" for row in rows)


class SourceLinks(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.links: set[str] = set()

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag != "a":
            return
        href = dict(attrs).get("href") or ""
        if re.fullmatch(r"/ui/evangelion/(?:components|blocks)/[a-z-]+", href):
            self.links.add("https://www.ff.bio" + href)


def check_upstream(inventory: dict[str, str]) -> list[str]:
    with urllib.request.urlopen("https://www.ff.bio/ui/evangelion", timeout=20) as response:
        html = response.read().decode("utf-8")
    links = SourceLinks()
    links.feed(html)
    if not links.links:
        return ["source navigation could not be parsed"]
    errors = []
    for url in sorted(links.links - set(inventory.values())):
        errors.append(f"untracked source entry: {url}")
    for url in sorted(set(inventory.values()) - links.links):
        errors.append(f"manifest entry missing upstream: {url}")
    return errors


def mapped_components() -> dict[str, list[str]]:
    mapped: dict[str, list[str]] = {}
    for line in COVERAGE.read_text().splitlines():
        match = re.match(r"\| ([^|]+) \| (.*) \|$", line)
        if match and match.group(1) not in {"Component", "---"}:
            name = match.group(1).strip()
            if name in mapped:
                raise ValueError(f"duplicate visual coverage row: {name}")
            mapped[name] = CLIP.findall(match.group(2))
    return mapped


def check(*, upstream: bool = False) -> list[str]:
    errors: list[str] = []
    inventory, verified = source_inventory()
    audited = audited_components()
    mapped = mapped_components()
    if upstream:
        errors.extend(check_upstream(inventory))
    for name in sorted(inventory.keys() - audited.keys()):
        errors.append(f"source entry missing from audit: {name}")
    for name in sorted(audited.keys() - inventory.keys()):
        errors.append(f"audit entry absent from source manifest: {name}")
    for name in sorted(inventory.keys() & audited.keys()):
        if inventory[name] != audited[name]:
            errors.append(f"source URL mismatch: {name}")
    for name in sorted(set(audited) - mapped.keys()):
        errors.append(f"missing visual coverage: {name}")
    for name in sorted(mapped.keys() - set(audited)):
        errors.append(f"visual coverage has no source audit row: {name}")
    for name, clips in mapped.items():
        if not clips:
            errors.append(f"{name}: no gallery clip")

    gallery_clips = {clip for clips in mapped.values() for clip in clips}
    gallery_clips.add("overview.webp")
    for name in sorted(gallery_clips):
        path = ROOT / "docs/visuals/eva/animations" / name
        if not path.is_file():
            errors.append(f"missing WebP: {name}")
            continue
        expected = frame_count_for(name.removesuffix(".webp"))
        try:
            durations = encoded_durations(path)
            with Image.open(path) as image:
                actual_frames = image.n_frames
                image.seek(image.n_frames - 1)
                image.load()
                image.seek(0)
                previous = image.convert("RGB")
                changed = False
                for frame in range(1, image.n_frames):
                    image.seek(frame)
                    current = image.convert("RGB")
                    if ImageChops.difference(previous, current).getbbox() is not None:
                        changed = True
                        break
                    previous = current
        except (OSError, RuntimeError, ValueError) as error:
            errors.append(f"invalid WebP {name}: {error}")
            continue
        if len(durations) != expected or actual_frames != expected:
            errors.append(
                f"{name}: {len(durations)} encoded/{actual_frames} decoded samples; "
                f"expected {expected}"
            )
        if not changed:
            errors.append(f"{name}: no pixels change across encoded frames")
        expected_duration = expected * 1000 // 60
        if sum(durations) != expected_duration or any(
            duration not in (16, 17) for duration in durations
        ):
            errors.append(
                f"{name}: {sum(durations)} ms with {sorted(set(durations))} ms frames; "
                f"expected {expected_duration} ms at 60 Hz"
            )
        stem = name.removesuffix(".webp")
        for kind in ("dark", "light"):
            screenshot = ROOT / "docs/visuals/eva/examples" / f"{stem}-{kind}.png"
            if not screenshot.is_file():
                errors.append(f"missing {kind} screenshot: {screenshot.name}")
                continue
            try:
                with Image.open(screenshot) as image:
                    image.verify()
            except (OSError, ValueError) as error:
                errors.append(f"invalid screenshot {screenshot.name}: {error}")
    for name in sorted(set(STILL.findall(COVERAGE.read_text()))):
        screenshot = ROOT / "docs/visuals/eva/examples" / name
        if not screenshot.is_file():
            errors.append(f"missing linked screenshot: {name}")
            continue
        try:
            with Image.open(screenshot) as image:
                if image.width <= 0 or image.height <= 0:
                    errors.append(f"empty linked screenshot: {name}")
                image.verify()
        except (OSError, ValueError) as error:
            errors.append(f"invalid linked screenshot {name}: {error}")
    print(f"{len(inventory)} source entries; {len(audited)} audit rows; "
          f"{verified} source-verified; {len(mapped)} coverage rows; "
          f"{len(gallery_clips)} gallery clips")
    return errors


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--check-upstream", action="store_true",
                        help="compare the committed source manifest with the live source navigation")
    args = parser.parse_args()
    failures = check(upstream=args.check_upstream)
    for failure in failures:
        print(f"FAIL: {failure}")
    raise SystemExit(bool(failures))
