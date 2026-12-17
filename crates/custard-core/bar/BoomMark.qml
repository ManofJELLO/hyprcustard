import QtQuick
import QtQuick.Shapes

// The volume mark's other drawing: a boom box, as big as its room. The red
// line of its dial reaches further across the louder it is. Drawn on the
// tiger's 52 × 40 grid (TigerMark) and scaled to `size`.
//  - level: 0 to 1; at 0 the dial is dark;
//  - muted: the dial dark too, and the box dimmed;
//  - mono: black and white, the dial's line as well.
// The colors are the drawing's own, not the scheme's. It is the same size
// whatever it shows, so the bar never shifts when the volume or the mute
// changes.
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
    readonly property color dial: mark.mono ? "#f4f4f4" : "#ff4a2e"
    // How far across the dial the line reaches. Even a little sound shows.
    readonly property real reach: mark.muted || mark.level <= 0 ? 0 : 0.12 + 0.88 * Math.min(1, mark.level)

    implicitWidth: Math.ceil(52 * mark.k)
    implicitHeight: mark.size
    opacity: mark.muted ? 0.6 : 1
    // Dimmed as one picture, so its parts do not show through each other.
    layer.enabled: mark.muted

    Shape {
        width: 52
        height: 40
        preferredRendererType: Shape.CurveRenderer
        transform: Scale { xScale: mark.k; yScale: mark.k }

        // The handle: ink, with the box's silver inside it.
        ShapePath {
            strokeWidth: 5.6
            strokeColor: mark.ink
            fillColor: "transparent"
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: "M 10 11 L 10 3.4 L 42 3.4 L 42 11" }
        }
        ShapePath {
            strokeWidth: 2.6
            strokeColor: mark.shell
            fillColor: "transparent"
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: "M 10 11 L 10 3.4 L 42 3.4 L 42 11" }
        }
        ShapePath {
            strokeWidth: 1.8
            strokeColor: mark.ink
            fillColor: mark.shell
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: "M 1 9.4 L 51 9.4 L 51 39 L 1 39 Z" }
        }
        // The dial across the top, and how loud it is.
        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.ink
            PathSvg { path: "M 4.4 12.2 L 47.6 12.2 L 47.6 17.4 L 4.4 17.4 Z" }
        }
        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.reach > 0 ? mark.dial : "transparent"
            PathSvg {
                path: "M 5.4 13.2 L " + (5.4 + 41.2 * mark.reach).toFixed(2) + " 13.2 L "
                    + (5.4 + 41.2 * mark.reach).toFixed(2) + " 16.4 L 5.4 16.4 Z"
            }
        }
        // The two speakers and the tape between.
        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.ink
            PathAngleArc { centerX: 12.8; centerY: 28.2; radiusX: 8.8; radiusY: 8.8; startAngle: 0; sweepAngle: 360 }
            PathAngleArc { centerX: 39.2; centerY: 28.2; radiusX: 8.8; radiusY: 8.8; startAngle: 0; sweepAngle: 360 }
            PathSvg { path: "M 23.4 22 L 28.6 22 L 28.6 34.4 L 23.4 34.4 Z" }
        }
        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.cone
            PathAngleArc { centerX: 12.8; centerY: 28.2; radiusX: 4.2; radiusY: 4.2; startAngle: 0; sweepAngle: 360 }
            PathAngleArc { centerX: 39.2; centerY: 28.2; radiusX: 4.2; radiusY: 4.2; startAngle: 0; sweepAngle: 360 }
        }
    }
}
