#!/usr/bin/env python3
"""Capture and verify a complete 60 fps Eva gallery gradient cycle."""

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


ROOT = Path(__file__).resolve().parents[2]
FRAME_COUNT = 120


def frame_count_for(prefix: str) -> int:
    if prefix == "emergency-takeover-gallery":
        return 240
    if prefix == "connectors-gallery":
        return 180
    return FRAME_COUNT


def verify_solenoid_silhouette(prefix: str, frame: Image.Image) -> None:
    """Check the occupied tube and local neck over regions, not single line pixels."""
    from PIL import ImageStat

    def mean(box: tuple[int, int, int, int], channel: int) -> float:
        return ImageStat.Stat(frame.crop(box)).mean[channel]

    if prefix == "solenoid-gallery":
        green_neck = mean((420, 475, 450, 505), 1)
        green_body = mean((185, 475, 215, 505), 1)
        red_neck = mean((795, 475, 825, 505), 0)
        red_body = mean((1090, 475, 1120, 505), 0)
        if green_body - green_neck < 35 or red_body - red_neck < 30:
            raise RuntimeError("paired solenoid tube silhouette regressed")
    elif prefix == "solenoid-closeup":
        upper_void = mean((945, 190, 975, 220), 0)
        left_tube = mean((385, 190, 415, 220), 0)
        lower_tube = mean((945, 685, 975, 715), 0)
        if left_tube - upper_void < 25 or lower_tube - upper_void < 35:
            raise RuntimeError("closeup directional fold regressed")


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


def _webp_frame_chunk(frame: Image.Image, *, lossless: bool, quality: int) -> bytes:
    buffer = BytesIO()
    frame.save(buffer, format="WEBP", lossless=lossless, quality=quality, method=4)
    data = buffer.getvalue()
    offset = 12
    while offset + 8 <= len(data):
        kind = data[offset:offset + 4]
        size = int.from_bytes(data[offset + 4:offset + 8], "little")
        if kind == (b"VP8L" if lossless else b"VP8 "):
            return _webp_chunk(kind, data[offset + 8:offset + 8 + size])
        offset += 8 + size + (size & 1)
    raise RuntimeError("WebP frame has no image chunk")


def encode_preserving_samples(
    frames: list[Image.Image], durations: list[int], output: Path,
    *, lossless: bool = True, quality: int = 75,
) -> None:
    """Keep every sample, including holds, using lossless deltas where possible."""
    width, height = frames[0].size
    canvas = _webp_chunk(b"VP8X", bytes([0x12 if lossless else 0x02, 0, 0, 0]) + _u24(width - 1) + _u24(height - 1))
    animation = _webp_chunk(b"ANIM", bytes(6))
    samples = []
    previous = None
    for frame, duration in zip(frames, durations, strict=True):
        x = y = 0
        tile = frame
        flags = 2  # replace the canvas
        if lossless and previous is not None:
            # ANMF offsets are in pairs of pixels. Blend only changed pixels
            # over the previous RGB frame, including a transparent 1px hold.
            diff = ImageChops.difference(frame, previous)
            left, top, right, bottom = diff.getbbox() or (0, 0, 1, 1)
            x, y = left & ~1, top & ~1
            box = (x, y, right, bottom)
            r, g, b = diff.crop(box).split()
            mask = ImageChops.lighter(r, ImageChops.lighter(g, b)).point([0] + [255] * 255)
            tile = frame.crop(box)
            tile.putalpha(mask)
            flags = 0
        header = (_u24(x // 2) + _u24(y // 2) + _u24(tile.width - 1)
                  + _u24(tile.height - 1) + _u24(duration) + bytes([flags]))
        samples.append(_webp_chunk(b"ANMF", header + _webp_frame_chunk(tile, lossless=lossless, quality=quality)))
        previous = frame
    body = canvas + animation + b"".join(samples)
    output.write_bytes(b"RIFF" + (4 + len(body)).to_bytes(4, "little") + b"WEBP" + body)
    with Image.open(output) as encoded:
        if encoded.n_frames != len(frames):
            raise RuntimeError(f"{output}: decoded {encoded.n_frames} frames, expected {len(frames)}")
        if lossless:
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
    parser.add_argument("--topography", action="store_true", help="capture the native 3D Topographic Map gallery")
    parser.add_argument("--solenoid", action="store_true", help="capture the projected solenoid graph gallery")
    parser.add_argument("--solenoid-closeup", action="store_true", help="capture the horizontal solenoid closeup")
    parser.add_argument("--hex-field", action="store_true", help="capture the hex field gallery")
    parser.add_argument("--connectors", action="store_true", help="capture the connectors gallery")
    parser.add_argument("--logic-flow", action="store_true", help="capture the logic flow gallery")
    parser.add_argument("--intrusion", action="store_true", help="capture the film-guided partition intrusion gallery")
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
    parser.add_argument("--release", action="store_true", help="capture with the optimized renderer build")
    args = parser.parse_args()
    profile_args = ["--release"] if args.release else []
    if sum((args.overlay, args.telemetry, args.gauges, args.charts, args.signals, args.sync_block, args.waveform, args.topography, args.solenoid, args.solenoid_closeup, args.hex_field, args.connectors, args.logic_flow, args.intrusion, args.system_map, args.core_controls, args.readouts, args.badges, args.catalog, args.modals, args.cards, args.disclosures, args.alert_flash, args.alert_flash_takeover, args.emergency_takeover)) > 1:
        parser.error("choose one gallery")
    if args.emergency_takeover:
        example, size, prefix = "eva_emergency_takeover_gallery", (1280, 900), "emergency-takeover-gallery"
    elif args.alert_flash_takeover:
        example, size, prefix = "eva_alert_flash_takeover_gallery", (1280, 720), "alert-flash-takeover-gallery"
    elif args.alert_flash:
        example, size, prefix = "eva_alert_flash_gallery", (1280, 900), "alert-flash-gallery"
    elif args.disclosures:
        example, size, prefix = "eva_disclosures_gallery", (1200, 710), "disclosures-gallery"
    elif args.cards:
        example, size, prefix = "eva_cards_gallery", (920, 970), "cards-gallery"
    elif args.modals:
        example, size, prefix = "eva_modal_gallery", (1280, 700), "modal-gallery"
    elif args.catalog:
        example, size, prefix = "eva_catalog_gallery", (1600, 960), "catalog-gallery"
    elif args.badges:
        example, size, prefix = "eva_badges_gallery", (1280, 650), "badges-gallery"
    elif args.readouts:
        example, size, prefix = "eva_readouts_gallery", (1280, 820), "readouts-gallery"
    elif args.gauges:
        example, size, prefix = "eva_gauges_gallery", (1280, 980), "gauges-gallery"
    elif args.core_controls:
        example, size, prefix = "eva_core_controls_gallery", (1280, 1740), "core-controls-gallery"
    elif args.system_map:
        example, size, prefix = "eva_system_map_gallery", (1320, 1720), "system-map-gallery"
    elif args.logic_flow:
        example, size, prefix = "eva_logic_flow_gallery", (1320, 1320), "logic-flow-gallery"
    elif args.intrusion:
        example, size, prefix = "eva_intrusion_gallery", (1280, 760), "intrusion-gallery"
    elif args.connectors:
        example, size, prefix = "eva_connectors_gallery", (1320, 2080), "connectors-gallery"
    elif args.hex_field:
        example, size, prefix = "eva_hex_field_gallery", (1280, 960), "hex-field-gallery"
    elif args.topography:
        example, size, prefix = "eva_topography_gallery", (1320, 720), "topography-gallery"
    elif args.waveform:
        example, size, prefix = "eva_waveform_gallery", (1280, 800), "waveform-gallery"
    elif args.solenoid:
        example, size, prefix = "eva_solenoid_gallery", (1280, 900), "solenoid-gallery"
    elif args.solenoid_closeup:
        example, size, prefix = "eva_solenoid_closeup", (1280, 960), "solenoid-closeup"
    elif args.sync_block:
        example, size, prefix = "eva_sync_block_gallery", (1320, 1120), "sync-block-gallery"
    elif args.signals:
        example, size, prefix = "eva_signal_gallery", (1280, 1360), "signal-gallery"
    elif args.charts:
        example, size, prefix = "eva_chart_gallery", (1280, 1170), "chart-gallery"
    elif args.telemetry:
        example, size, prefix = "eva_telemetry_gallery", (1280, 1120), "telemetry-gallery"
    elif args.overlay:
        example, size, prefix = "eva_overlay_gallery", (1280, 900), "overlay-gallery"
    else:
        example, size, prefix = "eva_gallery", (1280, 760), "overview"
    frame_count = frame_count_for(prefix)
    output = ROOT / f"docs/visuals/eva/animations/{prefix}.webp"
    frame_context = (
        nullcontext(args.frames_dir)
        if args.frames_dir
        else tempfile.TemporaryDirectory(prefix="bbui-eva-")
    )
    with frame_context as temporary:
        frames_dir = Path(temporary)
        if not args.frames_dir:
            batched = args.gauges or args.readouts or args.badges or args.catalog or args.modals or args.telemetry or args.charts or args.signals or args.sync_block or args.waveform or args.topography or args.solenoid or args.solenoid_closeup or args.hex_field or args.connectors or args.logic_flow or args.intrusion or args.system_map or args.cards or args.alert_flash or args.alert_flash_takeover or args.emergency_takeover
            batches = ([(start, min(start + 40, frame_count)) for start in range(0, frame_count, 40)] if batched else [(0, frame_count)])
            for start, end in batches:
                subprocess.run(
                    [
                        "cargo", "test", *profile_args, "-p", "bbui", "--example", example,
                        "capture_gallery", "--locked", "--", "--ignored", "--nocapture",
                    ],
                    cwd=ROOT,
                    env={
                        **os.environ,
                        "BBUI_EVA_CAPTURE_DIR": str(frames_dir),
                        "BBUI_EVA_CAPTURE_START_FRAME": str(start),
                        "BBUI_EVA_CAPTURE_END_FRAME": str(end),
                        "BBUI_EVA_CAPTURE_TOTAL_FRAMES": str(frame_count),
                        **({"BBUI_EVA_CAPTURE_CLOCK": "manual-instant"} if args.readouts or args.disclosures or args.core_controls or args.overlay else {}),
                        **({"BBUI_EVA_ANIMATE_OVERLAY_INTERACTIONS": "1"} if args.overlay else {}),
                        "WGPU_BACKEND": os.environ.get("WGPU_BACKEND", "vulkan"),
                    },
                    check=True,
                )
        if args.overlay and not args.frames_dir:
            subprocess.run(
                [
                    "cargo", "test", *profile_args, "-p", "bbui", "--example", example,
                    "capture_gallery", "--locked", "--", "--ignored", "--nocapture",
                ],
                cwd=ROOT,
                env={
                    **os.environ,
                    "BBUI_EVA_OPEN_CONTENT_POPOVER": "1",
                    "WGPU_BACKEND": os.environ.get("WGPU_BACKEND", "vulkan"),
                },
                check=True,
            )
            tooltip_output = frames_dir / "tooltip"
            subprocess.run(
                [
                    "cargo", "test", *profile_args, "-p", "bbui", "--example", example,
                    "capture_gallery", "--locked", "--", "--ignored", "--nocapture",
                ],
                cwd=ROOT,
                env={
                    **os.environ,
                    "BBUI_EVA_CAPTURE_OUTPUT": str(tooltip_output),
                    "BBUI_EVA_CAPTURE_OPEN_TOOLTIP": "1",
                    "WGPU_BACKEND": os.environ.get("WGPU_BACKEND", "vulkan"),
                },
                check=True,
            )
            for tone in ("dark", "light"):
                shutil.copyfile(
                    tooltip_output / f"overlay-gallery-{tone}.png",
                    ROOT / f"docs/visuals/eva/examples/overlay-tooltip-{tone}.png",
                )
        if args.sync_block and not args.frames_dir:
            subprocess.run(
                [
                    "cargo", "test", *profile_args, "-p", "bbui", "--example", example,
                    "narrow_readouts_use_two_columns", "--locked", "--", "--ignored", "--nocapture",
                ],
                cwd=ROOT,
                env={**os.environ, "WGPU_BACKEND": os.environ.get("WGPU_BACKEND", "vulkan")},
                check=True,
            )
            subprocess.run(
                [
                    "cargo", "test", *profile_args, "-p", "bbui", "--example", example,
                    "host_channel_labels_reserve_their_measured_gutter", "--locked", "--",
                    "--ignored", "--nocapture",
                ],
                cwd=ROOT,
                env={**os.environ, "WGPU_BACKEND": os.environ.get("WGPU_BACKEND", "vulkan")},
                check=True,
            )
        if args.core_controls and not args.frames_dir:
            subprocess.run(
                [
                    "cargo", "test", *profile_args, "-p", "bbui", "--example", example,
                    "narrow_sliders_wrap_below_the_source_inline_breakpoints", "--locked", "--",
                    "--ignored", "--nocapture",
                ],
                cwd=ROOT,
                env={**os.environ, "WGPU_BACKEND": os.environ.get("WGPU_BACKEND", "vulkan")},
                check=True,
            )
        paths = sorted(frames_dir.glob("[0-9][0-9][0-9].png"))
        if args.charts:
            screenshot = ROOT / "docs/visuals/eva/examples/chart-gallery-dark.png"
            with Image.open(screenshot) as dark:
                # The area chart begins below its two-line heading and range
                # controls. Sample its filled lower band, not the empty margin.
                background = dark.getpixel((50, 980))[:3]
                for x in (100, 180, 260, 340):
                    fill = dark.getpixel((x, 980))[:3]
                    if max(abs(a - b) for a, b in zip(fill, background, strict=True)) < 18:
                        raise RuntimeError(f"area fill gap near ({x}, 980) in {screenshot}")
        if args.core_controls:
            screenshot = ROOT / "docs/visuals/eva/examples/core-controls-gallery-light.png"
            with Image.open(screenshot) as light:
                for x in (300, 600, 1000):
                    if min(light.getpixel((x, 970))[:3]) < 190:
                        raise RuntimeError(f"low-contrast light input fill near ({x}, 970) in {screenshot}")
        if len(paths) != frame_count:
            raise RuntimeError(f"expected {frame_count} frames, got {len(paths)}")
        frames = []
        for path in paths:
            with Image.open(path) as raw:
                if raw.size != size:
                    raise RuntimeError(f"{path}: expected {size}, got {raw.size}")
                frames.append(raw.convert("RGB"))
        if args.topography:
            from PIL import ImageStat
            terrain = ImageStat.Stat(frames[60].crop((130, 430, 280, 460))).mean
            if terrain[1] < 95:
                raise RuntimeError("Topographic Map terrain shader did not render in frame 60")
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
        # Disclosures move only during the two short reveal transitions.
        # Emergency deliberately holds a settled wall at the end of its
        # four-second clip, so require motion across the ignition and strike
        # without counting the static hold as a failed animation.
        # The film-style centered ALERT holds its geometry and changes only on
        # the alarm beat. Sample it at 60 Hz without inventing marquee motion.
        minimum_changes = 12 if args.disclosures else 20 if args.alert_flash_takeover else 130 if args.emergency_takeover else 110
        if changes < minimum_changes:
            raise RuntimeError(f"only {changes} of {frame_count - 1} frame transitions changed (minimum {minimum_changes})")
        if args.solenoid or args.solenoid_closeup:
            verify_solenoid_silhouette(prefix, frames[0])
        durations = [(17, 17, 16)[index % 3] for index in range(frame_count)]
        output.parent.mkdir(parents=True, exist_ok=True)
        if args.waveform or args.topography or args.solenoid or args.solenoid_closeup:
            encode_preserving_samples(frames, durations, output, lossless=False, quality=86)
        elif args.connectors or args.emergency_takeover or args.disclosures or args.alert_flash_takeover:
            encode_preserving_samples(frames, durations, output)
        else:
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
            settled = ROOT / "docs/visuals/eva/examples/emergency-takeover-gallery-settled.png"
            settled.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(paths[210], settled)
        print(f"{output}: {frame_count} frames / {expected_millis / 1000:.3f} s / {changes} changing transitions")


if __name__ == "__main__":
    main()
