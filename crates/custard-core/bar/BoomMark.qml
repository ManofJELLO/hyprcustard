import QtQuick
import QtQuick.Shapes

// The volume mark's other drawing: a boom box in a comic-book explosion, a
// jagged line around it that reaches further the louder it is. Drawn on the
// tiger's 52 × 40 grid (TigerMark) and scaled to `size`.
//  - level: 0 to 1; at 0 there is no explosion;
//  - muted: none either, and the box dimmed;
//  - mono: black and white, the explosion in the text's color.
// The colors are the drawing's own, not the scheme's. Room for the widest
// explosion is always kept, so the bar never shifts when the volume or the
// mute changes.
Item {
    id: mark

    property real level: 1
    property bool muted: false
    property bool mono: false
    // Drawn to this height, in whole pixels.
    property int size: 20

    readonly property real k: mark.size / 40
    readonly property color ink: "#141414"
    readonly property color shell: mark.mono ? "#f4f4f4" : "#c3cad4"
    readonly property color cone: mark.mono ? "#f4f4f4" : "#8f98a6"
    readonly property color dial: mark.mono ? mark.ink : "#e8442a"
    readonly property color blast: mark.mono ? Theme.foreground : "#ffc400"
    // How far the explosion reaches, 1 the edge of the drawing. Even a
    // little sound shows.
    readonly property real reach: mark.muted || mark.level <= 0 ? 0 : 0.2 + 0.8 * Math.min(1, mark.level)

    implicitWidth: Math.ceil(52 * mark.k)
    implicitHeight: mark.size
    opacity: mark.muted ? 0.6 : 1
    // Dimmed as one picture, so its parts do not show through each other.
    layer.enabled: mark.muted

    // From the middle to the side of a box of these half sizes, at an angle.
    function side(angle, halfWidth, halfHeight) {
        const c = Math.abs(Math.cos(angle)), s = Math.abs(Math.sin(angle));
        return Math.min(c > 1e-6 ? halfWidth / c : Infinity, s > 1e-6 ? halfHeight / s : Infinity);
    }

    // The jagged line, its points of uneven length.
    function jagged(reach) {
        if (reach <= 0)
            return "";
        const points = 12, uneven = [1, 0.74, 0.96, 0.68, 1, 0.8, 0.92];
        let path = "";
        for (let i = 0; i < 2 * points; ++i) {
            const a = -Math.PI / 2 + i * Math.PI / points;
            const near = mark.side(a, 16, 10.5), far = mark.side(a, 24.8, 18.6);
            const r = near + (far - near) * reach * (i % 2 === 0 ? uneven[(i / 2) % uneven.length] : 0.08);
            path += (i === 0 ? "M " : "L ") + (26 + r * Math.cos(a)).toFixed(2)
                    + " " + (20 + r * Math.sin(a)).toFixed(2) + " ";
        }
        return path + "Z";
    }

    Shape {
        width: 52
        height: 40
        preferredRendererType: Shape.CurveRenderer
        transform: Scale { xScale: mark.k; yScale: mark.k }

        ShapePath {
            strokeWidth: 2.6
            strokeColor: mark.reach > 0 ? mark.blast : "transparent"
            fillColor: "transparent"
            joinStyle: ShapePath.MiterJoin
            PathSvg { path: mark.jagged(mark.reach) }
        }
        // The handle: ink, with the box's silver inside it.
        ShapePath {
            strokeWidth: 4.4
            strokeColor: mark.ink
            fillColor: "transparent"
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: "M 15 13 L 15 9 L 37 9 L 37 13" }
        }
        ShapePath {
            strokeWidth: 2
            strokeColor: mark.shell
            fillColor: "transparent"
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: "M 15 13 L 15 9 L 37 9 L 37 13" }
        }
        ShapePath {
            strokeWidth: 1.6
            strokeColor: mark.ink
            fillColor: mark.shell
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: "M 10 12.5 L 42 12.5 L 42 32 L 10 32 Z" }
        }
        // The dial across the top, the two speakers and the tape between.
        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.dial
            PathSvg { path: "M 12.5 14.4 L 39.5 14.4 L 39.5 17 L 12.5 17 Z" }
        }
        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.ink
            PathAngleArc { centerX: 17; centerY: 24.4; radiusX: 5.6; radiusY: 5.6; startAngle: 0; sweepAngle: 360 }
            PathAngleArc { centerX: 35; centerY: 24.4; radiusX: 5.6; radiusY: 5.6; startAngle: 0; sweepAngle: 360 }
            PathSvg { path: "M 23.8 21 L 28.2 21 L 28.2 27.8 L 23.8 27.8 Z" }
        }
        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.cone
            PathAngleArc { centerX: 17; centerY: 24.4; radiusX: 2.5; radiusY: 2.5; startAngle: 0; sweepAngle: 360 }
            PathAngleArc { centerX: 35; centerY: 24.4; radiusX: 2.5; radiusY: 2.5; startAngle: 0; sweepAngle: 360 }
        }
    }
}
