import QtQuick
import QtQuick.Shapes

// The system mark, drawn rather than taken from a font: a chip with a
// heartbeat in it, beating twice (the Doctor has two hearts). Drawn on a
// 24 × 20 grid and scaled to `size`.
//  - hot: the beat turns red, when what the bar shows is running high.
// The beat's green and red are the drawing's own, not the scheme's, like
// the Bluetooth star's blue: a scheme's "green" can be any color. It is
// still, and the same size whatever it shows, so nothing beside it shifts.
Item {
    id: mark

    property bool hot: false
    // Drawn to this height, in whole pixels.
    property int size: 18

    readonly property real k: mark.size / 20
    readonly property color line: Theme.foreground
    readonly property color beat: mark.hot ? "#f0444c" : "#2fbf71"

    implicitWidth: Math.ceil(24 * mark.k)
    implicitHeight: mark.size

    Shape {
        width: 24
        height: 20
        preferredRendererType: Shape.CurveRenderer
        transform: Scale { xScale: mark.k; yScale: mark.k }

        // The chip, and its legs.
        ShapePath {
            strokeWidth: 1.8
            strokeColor: mark.line
            fillColor: "transparent"
            capStyle: ShapePath.FlatCap
            joinStyle: ShapePath.RoundJoin
            PathSvg {
                path: "M 5 2.9 H 19 Q 20.6 2.9 20.6 4.5 V 15.5 Q 20.6 17.1 19 17.1 H 5 "
                    + "Q 3.4 17.1 3.4 15.5 V 4.5 Q 3.4 2.9 5 2.9 Z "
                    + "M 8 2.4 V 0 M 12 2.4 V 0 M 16 2.4 V 0 M 8 17.6 V 20 M 12 17.6 V 20 M 16 17.6 V 20 "
                    + "M 2.9 6.6 H 0 M 2.9 13.4 H 0 M 21.1 6.6 H 24 M 21.1 13.4 H 24"
            }
        }
        // The two beats.
        ShapePath {
            strokeWidth: 1.8
            strokeColor: mark.beat
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: "M 6 11.4 H 7 L 8.9 5.9 L 10.9 14 L 12.2 11.4 L 13.8 6.9 L 15.6 13.4 L 16.5 11.4 H 18" }
        }
    }
}
