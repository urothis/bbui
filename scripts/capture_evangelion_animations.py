#!/usr/bin/env python3
"""Capture and verify a complete 60 fps Evangelion gallery gradient cycle."""

from __future__ import annotations

import os
import argparse
from contextlib import nullcontext
from pathlib import Path
import subprocess
import tempfile

from PIL import Image, ImageChops


ROOT = Path(__file__).resolve().parent.parent
FRAME_COUNT = 120


def encoded_durations(path: Path) -> list[int]:
    data = path.read_bytes()
    if data[:4] != b"RIFF" or data[8:12] != b"WEBP":
        raise RuntimeError(f"{path}: invalid WebP")
    durations = []
    offset = 12
    while offset + 8 <= len(data):
        kind = data[offset:offset + 4]
        size = int.from_bytes(data[offset + 4:offset + 8], "little")
        if kind == b"ANMF":
            durations.append(int.from_bytes(data[offset + 20:offset + 23], "little"))
        offset += 8 + size + (size & 1)
    return durations


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--overlay", action="store_true", help="capture the overlay gallery")
    parser.add_argument("--telemetry", action="store_true", help="capture the telemetry gallery")
    parser.add_argument("--gauges", action="store_true", help="capture the Progress and Meter gallery")
    parser.add_argument("--charts", action="store_true", help="capture the chart gallery")
    parser.add_argument("--signals", action="store_true", help="capture the signal gallery")
    parser.add_argument("--sync-block", action="store_true", help="capture the sync block gallery")
    parser.add_argument("--waveform", action="store_true", help="capture the waveform gallery")
    parser.add_argument("--hex-field", action="store_true", help="capture the hex field gallery")
    parser.add_argument("--connectors", action="store_true", help="capture the connectors gallery")
    parser.add_argument("--logic-flow", action="store_true", help="capture the logic flow gallery")
    parser.add_argument("--system-map", action="store_true", help="capture the system map gallery")
    parser.add_argument("--core-controls", action="store_true", help="capture the core controls gallery")
    parser.add_argument("--readouts", action="store_true", help="capture the source-shaped readout gallery")
    parser.add_argument("--badges", action="store_true", help="capture all six source Badge treatments")
    parser.add_argument("--catalog", action="store_true", help="capture display and data component states")
    parser.add_argument("--modals", action="store_true", help="capture Dialog, Alert Dialog and Emergency states")
    parser.add_argument("--frames-dir", type=Path, help="encode previously captured frames")
    args = parser.parse_args()
    if sum((args.overlay, args.telemetry, args.gauges, args.charts, args.signals, args.sync_block, args.waveform, args.hex_field, args.connectors, args.logic_flow, args.system_map, args.core_controls, args.readouts, args.badges, args.catalog, args.modals)) > 1:
        parser.error("choose one gallery")
    if args.modals:
        example, size, prefix = "evangelion_modal_gallery", (1280, 700), "evangelion-modal-gallery"
    elif args.catalog:
        example, size, prefix = "evangelion_catalog_gallery", (1600, 860), "evangelion-catalog-gallery"
    elif args.badges:
        example, size, prefix = "evangelion_badges_gallery", (1280, 650), "evangelion-badges-gallery"
    elif args.readouts:
        example, size, prefix = "evangelion_readouts_gallery", (1280, 820), "evangelion-readouts-gallery"
    elif args.gauges:
        example, size, prefix = "evangelion_gauges_gallery", (1280, 980), "evangelion-gauges-gallery"
    elif args.core_controls:
        example, size, prefix = "evangelion_core_controls_gallery", (1280, 1020), "evangelion-core-controls-gallery"
    elif args.system_map:
        example, size, prefix = "evangelion_system_map_gallery", (1320, 1720), "evangelion-system-map-gallery"
    elif args.logic_flow:
        example, size, prefix = "evangelion_logic_flow_gallery", (1320, 1000), "evangelion-logic-flow-gallery"
    elif args.connectors:
        example, size, prefix = "evangelion_connectors_gallery", (1320, 1120), "evangelion-connectors-gallery"
    elif args.hex_field:
        example, size, prefix = "evangelion_hex_field_gallery", (1280, 800), "evangelion-hex-field-gallery"
    elif args.waveform:
        example, size, prefix = "evangelion_waveform_gallery", (1280, 800), "evangelion-waveform-gallery"
    elif args.sync_block:
        example, size, prefix = "evangelion_sync_block_gallery", (1320, 1120), "evangelion-sync-block-gallery"
    elif args.signals:
        example, size, prefix = "evangelion_signal_gallery", (1280, 900), "evangelion-signal-gallery"
    elif args.charts:
        example, size, prefix = "evangelion_chart_gallery", (1280, 960), "evangelion-chart-gallery"
    elif args.telemetry:
        example, size, prefix = "evangelion_telemetry_gallery", (1280, 1000), "evangelion-telemetry-gallery"
    elif args.overlay:
        example, size, prefix = "evangelion_overlay_gallery", (1280, 900), "evangelion-overlay-gallery"
    else:
        example, size, prefix = "evangelion_gallery", (1280, 760), "evangelion-gallery"
    output = ROOT / f"docs/visuals/animations/{prefix}.webp"
    frame_context = (
        nullcontext(args.frames_dir)
        if args.frames_dir
        else tempfile.TemporaryDirectory(prefix="bbui-evangelion-")
    )
    with frame_context as temporary:
        frames_dir = Path(temporary)
        if not args.frames_dir:
            batches = [(0, 40), (40, 80), (80, FRAME_COUNT)] if args.gauges or args.readouts or args.badges or args.catalog or args.modals or args.telemetry or args.charts or args.signals or args.sync_block or args.waveform or args.hex_field or args.connectors or args.logic_flow or args.system_map or args.core_controls else [(0, FRAME_COUNT)]
            for start, end in batches:
                subprocess.run(
                    [
                        "cargo", "test", "-p", "bbui", "--example", example,
                        "capture_gallery", "--locked", "--", "--ignored", "--nocapture",
                    ],
                    cwd=ROOT,
                    env={
                        **os.environ,
                        "BBUI_EVANGELION_CAPTURE_DIR": str(frames_dir),
                        "BBUI_EVANGELION_CAPTURE_START_FRAME": str(start),
                        "BBUI_EVANGELION_CAPTURE_END_FRAME": str(end),
                        **({"BBUI_EVANGELION_CAPTURE_CLOCK": "manual-instant"} if args.readouts else {}),
                        "WGPU_BACKEND": os.environ.get("WGPU_BACKEND", "vulkan"),
                    },
                    check=True,
                )
        if args.overlay and not args.frames_dir:
            subprocess.run(
                [
                    "cargo", "test", "-p", "bbui", "--example", example,
                    "capture_dialogs", "--locked", "--", "--ignored", "--nocapture",
                ],
                cwd=ROOT,
                env={**os.environ, "WGPU_BACKEND": os.environ.get("WGPU_BACKEND", "vulkan")},
                check=True,
            )
        paths = sorted(frames_dir.glob("[0-9][0-9][0-9].png"))
        if args.charts:
            screenshot = ROOT / "docs/visuals/examples/evangelion-chart-gallery-dark.png"
            with Image.open(screenshot) as dark:
                background = dark.getpixel((50, 840))[:3]
                for x in (100, 180, 260, 340):
                    fill = dark.getpixel((x, 840))[:3]
                    if max(abs(a - b) for a, b in zip(fill, background, strict=True)) < 18:
                        raise RuntimeError(f"area fill gap near ({x}, 840) in {screenshot}")
        if args.core_controls:
            screenshot = ROOT / "docs/visuals/examples/evangelion-core-controls-gallery-light.png"
            with Image.open(screenshot) as light:
                for x in (90, 500, 900):
                    if min(light.getpixel((x, 710))[:3]) < 190:
                        raise RuntimeError(f"low-contrast light input fill near ({x}, 710) in {screenshot}")
        if len(paths) != FRAME_COUNT:
            raise RuntimeError(f"expected {FRAME_COUNT} frames, got {len(paths)}")
        frames = []
        for path in paths:
            with Image.open(path) as raw:
                if raw.size != size:
                    raise RuntimeError(f"{path}: expected {size}, got {raw.size}")
                frames.append(raw.convert("RGB"))
        if args.charts:
            range_strip = (660, 699, 810, 722)
            for first, second in ((0, 40), (40, 80)):
                before = frames[first].crop(range_strip)
                after = frames[second].crop(range_strip)
                if ImageChops.difference(before, after).getbbox() is None:
                    raise RuntimeError(f"chart range control did not change between frames {first} and {second}")
        changes = sum(
            ImageChops.difference(a, b).getbbox() is not None
            for a, b in zip(frames, frames[1:], strict=False)
        )
        if changes < 110:
            raise RuntimeError(f"only {changes} of 119 frame transitions changed")
        durations = [(17, 17, 16)[index % 3] for index in range(FRAME_COUNT)]
        output.parent.mkdir(parents=True, exist_ok=True)
        frames[0].save(
            output, format="WEBP", save_all=True, append_images=frames[1:],
            duration=durations, loop=0, lossless=True, method=4,
        )
        stored = encoded_durations(output)
        if len(stored) != FRAME_COUNT or sum(stored) != 2000 or set(stored) != {16, 17}:
            raise RuntimeError(f"{output}: incorrect 60 fps timing")
        print(f"{output}: {FRAME_COUNT} frames / 2.000 s / {changes} changing transitions")


if __name__ == "__main__":
    main()
