#!/usr/bin/env python3
"""Verify every Evangelion component has complete 60 Hz gallery media."""

from __future__ import annotations

import re
from pathlib import Path

from PIL import Image, ImageChops

from capture_evangelion_animations import encoded_durations, frame_count_for


ROOT = Path(__file__).resolve().parent.parent
AUDIT = ROOT / "docs/evangelion-source-audit.md"
COVERAGE = ROOT / "docs/evangelion-visual-coverage.md"
CLIP = re.compile(r"\(visuals/animations/(evangelion-[^)]+\.webp)\)")


def audited_components() -> list[str]:
    return [
        match.group(1)
        for line in AUDIT.read_text().splitlines()
        if (match := re.match(r"\| \[([^]]+)\]\(https://www\.ff\.bio/", line))
    ]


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


def check() -> list[str]:
    errors: list[str] = []
    audited = audited_components()
    mapped = mapped_components()
    if len(audited) != 42 or len(set(audited)) != 42:
        errors.append(f"source audit has {len(audited)} rows, expected 42 unique entries")
    for name in sorted(set(audited) - mapped.keys()):
        errors.append(f"missing visual coverage: {name}")
    for name in sorted(mapped.keys() - set(audited)):
        errors.append(f"visual coverage has no source audit row: {name}")
    for name, clips in mapped.items():
        if not clips:
            errors.append(f"{name}: no gallery clip")

    gallery_clips = {clip for clips in mapped.values() for clip in clips}
    gallery_clips.add("evangelion-gallery.webp")
    for name in sorted(gallery_clips):
        path = ROOT / "docs/visuals/animations" / name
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
            screenshot = ROOT / "docs/visuals/examples" / f"{stem}-{kind}.png"
            if not screenshot.is_file():
                errors.append(f"missing {kind} screenshot: {screenshot.name}")
                continue
            try:
                with Image.open(screenshot) as image:
                    image.verify()
            except (OSError, ValueError) as error:
                errors.append(f"invalid screenshot {screenshot.name}: {error}")
    print(f"{len(audited)} audited components; {len(mapped)} coverage rows; "
          f"{len(gallery_clips)} gallery clips")
    return errors


if __name__ == "__main__":
    failures = check()
    for failure in failures:
        print(f"FAIL: {failure}")
    raise SystemExit(bool(failures))
