#!/usr/bin/env python3
"""Drive an eight-second X11 border drag in a private Xvfb/Openbox session."""
import argparse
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


def drag(env, title):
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
        if not xtst.XTestFakeMotionEvent(display, -1, x - 4 * offset, y + 2 * offset, 0):
            raise RuntimeError("XTest motion failed")
        x11.XFlush(display)

    try:
        move(0)
        time.sleep(max(0, start - time.monotonic() - 0.05))
        if not xtst.XTestFakeButtonEvent(display, 1, 1, 0):
            raise RuntimeError("XTest press failed")
        x11.XFlush(display)
        for i in range(961):
            time.sleep(max(0, start + i / 120 - time.monotonic()))
            move(min(i % 240, 240 - i % 240))
    finally:
        xtst.XTestFakeButtonEvent(display, 1, 0, 0)
        x11.XCloseDisplay(display)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("gallery", choices=["lcars", "eva"])
    args = parser.parse_args()
    examples = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / "release/examples"
    if args.gallery == "lcars":
        command = [examples / "console", "--diagnostics"]
        title = "LCARS / Science operations"
    else:
        command = [examples / "eva_waveform_gallery"]
        title = "BBUI Eva Waveform Gallery"
    server = ["Xvfb", "-displayfd", "1", "-nolisten", "tcp", "-noreset",
              "-screen", "0", "1920x1440x24", "-fakescreenfps", "120"]
    with running(server, stdout=subprocess.PIPE, text=True) as xvfb:
        number = xvfb.stdout.readline().strip()
        if not number.isdecimal():
            raise RuntimeError("Xvfb failed to open a private display")
        env = dict(os.environ, DISPLAY=":" + number, BBUI_WINDOW_BENCH="drag")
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
            with running(command, env=env, stdout=subprocess.PIPE, text=True) as app:
                valid = False
                for line in app.stdout:
                    print(line, end="", flush=True)
                    if line.startswith("Window drag begins"):
                        drag(env, title)
                    if line.startswith("resize requests:"):
                        valid = bool(re.search(r"\b[1-9]\d* size changes", line))
                if app.wait() or not valid:
                    raise RuntimeError("No valid resize measurement")


if __name__ == "__main__":
    main()
