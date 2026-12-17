import QtQuick
import QtQuick.Shapes

// hyprcustard's own mark, for the launcher: a bowl of custard with a
// meringue island floating on it, the app's icon simplified for a small size,
// drawn here so it stays crisp at bar size and needs no file or font. Drawn
// on the icon's grid, from its top left at (1, 15), and scaled to `size`.
// The colors are the drawing's own, not the scheme's.
Item {
    id: mark

    // Drawn to this height, in whole pixels.
    property int size: 16

    readonly property real k: mark.size / 47
    readonly property color ink: "#3a2412"

    implicitWidth: Math.ceil(62 * mark.k)
    implicitHeight: mark.size

    Shape {
        width: 62
        height: 47
        preferredRendererType: Shape.CurveRenderer
        transform: [
            Translate { x: -1; y: -15 },
            Scale { xScale: mark.k; yScale: mark.k }
        ]

        // The bowl, and the light on its side.
        ShapePath {
            strokeWidth: 3.5
            strokeColor: mark.ink
            fillColor: "#f4e8cc"
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: "M 3 32 C 4 50 17 60 32 60 C 47 60 60 50 61 32 Z" }
        }
        ShapePath {
            strokeWidth: 2.5
            strokeColor: "#fffaf0"
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            PathSvg { path: "M 12 47 C 17 53 23 55 28 55.5" }
        }
        // The custard.
        ShapePath {
            strokeWidth: 3.5
            strokeColor: mark.ink
            fillColor: "#f5b400"
            PathAngleArc { centerX: 32; centerY: 32; radiusX: 29; radiusY: 16; startAngle: 0; sweepAngle: 360 }
        }
        // The island.
        ShapePath {
            strokeWidth: 3.5
            strokeColor: mark.ink
            fillColor: "#fffdf4"
            joinStyle: ShapePath.RoundJoin
            PathSvg {
                path: "M 20 37 C 16 35 16 30 21 29 C 20 24 26 21 30 24 C 32 19 40 19 41 24 "
                    + "C 46 23 49 28 45 31 C 49 33 47 37 44 37.5 C 38 40 26 40 20 37 Z"
            }
        }
    }
}
