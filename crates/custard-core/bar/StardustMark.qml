import QtQuick
import QtQuick.Shapes

// The wireless mark, drawn rather than taken from a font: stardust in place
// of the usual arcs. A four-pointed star at the foot and five rays fanning
// up from it, each breaking up into dust as it goes: a short line by the
// star, a dot past it, and a gold dot at the tip. The signal lights them
// from the star out, one step each: the line, then the dot, then the gold
// at full strength. A small sparkle in the top right corner is Bluetooth.
// Drawn on a 32 × 20 grid and scaled to `size`.
//  - mode: "wifi" (lit by `level`), "wired" (all lit), "offline" (none lit,
//    the star hollow), or "off" (Wi-Fi turned off: fainter still);
//  - level: 0 to 3, the Wi-Fi signal's steps;
//  - bluetooth: "none" (off or no adapter: no sparkle), "on" (dim) or
//    "connected" (lit).
// The unlit parts are drawn faint rather than left out, so the mark is the
// same size whatever it shows and the modules beside it never shift.
Item {
    id: mark

    property string mode: "wifi"
    property int level: 3
    property string bluetooth: "none"
    // Drawn to this height, in whole pixels.
    property int size: 18

    readonly property real k: mark.size / 20
    readonly property color ray: Theme.foreground
    readonly property color dust: Theme.yellow
    readonly property color faint: Theme.wash(Theme.foreground, mark.mode === "off" ? 0.1 : 0.22)
    readonly property int lit: mark.mode === "wired" ? 3 : mark.mode === "wifi" ? Math.max(0, Math.min(3, mark.level)) : 0

    // The star's middle, the rays' angles from straight up (degrees), the
    // line's start and end and the dots' distances, from the middle. The
    // gaps are wide enough to stay open at 16 pixels.
    readonly property real ox: 14.5
    readonly property real oy: 17
    readonly property var angles: [-60, -30, 0, 30, 60]
    readonly property var line: [5, 8.6]
    readonly property real dot1: 11.6
    readonly property real dot2: 15.4

    function at(angle, r) {
        const a = angle * Math.PI / 180;
        return [mark.ox + r * Math.sin(a), mark.oy - r * Math.cos(a)];
    }
    function lines() {
        let d = "";
        for (const angle of mark.angles) {
            const p = mark.at(angle, mark.line[0]);
            const q = mark.at(angle, mark.line[1]);
            d += "M " + p[0].toFixed(2) + " " + p[1].toFixed(2) + " L " + q[0].toFixed(2) + " " + q[1].toFixed(2) + " ";
        }
        return d;
    }
    // Dots: lines of no length with round caps.
    function dots(r) {
        let d = "";
        for (const angle of mark.angles) {
            const p = mark.at(angle, r);
            d += "M " + p[0].toFixed(2) + " " + p[1].toFixed(2) + " l 0.01 0 ";
        }
        return d;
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

    implicitWidth: Math.ceil(32 * mark.k)
    implicitHeight: mark.size

    Shape {
        width: 32
        height: 20
        preferredRendererType: Shape.CurveRenderer
        transform: Scale { xScale: mark.k; yScale: mark.k }

        ShapePath {
            strokeWidth: 1.7
            strokeColor: mark.lit >= 1 ? mark.ray : mark.faint
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathSvg { path: mark.lines() }
        }
        ShapePath {
            strokeWidth: 2.3
            strokeColor: mark.lit >= 2 ? mark.ray : mark.faint
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathSvg { path: mark.dots(mark.dot1) }
        }
        ShapePath {
            strokeWidth: 2.5
            strokeColor: mark.lit >= 3 ? mark.dust : mark.faint
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathSvg { path: mark.dots(mark.dot2) }
        }
        // The star the rays come from: hollow while offline.
        ShapePath {
            strokeWidth: 1
            strokeColor: mark.mode === "offline" || mark.mode === "off" ? mark.faint : mark.dust
            fillColor: mark.mode === "offline" || mark.mode === "off" ? "transparent" : mark.dust
            joinStyle: ShapePath.MiterJoin
            PathSvg { path: mark.star(mark.ox, mark.oy, 3.2, 0.9) }
        }
        // Bluetooth's sparkle.
        ShapePath {
            strokeWidth: 0.9
            strokeColor: mark.bluetooth === "connected" ? Theme.blue
                       : mark.bluetooth === "on" ? Theme.wash(Theme.foreground, 0.45) : "transparent"
            fillColor: mark.bluetooth === "connected" ? Theme.blue : "transparent"
            joinStyle: ShapePath.MiterJoin
            PathSvg { path: mark.star(29, 3.3, 3, 0.75) }
        }
    }
}
