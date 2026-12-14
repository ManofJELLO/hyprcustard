#!/usr/bin/env python3
# Draws the title bar buttons' marks as PNGs for CustardBars, the app's own
# title bar plugin, which draws a picture on a button and tints it in the
# button's icon color: the crunchbang's hash for close, as AlertMark.qml
# draws the bar's notification mark, and the rest in the same hand.
#
#   make marks
#
# writes crates/custard-core/marks/*.png with nothing but Python. They are
# committed; nobody building or installing the app needs this.
#
# Each mark is drawn below on a 13-pixel grid:
#   #  ink: the hollow outline, one pixel wide, opaque;
#   o  inside the outline: ruled on every other row at half strength, as
#      AlertMark rules its hash (one pixel at 0.45);
#   .  empty.
# A PNG is white, its alpha the ink, 13 pixels high. CustardBars scales it by
# whole steps without smoothing, so at 13 pixels (or 26 on a monitor at
# scale 2) every edge lands on a pixel.
import os
import struct
import sys
import zlib

GRID = 13
# AlertMark rules the rows its hash has at odd y.
RULED = lambda y: y % 2 == 1

MARKS = {
    # Close: the crunchbang's hash, as AlertMark draws it at 14 pixels.
    "close": """
        . . # # # . . . # # # . .
        . . # o # . . . # o # . .
        # # o o o # # # o o o # #
        # o o o o o o o o o o o #
        # # o o o # # # o o o # #
        . . # o # . . . # o # . .
        . . # o # . . . # o # . .
        . . # o # . . . # o # . .
        # # o o o # # # o o o # #
        # o o o o o o o o o o o #
        # # o o o # # # o o o # #
        . . # o # . . . # o # . .
        . . # # # . . . # # # . .
    """,
    # Maximize: a diamond parted across the middle, growing up and down.
    "maximize": """
        . . . . . . # . . . . . .
        . . . . . # o # . . . . .
        . . . . # o o o # . . . .
        . . . # o o o o o # . . .
        . . # o o o o o o o # . .
        . # # # # # # # # # # # .
        . . . . . . . . . . . . .
        . # # # # # # # # # # # .
        . . # o o o o o o o # . .
        . . . # o o o o o # . . .
        . . . . # o o o # . . . .
        . . . . . # o # . . . . .
        . . . . . . # . . . . . .
    """,
    # Float: Hyprland's drop, its ring split at the top.
    "float": """
        . . . . # . # . . . .
        . . . # # . # # . . .
        . . # o # . # o # . .
        . . # o # . # o # . .
        . # o # . . . # o # .
        # o o # . . . # o o #
        # o # . . . . . # o #
        # o # . . . . . # o #
        # o # . . . . . # o #
        # o o # . . . # o o #
        . # o o # # # o o # .
        . . # o o o o o # . .
        . . . # # # # # . . .
    """,
    # Maximize, whole: the diamond without the part.
    "maximize.whole": """
        . . . . . . # . . . . . .
        . . . . . # o # . . . . .
        . . . . # o o o # . . . .
        . . . # o o o o o # . . .
        . . # o o o o o o o # . .
        . # o o o o o o o o o # .
        # o o o o o o o o o o o #
        . # o o o o o o o o o # .
        . . # o o o o o o o # . .
        . . . # o o o o o # . . .
        . . . . # o o o # . . . .
        . . . . . # o # . . . . .
        . . . . . . # . . . . . .
    """,
}


def rows(art):
    out = [line.split() for line in art.strip().splitlines()]
    assert len(out) == GRID, f"{len(out)} rows, not {GRID}"
    assert len({len(r) for r in out}) == 1, "ragged rows"
    return out


def png(art, path):
    """The mark as a white PNG whose alpha is the ink."""
    grid = rows(art)
    alpha = {"#": 255, "o": 128, ".": 0}
    raw = b""
    for y, row in enumerate(grid):
        raw += b"\0"
        for c in row:
            a = alpha[c] if (c != "o" or RULED(y)) else 0
            raw += bytes((255, 255, 255, a))
    chunk = lambda kind, data: (struct.pack(">I", len(data)) + kind + data
                                + struct.pack(">I", zlib.crc32(kind + data)))
    head = struct.pack(">IIBBBBB", len(grid[0]), len(grid), 8, 6, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head)
                + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


if __name__ == "__main__":
    out = sys.argv[1] if len(sys.argv) > 1 else "crates/custard-core/marks"
    os.makedirs(out, exist_ok=True)
    for name, art in MARKS.items():
        png(art, os.path.join(out, name.replace(".", "-") + ".png"))
