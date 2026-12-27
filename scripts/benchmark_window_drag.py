#!/usr/bin/env python3
"""Drive an X11 border drag in a private Xvfb/Openbox session."""
import argparse
from bisect import bisect_right
from tempfile import TemporaryDirectory
from contextlib import contextmanager
import os
from pathlib import Path
import re
import subprocess
import time

from x11_input import open_display


@contextmanager
def running(command, **kwargs):
    with subprocess.Popen(command, **kwargs) as process:
        try:
            yield process
        finally:
            if process.poll() is None:
                process.terminate()


def drag(env, title, seconds, delta):
    motions = []
    start = time.monotonic() + 4
    info = subprocess.check_output(["xwininfo", "-name", title], env=env, text=True)
    left, top, width, height = [
        int(re.search(field + r":\s+(-?\d+)", info)[1])
        for field in ("Absolute upper-left X", "Absolute upper-left Y", "Width", "Height")
    ]
    # Grab the lower right corner of Openbox's default five-pixel bottom border.
    x, y = left + width - 4, top + height + 2
    x11, xtst, display = open_display(env["DISPLAY"].encode())

    def move(offset):
        dx, dy = offset * delta[0], offset * delta[1]
        motions.append((time.time_ns(), width + dx, height + dy))
        if not xtst.XTestFakeMotionEvent(display, -1, x + dx, y + dy, 0):
            raise RuntimeError("XTest motion failed")
        x11.XFlush(display)

    try:
        move(0)
        time.sleep(max(0, start - time.monotonic() - 0.05))
        if not xtst.XTestFakeButtonEvent(display, 1, 1, 0):
            raise RuntimeError("XTest press failed")
        x11.XFlush(display)
        for i in range(seconds * 120 + 1):
            time.sleep(max(0, start + i / 120 - time.monotonic()))
            move(min(i % 240, 240 - i % 240))
    finally:
        xtst.XTestFakeButtonEvent(display, 1, 0, 0)
        x11.XCloseDisplay(display)
    return motions[1:]


def analyze(path, motions):
    # Match each request to the latest injected position only once. A repeated
    # frame at the same size says nothing about latency for the next motion.
    times = [m[0] for m in motions]
    delays = []
    matched = set()
    previous = presented = None
    transitions = intermediate = split = 0
    positions = {m[1:] for m in motions}
    for line in path.read_text().splitlines():
        stamp, width, height, requested = map(int, line.split())
        size = width, height
        if previous is not None and previous != size:
            transitions += 1
            intermediate += size not in positions
            split += size not in positions and (previous[0] == width or previous[1] == height)
        previous = size
        if requested and presented != size:
            presented = size
            i = bisect_right(times, stamp) - 1
            start = bisect_right(times, stamp - 100_000_000)
            hits = [j for j in range(start, i+1) if motions[j][1:] == size]
            if len(hits) == 1 and hits[0] not in matched:
                matched.add(hits[0])
                delays.append((stamp - times[hits[0]]) / 1e6)
    print(f"{len(motions)-1} motion steps, {transitions} size transitions, "
          f"{intermediate} outside injected positions ({split} single-axis)")
    if delays:
        delays.sort()
        print(f"Motion to first matching request (<100 ms): {len(delays)} matches, "
              f"p50 {delays[len(delays)//2]:.2f} ms, "
              f"p95 {delays[(95*len(delays)-1)//100]:.2f} ms")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("gallery", choices=["lcars", "eva"])
    parser.add_argument("--seconds", type=int, choices=(8, 60), default=8)
    direction = parser.add_mutually_exclusive_group()
    direction.add_argument("--grow", action="store_true", help="expand to 1360 × 960")
    direction.add_argument("--oversize", action="store_true",
                           help="repeat the 1480 × 1080 resize path")
    direction.add_argument("--allocate", action="store_true",
                           help="repeat the 1480 × 1200 growth test")
    direction.add_argument("--overflow", action="store_true",
                           help="repeat the 1480 × 1320 growth test")
    direction.add_argument("--deep", action="store_true",
                           help="reach the largest fixed backing with a 1480 × 1440 drag")
    parser.add_argument("--require-stable", action="store_true",
                        help="fail if any backing changes size during the drag")
    args = parser.parse_args()
    delta, height, threshold = (-4, 2), 1440, None
    if args.grow:
        delta = (2, 2)
    elif args.oversize:
        delta, threshold = (3, 3), 1024
    elif args.allocate:
        delta, height, threshold = (3, 4), 1800, 1088
    elif args.overflow:
        delta, height, threshold = (3, 5), 2048, 1216
    elif args.deep:
        delta, height, threshold = (3, 6), 2304, 1344
    examples = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / "release/examples"
    if args.gallery == "lcars":
        command = [examples / "console", "--diagnostics"]
        title = "LCARS / Science operations"
    else:
        command = [examples / "eva_waveform_gallery"]
        title = "BBUI Eva Waveform Gallery"
    with TemporaryDirectory() as tmp, private_display(height) as env:
        trace = Path(tmp) / "frames"
        env.update(BBUI_DRAG_TRACE=str(trace), BBUI_DRAG_SECONDS=str(args.seconds),
                   BBUI_WINDOW_BENCH="drag")
        with running(command, env=env, stdout=subprocess.PIPE, text=True) as app:
            valid = stable = False
            motions = []
            for line in app.stdout:
                print(line, end="", flush=True)
                if line.startswith("Window drag begins"):
                    motions = drag(env, title, args.seconds, delta)
                if line.startswith("resize requests:"):
                    valid = bool(re.search(r"\b[1-9]\d* size changes", line))
                    stable = bool(re.search(r"\b0 surface resizes,", line))
            if app.wait() or not valid or not motions:
                raise RuntimeError("No valid resize measurement")
            if threshold is not None:
                if not any(int(line.split()[2]) > threshold for line in trace.read_text().splitlines()):
                    raise RuntimeError("Drag did not cross the expected height boundary")
            analyze(trace, motions)
            if args.require_stable and not stable:
                raise RuntimeError("Surface resized during the drag")


@contextmanager
def private_display(height=1440):
    server = ["Xvfb", "-displayfd", "1", "-nolisten", "tcp", "-noreset",
              "-screen", "0", f"1920x{height}x24", "-fakescreenfps", "120"]
    with running(server, stdout=subprocess.PIPE, text=True) as xvfb:
        number = xvfb.stdout.readline().strip()
        if not number.isdecimal():
            raise RuntimeError("Xvfb failed to open a private display")
        env = dict(os.environ, DISPLAY=":" + number)
        env.pop("WAYLAND_DISPLAY", None)
        env.pop("WAYLAND_SOCKET", None)
        with running(["openbox", "--sm-disable"], env=env) as wm:
            for _ in range(100):
                if wm.poll() is not None:
                    raise RuntimeError("Openbox exited")
                prop = subprocess.check_output(
                    ["xprop", "-root", "_NET_SUPPORTING_WM_CHECK"], env=env, text=True)
                if "window id" in prop:
                    break
                time.sleep(0.05)
            else:
                raise RuntimeError("Openbox did not start")
            yield env


if __name__ == "__main__":
    main()
