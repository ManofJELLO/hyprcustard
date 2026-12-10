import QtQuick
import QtQuick.Shapes

// The notification mark, drawn rather than taken from a font: a crunchbang,
// "#!", in square bold strokes laid on the pixel grid so it stays crisp at
// bar size.
//  - none: hollow, in the text color, its inside ruled with fine lines;
//  - waiting: filled red (in neubrutalism over a hard ink shadow; an
//    outline as well would leave too little red at bar size);
//  - quiet (do not disturb): a hollow square, crossed out, dimmed.
// Every state takes the same width, so the bar never shifts when it
// changes.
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
    readonly property real line: Math.max(1, Math.round(mark.size / 14))
    // Outlines run half a line inside the edge, on the pixel grid.
    readonly property real inset: mark.lit ? 0 : mark.line / 2
    readonly property int shadow: Math.max(1, Math.round(mark.size / 12))

    // The hash: a square box, its bars, and how far they reach past each
    // other.
    readonly property int hashSide: mark.size - 2
    readonly property int bar: Math.max(3, Math.round(mark.hashSide * 0.26))
    readonly property int reach: Math.max(2, Math.round(mark.hashSide * 0.17))
    readonly property int gap: Math.max(2, Math.round(mark.size / 7))
    // The bang: the wedge's top width and its stem, and the square under it.
    readonly property int w: Math.max(6, Math.round(mark.size * 0.56) & ~1)
    readonly property int stem: Math.max(2, Math.round(mark.w * 0.34) & ~1)
    readonly property int dot: Math.max(4, Math.round(mark.w * 0.45) & ~1)
    readonly property int wedgeBottom: mark.size - mark.dot - Math.max(2, Math.round(mark.size / 9))
    readonly property int bangX: mark.hashSide + mark.gap

    readonly property int fullWidth: mark.bangX + mark.w
    implicitWidth: mark.fullWidth + mark.shadow
    implicitHeight: mark.size
    opacity: mark.quiet ? 0.6 : 1

    function p(x, y) { return x + " " + y + " "; }

    // The hash's outline, every edge moved i inward, shifted by (ox, oy).
    function hash(i, ox, oy) {
        const S = mark.hashSide, e = mark.reach, t = mark.bar;
        // Each edge's place along an axis, moved inward toward the ink.
        const a = [i, e + i, e + t - i, S - e - t + i, S - e - i, S - i];
        const X = k => a[k] + ox, Y = k => a[k] + oy;
        const outer = [[1,0],[2,0],[2,1],[3,1],[3,0],[4,0],[4,1],[5,1],[5,2],[4,2],[4,3],[5,3],
                       [5,4],[4,4],[4,5],[3,5],[3,4],[2,4],[2,5],[1,5],[1,4],[0,4],[0,3],[1,3],
                       [1,2],[0,2],[0,1],[1,1]];
        const hole = [[2,2],[3,2],[3,3],[2,3]];
        const path = pts => "M " + pts.map(q => mark.p(X(q[0]), Y(q[1]))).join("L ") + "Z ";
        return path(outer) + path(hole);
    }

    // The bang's outline, inset by i, shifted by (ox, oy).
    function bang(i, ox, oy) {
        const c = mark.w / 2 + ox;
        const top = i + oy, bottom = mark.wedgeBottom - i + oy;
        const x0 = (mark.w - mark.dot) / 2 + i + ox, y0 = mark.size - mark.dot + i + oy;
        const s = mark.dot - 2 * i;
        return "M " + mark.p(i + ox, top)
             + "L " + mark.p(mark.w - i + ox, top)
             + "L " + mark.p(c + mark.stem / 2 - i / 2, bottom)
             + "L " + mark.p(c - mark.stem / 2 + i / 2, bottom) + "Z "
             + "M " + mark.p(x0, y0) + "h " + s + " v " + s + " h " + (-s) + " Z ";
    }

    function crunchbang(i, o) {
        return mark.hash(i, o, 1 + o) + mark.bang(i, mark.bangX + o, o);
    }

    // Do not disturb: a square, centered in the crunchbang's place, and an
    // X inside it that keeps clear of its sides.
    readonly property int boxSide: mark.size - 2
    readonly property real boxX: Math.round((mark.fullWidth - mark.boxSide) / 2) + mark.line / 2
    readonly property real boxY: 1 + mark.line / 2
    readonly property real boxS: mark.boxSide - mark.line
    readonly property real cross: Math.max(2, Math.round(mark.boxSide / 5))

    // The fine lines inside the hollow mark.
    Item {
        id: rules
        width: mark.fullWidth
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
        visible: !mark.quiet

        // Neubrutalism's hard shadow, down and to the right.
        ShapePath {
            strokeWidth: 0
            strokeColor: "transparent"
            fillColor: mark.brutal ? Theme.ink : "transparent"
            fillRule: ShapePath.OddEvenFill
            PathSvg { path: mark.brutal ? mark.crunchbang(0, mark.shadow) : "" }
        }
        ShapePath {
            strokeWidth: mark.lit ? 0 : mark.line
            strokeColor: mark.lit ? "transparent" : mark.lineColor
            fillColor: mark.lit ? Theme.red : "transparent"
            fillItem: mark.state === "none" ? rules : null
            fillRule: ShapePath.OddEvenFill
            joinStyle: ShapePath.MiterJoin
            PathSvg { path: mark.crunchbang(mark.inset, 0) }
        }
    }

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        visible: mark.quiet

        ShapePath {
            strokeWidth: mark.line
            strokeColor: mark.lineColor
            fillColor: "transparent"
            joinStyle: ShapePath.MiterJoin
            PathSvg {
                path: "M " + mark.p(mark.boxX, mark.boxY) + "h " + mark.boxS + " v " + mark.boxS
                      + " h " + (-mark.boxS) + " Z"
            }
        }
        ShapePath {
            strokeWidth: mark.line
            strokeColor: mark.lineColor
            fillColor: "transparent"
            capStyle: ShapePath.FlatCap
            PathSvg {
                path: {
                    const a = mark.boxX + mark.cross, b = mark.boxX + mark.boxS - mark.cross;
                    const c = mark.boxY + mark.cross, d = mark.boxY + mark.boxS - mark.cross;
                    return "M " + mark.p(a, c) + "L " + mark.p(b, d) + "M " + mark.p(b, c) + "L " + mark.p(a, d);
                }
            }
        }
    }
}
