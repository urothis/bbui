#!/usr/bin/env python3
"""Exercise the galleries on private X11. Requires python-xlib and Pillow."""
import os
from pathlib import Path
import time
from tempfile import TemporaryFile

from PIL import ImageGrab
from Xlib import X, XK, display, protocol
from Xlib.ext import xtest

from benchmark_window_drag import private_display, running


def check(env, example, scale, mode):
    directory = Path(os.environ.get("CARGO_TARGET_DIR", "target")) / "release/examples"
    binary = Path(os.environ.get("BBUI_GALLERY_BIN_DIR", directory)) / example
    env = dict(env, WINIT_X11_SCALE_FACTOR=str(scale), BBUI_RESIZE_MODE=mode)
    for key in ("BBUI_RESIZE_STEP", "BBUI_WINDOW_BENCH"):
        env.pop(key, None)
    d = display.Display(env["DISPLAY"])
    root = d.screen().root
    atom = d.intern_atom
    xtest.fake_input(d, X.MotionNotify, x=5, y=5)
    d.sync()

    def wait(predicate):
        for _ in range(400):
            d.sync()
            if predicate():
                return
            time.sleep(.05)
        raise RuntimeError(f"{example} {scale} {mode} timed out at {predicate}")

    def clients():
        prop = root.get_full_property(atom("_NET_CLIENT_LIST"), X.AnyPropertyType)
        return list(prop.value) if prop else []

    def send(kind, values):
        event = protocol.event.ClientMessage(window=w, client_type=atom(kind),
                                             data=(32, values + [0] * (5-len(values))))
        root.send_event(event, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
        d.sync()

    def size(window):
        geometry = window.get_geometry()
        return geometry.width, geometry.height

    def client_image():
        pos = root.translate_coords(w, 0, 0)
        width, height = size(w)
        return ImageGrab.grab(xdisplay=env["DISPLAY"]).crop(
            (pos.x, pos.y, pos.x + width, pos.y + height))

    def grab(region=None):
        time.sleep(1.1)
        frame = client_image()
        if not frame.getbbox():
            raise RuntimeError("blank client")
        return (frame.crop(region) if region else frame).tobytes()

    with TemporaryFile() as log, running([binary], env=env, stdout=log, stderr=log) as process:
        wait(clients)
        w = d.create_resource_object("window", clients()[0])
        wait(lambda: w.get_attributes().map_state == X.IsViewable)
        # Mapping precedes the first GPU presentation. Start the resize
        # sequence only once the gallery has painted its initial frame.
        wait(lambda: client_image().getbbox())
        children = w.query_tree().children
        if len(children) != (5 if mode == "buffered" else 0):
            raise RuntimeError("unexpected backing window")

        def prepared():
            return {size(c) for c in children} == {
                (1120, 832), (896, 960), (1536, 1088), (1536, 1440), (1920, 1440),
            }

        switched = []
        for width, height in [(773, 617), (1280, 960), (1279, 1219), (853, 785), (1120, 720)]:
            w.configure(width=width, height=height)
            wait(lambda: size(w) == (width, height))
            time.sleep(.2)
            if children:
                def covers_client():
                    visible = [c for c in children if c.get_attributes().map_state == X.IsViewable]
                    fitting = [(w, h) for w, h in map(size, children)
                               if w >= width and h >= height]
                    return (len(visible) == 1 and bool(fitting)
                            and size(visible[0]) == min(fitting, key=lambda s: s[0] * s[1]))
                wait(covers_client)
                wait(prepared)
            if example == "console" and scale == 1:
                # X11 reports the new geometry before software Vulkan has
                # necessarily presented it. Compare settled static frames.
                previous = grab()
                for _ in range(6):
                    current = grab()
                    if current == previous:
                        switched.append(current)
                        break
                    previous = current
                else:
                    raise RuntimeError(f"unstable console at {width}x{height}")
        send("WM_CHANGE_STATE", [3])
        wait(lambda: w.get_attributes().map_state != X.IsViewable)
        w.map()
        wait(lambda: w.get_attributes().map_state == X.IsViewable)
        for states in [("MAXIMIZED_VERT", "MAXIMIZED_HORZ"), ("FULLSCREEN",)]:
            flags = [atom("_NET_WM_STATE_" + name) for name in states]
            send("_NET_WM_STATE", [1] + flags)
            wait(lambda: size(w)[0] > 1800)
            time.sleep(.4)
            if children:
                wait(prepared)
                wait(lambda: any(size(c) == (1920, 1440) and
                                 c.get_attributes().map_state == X.IsViewable
                                 for c in children))
            send("_NET_WM_STATE", [0] + flags)
            wait(lambda: size(w) == (1120, 720))
        time.sleep(1.4)
        if children:
            wait(prepared)
        frames = [grab()]
        if example == "console" and scale == 1:
            pos = root.translate_coords(w, 0, 0)
            def event(kind, detail=0, x=0, y=0):
                xtest.fake_input(d, kind, detail, x=pos.x+x, y=pos.y+y)
                d.sync()
                time.sleep(.08)

            def click(x, y, button=1):
                event(X.MotionNotify, x=x, y=y)
                event(X.ButtonPress, button)
                event(X.ButtonRelease, button)

            def changed(before, region, action):
                after = grab(region)
                if after == before:
                    raise RuntimeError(f"no visible response to {action}")
                frames.append(after)

            click(65, 106)
            changed(frames[0], None, "archive navigation")
            table = (175, 230, 615, 600)
            before = grab(table)
            click(300, 320, 5)
            changed(before, table, "scroll")
            click(200, 163)
            for char in "vega":
                code = d.keysym_to_keycode(XK.string_to_keysym(char))
                event(X.KeyPress, code)
                event(X.KeyRelease, code)
            before = grab((180, 150, 208, 180))
            for code in (37, 38):  # Control+A on the Xvfb US keyboard
                event(X.KeyPress, code)
            for code in (38, 37):
                event(X.KeyRelease, code)
            changed(before, (180, 150, 208, 180), "text selection")
            click(65, 144)
            log_region = (640, 240, 1070, 380)
            before = grab(log_region)
            event(X.MotionNotify, x=730, y=410)
            event(X.ButtonPress, 1)
            event(X.MotionNotify, x=950, y=410)
            event(X.ButtonRelease, 1)
            changed(before, log_region, "scrollbar drag")
            # The verifying-buffer animation runs independently on the left.
            tooltip = (800, 570, 1120, 635)
            before = grab(tooltip)
            event(X.MotionNotify, x=975, y=650)
            time.sleep(.75)
            changed(before, tooltip, "tooltip hover")
        send("_NET_CLOSE_WINDOW", [2, X.CurrentTime])
        code = process.wait(timeout=20)
        log.seek(0)
        errors = log.read().decode(errors="replace")
        if code or "event loop returned an error" in errors or "X11 error:" in errors:
            raise RuntimeError(f"unclean window close: {errors}")
        wait(lambda: not clients())
    d.close()
    return frames + switched


if __name__ == "__main__":
    with private_display() as env:
        for example in ("console", "eva_waveform_gallery"):
            for scale in (1, 1.25, 1.5, 2):
                frames = check(env, example, scale, "buffered")
                # EVA animates continuously. Compare the static console only.
                if example == "console":
                    direct = check(env, example, scale, "direct")
                    for name, buffered, reference in zip(
                        ("science", "archive", "scroll", "selection", "drag", "tooltip",
                         "tall", "medium", "expanded", "narrow", "restored"),
                        frames, direct
                    ):
                        if buffered != reference:
                            raise RuntimeError(f"{name} pixel mismatch at {scale}")
                print(example, scale, "passed", flush=True)
