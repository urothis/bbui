#!/usr/bin/env python3
"""Capture and verify a complete 60 fps Evangelion gallery gradient cycle."""

from __future__ import annotations

import os
import argparse
from contextlib import nullcontext
from io import BytesIO
from pathlib import Path
import shutil
import subprocess
import tempfile

from PIL import Image, ImageChops


ROOT = Path(__file__).resolve().parent.parent
FRAME_COUNT = 120


def frame_count_for(prefix: str) -> int:
    if prefix == "evangelion-emergency-takeover-gallery":
        return 240
    if prefix == "evangelion-connectors-gallery":
        return 180
    return FRAME_COUNT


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


def _webp_chunk(kind: bytes, payload: bytes) -> bytes:
    return kind + len(payload).to_bytes(4, "little") + payload + (b"\0" if len(payload) & 1 else b"")


def _u24(value: int) -> bytes:
    return value.to_bytes(3, "little")


def _lossless_frame_chunk(frame: Image.Image) -> bytes:
    buffer = BytesIO()
    frame.save(buffer, format="WEBP", lossless=True, method=4)
    data = buffer.getvalue()
    offset = 12
    while offset + 8 <= len(data):
        kind = data[offset:offset + 4]
        size = int.from_bytes(data[offset + 4:offset + 8], "little")
        if kind == b"VP8L":
            return _webp_chunk(kind, data[offset + 8:offset + 8 + size])
        offset += 8 + size + (size & 1)
    raise RuntimeError("lossless WebP frame has no VP8L image chunk")


def encode_preserving_samples(frames: list[Image.Image], durations: list[int], output: Path) -> None:
    """Mux full lossless frames when libwebp collapses identical 60 Hz samples."""
    width, height = frames[0].size
    canvas = _webp_chunk(b"VP8X", bytes([0x12, 0, 0, 0]) + _u24(width - 1) + _u24(height - 1))
    animation = _webp_chunk(b"ANIM", bytes(6))
    samples = []
    for frame, duration in zip(frames, durations, strict=True):
        header = _u24(0) + _u24(0) + _u24(width - 1) + _u24(height - 1) + _u24(duration) + bytes([2])
        samples.append(_webp_chunk(b"ANMF", header + _lossless_frame_chunk(frame)))
    body = canvas + animation + b"".join(samples)
    output.write_bytes(b"RIFF" + (4 + len(body)).to_bytes(4, "little") + b"WEBP" + body)
    with Image.open(output) as encoded:
        if encoded.n_frames != len(frames):
            raise RuntimeError(f"{output}: decoded {encoded.n_frames} frames, expected {len(frames)}")
        for index, frame in enumerate(frames):
            encoded.seek(index)
            if ImageChops.difference(encoded.convert("RGB"), frame).getbbox() is not None:
                raise RuntimeError(f"{output}: lossless frame {index} differs from renderer output")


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
    parser.add_argument("--cards", action="store_true", help="capture source Card archetypes and gradient edge")
    parser.add_argument("--disclosures", action="store_true", help="capture Accordion and Collapsible transitions")
    parser.add_argument("--alert-flash", action="store_true", help="capture contained Alert Flash variants")
    parser.add_argument("--alert-flash-takeover", action="store_true", help="capture full-window Alert Flash")
    parser.add_argument("--emergency-takeover", action="store_true", help="capture full-window Emergency")
    parser.add_argument("--frames-dir", type=Path, help="encode previously captured frames")
    args = parser.parse_args()
    if sum((args.overlay, args.telemetry, args.gauges, args.charts, args.signals, args.sync_block, args.waveform, args.hex_field, args.connectors, args.logic_flow, args.system_map, args.core_controls, args.readouts, args.badges, args.catalog, args.modals, args.cards, args.disclosures, args.alert_flash, args.alert_flash_takeover, args.emergency_takeover)) > 1:
        parser.error("choose one gallery")
    if args.emergency_takeover:
        example, size, prefix = "evangelion_emergency_takeover_gallery", (1280, 900), "evangelion-emergency-takeover-gallery"
    elif args.alert_flash_takeover:
        example, size, prefix = "evangelion_alert_flash_takeover_gallery", (1280, 720), "evangelion-alert-flash-takeover-gallery"
    elif args.alert_flash:
        example, size, prefix = "evangelion_alert_flash_gallery", (1280, 900), "evangelion-alert-flash-gallery"
    elif args.disclosures:
        example, size, prefix = "evangelion_disclosures_gallery", (1200, 710), "evangelion-disclosures-gallery"
    elif args.cards:
        example, size, prefix = "evangelion_cards_gallery", (920, 970), "evangelion-cards-gallery"
    elif args.modals:
        example, size, prefix = "evangelion_modal_gallery", (1280, 700), "evangelion-modal-gallery"
    elif args.catalog:
        example, size, prefix = "evangelion_catalog_gallery", (1600, 960), "evangelion-catalog-gallery"
    elif args.badges:
        example, size, prefix = "evangelion_badges_gallery", (1280, 650), "evangelion-badges-gallery"
    elif args.readouts:
        example, size, prefix = "evangelion_readouts_gallery", (1280, 820), "evangelion-readouts-gallery"
    elif args.gauges:
        example, size, prefix = "evangelion_gauges_gallery", (1280, 980), "evangelion-gauges-gallery"
    elif args.core_controls:
        example, size, prefix = "evangelion_core_controls_gallery", (1280, 1510), "evangelion-core-controls-gallery"
    elif args.system_map:
        example, size, prefix = "evangelion_system_map_gallery", (1320, 1720), "evangelion-system-map-gallery"
    elif args.logic_flow:
        example, size, prefix = "evangelion_logic_flow_gallery", (1320, 1100), "evangelion-logic-flow-gallery"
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
        example, size, prefix = "evangelion_chart_gallery", (1280, 1170), "evangelion-chart-gallery"
    elif args.telemetry:
        example, size, prefix = "evangelion_telemetry_gallery", (1280, 1000), "evangelion-telemetry-gallery"
    elif args.overlay:
        example, size, prefix = "evangelion_overlay_gallery", (1280, 900), "evangelion-overlay-gallery"
    else:
        example, size, prefix = "evangelion_gallery", (1280, 760), "evangelion-gallery"
    frame_count = frame_count_for(prefix)
    output = ROOT / f"docs/visuals/animations/{prefix}.webp"
    frame_context = (
        nullcontext(args.frames_dir)
        if args.frames_dir
        else tempfile.TemporaryDirectory(prefix="bbui-evangelion-")
    )
    with frame_context as temporary:
        frames_dir = Path(temporary)
        if not args.frames_dir:
            batched = args.gauges or args.readouts or args.badges or args.catalog or args.modals or args.telemetry or args.charts or args.signals or args.sync_block or args.waveform or args.hex_field or args.connectors or args.logic_flow or args.system_map or args.cards or args.alert_flash or args.alert_flash_takeover or args.emergency_takeover
            batches = ([(start, min(start + 40, frame_count)) for start in range(0, frame_count, 40)] if batched else [(0, frame_count)])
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
                        "BBUI_EVANGELION_CAPTURE_TOTAL_FRAMES": str(frame_count),
                        **({"BBUI_EVANGELION_CAPTURE_CLOCK": "manual-instant"} if args.readouts or args.disclosures or args.core_controls or args.overlay else {}),
                        **({"BBUI_EVANGELION_ANIMATE_OVERLAY_INTERACTIONS": "1"} if args.overlay else {}),
                        "WGPU_BACKEND": os.environ.get("WGPU_BACKEND", "vulkan"),
                    },
                    check=True,
                )
        if args.overlay and not args.frames_dir:
            subprocess.run(
                [
                    "cargo", "test", "-p", "bbui", "--example", example,
                    "capture_gallery", "--locked", "--", "--ignored", "--nocapture",
                ],
                cwd=ROOT,
                env={
                    **os.environ,
                    "BBUI_EVANGELION_OPEN_CONTENT_POPOVER": "1",
                    "BBUI_EVANGELION_CAPTURE_OPEN_TOOLTIP": "1",
                    "WGPU_BACKEND": os.environ.get("WGPU_BACKEND", "vulkan"),
                },
                check=True,
            )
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
                # The area chart begins below its two-line heading and range
                # controls. Sample its filled lower band, not the empty margin.
                background = dark.getpixel((50, 980))[:3]
                for x in (100, 180, 260, 340):
                    fill = dark.getpixel((x, 980))[:3]
                    if max(abs(a - b) for a, b in zip(fill, background, strict=True)) < 18:
                        raise RuntimeError(f"area fill gap near ({x}, 980) in {screenshot}")
        if args.core_controls:
            screenshot = ROOT / "docs/visuals/examples/evangelion-core-controls-gallery-light.png"
            with Image.open(screenshot) as light:
                for x in (90, 500, 900):
                    if min(light.getpixel((x, 710))[:3]) < 190:
                        raise RuntimeError(f"low-contrast light input fill near ({x}, 710) in {screenshot}")
        if len(paths) != frame_count:
            raise RuntimeError(f"expected {frame_count} frames, got {len(paths)}")
        frames = []
        for path in paths:
            with Image.open(path) as raw:
                if raw.size != size:
                    raise RuntimeError(f"{path}: expected {size}, got {raw.size}")
                frames.append(raw.convert("RGB"))
        if args.charts:
            # The Modern area chart's 24/12/6 controls occupy this strip.
            range_strip = (680, 820, 820, 846)
            for first, second in ((0, 40), (40, 80)):
                before = frames[first].crop(range_strip)
                after = frames[second].crop(range_strip)
                if ImageChops.difference(before, after).getbbox() is None:
                    raise RuntimeError(f"chart range control did not change between frames {first} and {second}")
        changes = sum(
            ImageChops.difference(a, b).getbbox() is not None
            for a, b in zip(frames, frames[1:], strict=False)
        )
        # Disclosures move only during the two short reveal transitions. A
        # full-cycle ambient animation should change almost every sample.
        minimum_changes = 12 if args.disclosures else 140 if args.emergency_takeover else 110
        if changes < minimum_changes:
            raise RuntimeError(f"only {changes} of {frame_count - 1} frame transitions changed (minimum {minimum_changes})")
        durations = [(17, 17, 16)[index % 3] for index in range(frame_count)]
        output.parent.mkdir(parents=True, exist_ok=True)
        frames[0].save(
            output, format="WEBP", save_all=True, append_images=frames[1:],
            duration=durations, loop=0, lossless=True, method=4,
        )
        stored = encoded_durations(output)
        expected_millis = frame_count * 1000 // 60
        if len(stored) != frame_count:
            encode_preserving_samples(frames, durations, output)
            stored = encoded_durations(output)
        if len(stored) != frame_count or sum(stored) != expected_millis or set(stored) != {16, 17}:
            raise RuntimeError(f"{output}: incorrect 60 fps timing")
        if args.emergency_takeover:
            settled = ROOT / "docs/visuals/examples/evangelion-emergency-takeover-gallery-settled.png"
            settled.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(paths[210], settled)
        print(f"{output}: {frame_count} frames / {expected_millis / 1000:.3f} s / {changes} changing transitions")


if __name__ == "__main__":
    main()
