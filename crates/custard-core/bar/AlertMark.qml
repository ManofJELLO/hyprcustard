import QtQuick
import QtQuick.Shapes

// The notification mark, drawn rather than taken from a font: a bold
// exclamation mark, a tapering wedge over a square, laid on the pixel grid
// so it stays crisp at bar size.
//  - none: hollow, in the text color, its inside ruled with fine lines;
//  - waiting: filled red (in neubrutalism with an ink outline and a hard
//    shadow);
//  - quiet (do not disturb): hollow, dimmed and struck through.
Item {
    id: mark

    // "none", "waiting" or "quiet".
    property string state: "none"
    // Drawn to this height, in whole pixels.
    property int size: 14

    readonly property bool lit: mark.state === "waiting"
    readonly property bool quiet: mark.state === "quiet"
    readonly property color lineColor: Theme.foreground
    readonly property bool brutal: Config.brutal && mark.lit

    // The parts, in whole pixels: the wedge's top width and its stem, the
    // square under it, and the gap between them.
    readonly property int w: Math.max(6, Math.round(mark.size * 0.56) & ~1)
    readonly property int stem: Math.max(2, Math.round(mark.w * 0.34) & ~1)
    readonly property int dot: Math.max(4, Math.round(mark.w * 0.45) & ~1)
    readonly property int wedgeBottom: mark.size - mark.dot - Math.max(2, Math.round(mark.size / 9))
    readonly property real line: Math.max(1, Math.round(mark.size / 14))
    // Outlines run half a line inside the edge, on the pixel grid.
    readonly property real inset: mark.lit && !mark.brutal ? 0 : mark.line / 2
    readonly property int shadow: Math.max(1, Math.round(mark.size / 12))

    implicitWidth: mark.w + (mark.brutal ? mark.shadow : 0)
    implicitHeight: mark.size
    opacity: mark.quiet ? 0.6 : 1

    // The mark's outline, inset by i and moved by o, as an SVG path.
    function outline(i, o) {
        const c = mark.w / 2 + o;
        const top = i + o, bottom = mark.wedgeBottom - i + o;
        const x0 = (mark.w - mark.dot) / 2 + i + o, y0 = mark.size - mark.dot + i + o;
        const s = mark.dot - 2 * i;
        return "M " + (i + o) + " " + top
             + " L " + (mark.w - i + o) + " " + top
             + " L " + (c + mark.stem / 2 - i / 2) + " " + bottom
             + " L " + (c - mark.stem / 2 + i / 2) + " " + bottom + " Z"
             + " M " + x0 + " " + y0 + " h " + s + " v " + s + " h " + (-s) + " Z";
    }

    // The fine lines inside the hollow mark.
    Item {
        id: rules
        width: mark.w
        height: mark.size
        visible: false
        layer.enabled: true
        Repeater {
            model: Math.ceil(mark.size / 2)
            Rectangle {
                required property int index
                y: index * 2
                width: rules.width
                height: 1
                color: mark.lineColor
                opacity: 0.45
            }
        }
    }

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer

        // Neubrutalism's hard shadow, down and to the right.
        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.brutal ? Theme.ink : "transparent"
            PathSvg { path: mark.brutal ? mark.outline(0, mark.shadow) : "" }
        }
        ShapePath {
            strokeWidth: mark.lit && !mark.brutal ? 0 : mark.line
            strokeColor: mark.brutal ? Theme.ink : mark.lit ? "transparent" : mark.lineColor
            fillColor: mark.lit ? Theme.red : "transparent"
            fillItem: mark.state === "none" ? rules : null
            joinStyle: ShapePath.MiterJoin
            PathSvg { path: mark.outline(mark.inset, 0) }
        }
        // Do not disturb: struck through, corner to corner.
        ShapePath {
            strokeWidth: mark.quiet ? mark.line : 0
            strokeColor: mark.quiet ? mark.lineColor : "transparent"
            fillColor: "transparent"
            capStyle: ShapePath.FlatCap
            PathSvg { path: "M " + (mark.w + 1) + " 0 L -1 " + mark.size }
        }
    }
}
