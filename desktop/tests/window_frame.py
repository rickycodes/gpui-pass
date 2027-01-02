"""Check client-side frame transitions in Xvfb without a window manager."""

import subprocess
import sys
import time
from contextlib import closing

from Xlib import X, Xatom, display


def check_frame(connection, window):
    state = connection.intern_atom("_NET_WM_STATE")
    maximized = [connection.intern_atom("_NET_WM_STATE_MAXIMIZED_" + axis)
                 for axis in ("HORZ", "VERT")]
    fullscreen = connection.intern_atom("_NET_WM_STATE_FULLSCREEN")
    geometry = window.get_geometry()
    formats = connection.display.info.pixmap_formats
    stride = next(f.bits_per_pixel // 8 for f in formats if f.depth == geometry.depth)

    def has_border(x, y, vertical):
        width, height = (1, 3) if vertical else (3, 1)
        image = window.get_image(x, y, width, height, X.ZPixmap, 0xffffffff)
        pitch = len(image.data) // height if vertical else stride
        edge, inside, adjacent = [image.data[i * pitch:i * pitch + stride] for i in range(3)]
        return edge != inside if inside == adjacent else None

    # Sample uniform stretches of the titlebar and footer away from controls.
    for flags in ([], maximized, [], [fullscreen], []):
        window.change_property(state, Xatom.ATOM, 32, flags)
        connection.sync()
        deadline = time.monotonic() + 3
        while time.monotonic() < deadline:
            edges = [has_border(0, y, False) for y in (12, 24, geometry.height - 16)]
            edges.append(has_border(geometry.width // 2, 0, True))
            if all(edge == (not flags) for edge in edges):
                break
            time.sleep(0.05)
        else:
            raise AssertionError(f"Unexpected frame for EWMH state {flags}: {edges}")


if __name__ == "__main__":
    with subprocess.Popen([sys.argv[1], "--demo"]) as app:
        try:
            window_id = subprocess.check_output(["xdotool", "search", "--sync", "--onlyvisible",
                                                 "--pid", str(app.pid)], timeout=12).splitlines()[0]
            with closing(display.Display()) as connection:
                check_frame(connection, connection.create_resource_object("window", int(window_id)))
        finally:
            app.terminate()
    print("X11 frame transitions passed")
