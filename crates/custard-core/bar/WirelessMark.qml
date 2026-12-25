import QtQuick
import QtQuick.Shapes

// The wireless mark, drawn rather than taken from a font: the usual Wi-Fi
// fan, a dot and three arcs, with a four-pointed star in the top right
// corner for Bluetooth. Drawn on a 26 × 20 grid and scaled to `size`.
//  - mode: "wifi" (lit by `level`), "wired" (all lit), "offline" (none lit),
//    or "off" (Wi-Fi turned off: fainter still);
//  - level: 0 to 3, the arcs lit, from the dot out;
//  - bluetooth: "none" (off or no adapter: no star), "on" (an outline) or
//    "connected" (filled, in Bluetooth's blue).
// The star's blue is the drawing's own, not the scheme's: a scheme's "blue"
// can be any color, and the star should read as Bluetooth on every one.
// Unlit parts are drawn faint rather than left out, so the mark is the same
// size whatever it shows and the modules beside it never shift.
Item {
    id: mark

    property string mode: "wifi"
    property int level: 3
    property string bluetooth: "none"
    // Drawn to this height, in whole pixels.
    property int size: 18

    readonly property real k: mark.size / 20
    readonly property color lit: Theme.foreground
    readonly property color faint: Theme.wash(Theme.foreground, mark.mode === "off" ? 0.1 : 0.22)
    readonly property color btBlue: "#2f8cff"
    readonly property int arcsLit: mark.mode === "wired" ? 3
        : mark.mode === "wifi" ? Math.max(0, Math.min(3, mark.level)) : 0

    // The fan's foot, and its arcs' radii; each arc spans 45° either side
    // of straight up.
    readonly property real ox: 11
    readonly property real oy: 17.6
    readonly property var radii: [5.6, 10, 14.4]

    function arc(r) {
        const s = Math.SQRT1_2 * r;
        const n = v => v.toFixed(2);
        return "M " + n(mark.ox - s) + " " + n(mark.oy - s)
             + " A " + n(r) + " " + n(r) + " 0 0 1 " + n(mark.ox + s) + " " + n(mark.oy - s);
    }
    // A four-pointed star: points `r` out, waist `w` in.
    function star(cx, cy, r, w) {
        const n = v => v.toFixed(2);
        return "M " + n(cx) + " " + n(cy - r)
             + " L " + n(cx + w) + " " + n(cy - w) + " L " + n(cx + r) + " " + n(cy)
             + " L " + n(cx + w) + " " + n(cy + w) + " L " + n(cx) + " " + n(cy + r)
             + " L " + n(cx - w) + " " + n(cy + w) + " L " + n(cx - r) + " " + n(cy)
             + " L " + n(cx - w) + " " + n(cy - w) + " Z";
    }

    // How far the star's corner reaches past the fan. With no star it is
    // blank, so the module takes it as part of the room beside the mark.
    readonly property int overhang: Math.round(3.8 * mark.k)

    implicitWidth: Math.ceil(26 * mark.k)
    implicitHeight: mark.size

    Shape {
        width: 26
        height: 20
        preferredRendererType: Shape.CurveRenderer
        transform: Scale { xScale: mark.k; yScale: mark.k }

        // The dot: lit whenever any arc is.
        ShapePath {
            strokeWidth: 3.4
            strokeColor: mark.arcsLit > 0 ? mark.lit : mark.faint
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathSvg { path: "M " + mark.ox + " " + (mark.oy - 0.6) + " l 0.01 0" }
        }
        ShapePath {
            strokeWidth: 2.2
            strokeColor: mark.arcsLit >= 1 ? mark.lit : mark.faint
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathSvg { path: mark.arc(mark.radii[0]) }
        }
        ShapePath {
            strokeWidth: 2.2
            strokeColor: mark.arcsLit >= 2 ? mark.lit : mark.faint
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathSvg { path: mark.arc(mark.radii[1]) }
        }
        ShapePath {
            strokeWidth: 2.2
            strokeColor: mark.arcsLit >= 3 ? mark.lit : mark.faint
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathSvg { path: mark.arc(mark.radii[2]) }
        }
    }

    // Bluetooth's star, one shape for each look, shown and hidden. Not one
    // whose colors change: Qt never paints a path that is transparent when it
    // is made and gets its color before the first frame, which is when the
    // bar hears of the adapter and its devices.
    readonly property string starPath: mark.star(22.6, 3.4, 3.3, 0.8)
    Shape {
        width: 26
        height: 20
        preferredRendererType: Shape.CurveRenderer
        transform: Scale { xScale: mark.k; yScale: mark.k }
        visible: mark.bluetooth === "on"
        ShapePath {
            strokeWidth: 0.9
            strokeColor: Theme.wash(Theme.foreground, 0.55)
            fillColor: "transparent"
            joinStyle: ShapePath.MiterJoin
            PathSvg { path: mark.starPath }
        }
    }
    Shape {
        width: 26
        height: 20
        preferredRendererType: Shape.CurveRenderer
        transform: Scale { xScale: mark.k; yScale: mark.k }
        visible: mark.bluetooth === "connected"
        ShapePath {
            strokeWidth: 0.9
            strokeColor: mark.btBlue
            fillColor: mark.btBlue
            joinStyle: ShapePath.MiterJoin
            PathSvg { path: mark.starPath }
        }
    }
}
