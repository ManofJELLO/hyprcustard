#!/usr/bin/env python3
# Makes "Hyprcustard Marks", the small font that carries the title bar
# buttons' marks. hyprbars draws a button's icon as text in the bar's font
# and cannot show a picture, so the marks the bar draws in QML (the
# crunchbang's hash, and the rest in the same hand) reach hyprbars as glyphs.
#
#   make marks-font
#
# which runs this with fontTools (pip install fonttools) and writes
# crates/custard-core/fonts/HyprcustardMarks.ttf. The output is committed;
# nobody building or installing the app needs fontTools.
#
# Each mark is drawn below on a 13-pixel grid, as AlertMark.qml draws the
# notification mark at bar size:
#   #  ink: the hollow outline, one pixel wide;
#   o  inside the outline: ruled, on every other row, with a line half a
#      pixel high, which shows at about the strength of AlertMark's rules
#      (one pixel at 0.45);
#   .  empty.
# The em is the grid's height and the font has no descent, so Pango gives a
# glyph a line exactly 13 pixels high and hyprbars centers it in the button.
# At 13 pixels (a button of size 21 at scale 1) every edge lands on a pixel.
#
# The marks sit in Supplementary Private Use Area-B, which Nerd Fonts leave
# alone, so a family list like "Their Font, Hyprcustard Marks" draws titles
# in their font and only these codepoints in this one.
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

GRID = 13
UNIT = 80  # font units per pixel
UPM = GRID * UNIT
# AlertMark rules the rows its hash has at odd y.
RULED = lambda y: y % 2 == 1
RULE_HEIGHT = 0.5

MARKS = {
    # Close: the crunchbang's hash, as AlertMark draws it at 14 pixels.
    0x100A01: ("close", """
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
    """),
    # Maximize: a diamond parted across the middle, growing up and down.
    0x100A02: ("maximize", """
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
    """),
    # Float: Hyprland's drop, its ring split at the top.
    0x100A03: ("float", """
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
    """),
    # Maximize, whole: the diamond without the part.
    0x100A04: ("maximize.whole", """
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
    """),
}


def rows(art):
    out = [line.split() for line in art.strip().splitlines()]
    assert len(out) == GRID, f"{len(out)} rows, not {GRID}"
    assert len({len(r) for r in out}) == 1, "ragged rows"
    return out


def rect(pen, x0, y0, x1, y1):
    """A rectangle in pixels, y down from the top, wound clockwise."""
    X = lambda x: round(x * UNIT)
    Y = lambda y: round((GRID - y) * UNIT)
    pen.moveTo((X(x0), Y(y0)))
    pen.lineTo((X(x1), Y(y0)))
    pen.lineTo((X(x1), Y(y1)))
    pen.lineTo((X(x0), Y(y1)))
    pen.closePath()


def glyph(art):
    """The glyph and its width in pixels. Runs of ink along a row become one
    rectangle each, and so do runs of ruled inside."""
    grid = rows(art)
    pen = TTGlyphPen(None)
    for y, row in enumerate(grid):
        x = 0
        while x < len(row):
            c = row[x]
            end = x
            while end < len(row) and row[end] == c:
                end += 1
            if c == "#":
                rect(pen, x, y, end, y + 1)
            elif c == "o" and RULED(y):
                rect(pen, x, y, end, y + RULE_HEIGHT)
            elif c not in ".o":
                raise ValueError(f"unknown cell {c!r}")
            x = end
    return pen.glyph(), len(grid[0])


def build(path):
    names = [".notdef", "space"]
    glyphs = {".notdef": TTGlyphPen(None).glyph(), "space": TTGlyphPen(None).glyph()}
    metrics = {".notdef": (UPM // 2, 0), "space": (UPM // 2, 0)}
    cmap = {0x20: "space"}
    for code, (name, art) in MARKS.items():
        g, width = glyph(art)
        names.append(name)
        glyphs[name] = g
        metrics[name] = (width * UNIT, 0)
        cmap[code] = name

    fb = FontBuilder(UPM, isTTF=True)
    fb.font.recalcTimestamp = False
    fb.setupGlyphOrder(names)
    fb.setupCharacterMap(cmap)
    fb.setupGlyf(glyphs)
    fb.setupHorizontalMetrics(metrics)
    fb.setupHorizontalHeader(ascent=UPM, descent=0)
    fb.setupNameTable({
        "familyName": "Hyprcustard Marks",
        "styleName": "Regular",
        "uniqueFontIdentifier": "hyprcustard: Hyprcustard Marks",
        "fullName": "Hyprcustard Marks",
        "psName": "HyprcustardMarks-Regular",
        "version": "Version 1.000",
        "copyright": "hyprcustard contributors",
        "licenseDescription": "Licensed as hyprcustard is.",
    })
    fb.setupOS2(
        sTypoAscender=UPM, sTypoDescender=0, sTypoLineGap=0,
        usWinAscent=UPM, usWinDescent=0,
        fsSelection=0x40 | 0x80,  # regular, use typo metrics
        achVendID="CSTD",
        version=4,
    )
    fb.setupPost()
    # Fixed dates (2026-12-13), so the same drawings give the same bytes.
    fb.font["head"].created = fb.font["head"].modified = 3_879_964_800
    fb.save(path)


if __name__ == "__main__":
    build(sys.argv[1] if len(sys.argv) > 1 else "crates/custard-core/fonts/HyprcustardMarks.ttf")
