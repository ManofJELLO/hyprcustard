import QtQuick
import QtQuick.Effects
import QtQuick.Shapes

// The notification mark, drawn rather than taken from a font: a crunchbang,
// "#!", in square bold strokes laid on the pixel grid so it stays crisp at
// bar size.
//  - none: hollow, in the text color, its inside ruled with fine lines;
//  - waiting: filled red (in neubrutalism over a hard ink shadow; an
//    outline as well would leave too little red at bar size);
//  - quiet (do not disturb): the hollow mark, dimmed, struck through
//    from corner to corner.
// While something prints, the fine lines are green, like the lines a printer
// lays down. Red covers them: that is for something to see to. The green is
// the drawing's own, not the scheme's.
// Do not disturb shows neither: nothing on it says something waits.
// Every state takes the same width, so the bar never shifts when it
// changes.
Item {
    id: mark

    // "none", "waiting" or "quiet".
    property string state: "none"
    property bool printing: false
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

    // Do not disturb's strike: from the bottom left corner to the top
    // right, a little heavier than the outline, with the mark cut away a
    // pixel either side of it so the two never blur together.
    readonly property real strike: Math.max(1.5, mark.line * 1.6)
    readonly property real strikeGap: Math.max(1, mark.line)
    readonly property string strikePath: "M " + mark.p(mark.strike / 2, mark.size - mark.strike / 2)
        + "L " + mark.p(mark.fullWidth - mark.strike / 2, mark.strike / 2)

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
                color: mark.printing && !mark.quiet ? "#2fbf71" : mark.lineColor
                opacity: mark.printing && !mark.quiet ? 1 : 0.45
            }
        }
    }

    // The mark itself; while quiet, shown through the cut below instead.
    Shape {
        id: art
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        visible: !mark.quiet
        layer.enabled: mark.quiet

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
            fillItem: mark.lit ? null : rules
            fillRule: ShapePath.OddEvenFill
            joinStyle: ShapePath.MiterJoin
            PathSvg { path: mark.crunchbang(mark.inset, 0) }
        }
    }

    // Where the mark is cut away for the strike.
    Shape {
        id: cut
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        visible: false
        layer.enabled: true
        ShapePath {
            strokeWidth: mark.strike + 2 * mark.strikeGap
            strokeColor: "black"
            fillColor: "transparent"
            capStyle: ShapePath.FlatCap
            PathSvg { path: mark.strikePath }
        }
    }
    // Made when it turns quiet, after the mark has its layer.
    Loader {
        anchors.fill: art
        active: mark.quiet
        sourceComponent: MultiEffect {
            source: art
            maskEnabled: true
            maskInverted: true
            maskSource: cut
        }
    }

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        visible: mark.quiet

        ShapePath {
            strokeWidth: mark.strike
            strokeColor: mark.lineColor
            fillColor: "transparent"
            capStyle: ShapePath.FlatCap
            PathSvg { path: mark.strikePath }
        }
    }
}
