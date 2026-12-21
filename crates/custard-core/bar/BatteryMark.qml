import QtQuick
import QtQuick.Shapes

// The battery, drawn rather than taken from a font: an outline with a nub on
// the right. On battery it is filled as far as the charge goes, green from
// 75%, in the text's color from 40%, yellow from 20% and red below. Plugged
// in, it holds a lightning bolt in the text's color instead. With no battery
// it is an empty, faint outline. Drawn on a 26 × 20 grid and scaled to
// `size`; it is the same size whatever it shows, so nothing beside it moves.
Item {
    id: mark

    // 0 to 1.
    property real level: 0
    property bool plugged: false
    property bool present: true
    // Drawn to this height, in whole pixels.
    property int size: 18

    readonly property real k: mark.size / 20
    readonly property color line: mark.present ? Theme.foreground : Theme.wash(Theme.foreground, 0.35)
    readonly property int percent: Math.round(mark.level * 100)
    readonly property color fill: mark.percent >= 75 ? Theme.green
        : mark.percent >= 40 ? Theme.foreground
        : mark.percent >= 20 ? Theme.yellow
        : Theme.red

    // Grid units to whole pixels, so the outline stays sharp at any size.
    function px(v) { return Math.round(v * mark.k); }

    // The body's box, its outline, and the room inside it.
    readonly property int bodyX: px(1)
    readonly property int bodyY: px(4.5)
    readonly property int bodyW: px(22) - bodyX
    readonly property int bodyH: px(15.5) - bodyY
    readonly property int stroke: Math.max(1, px(1.6))
    readonly property int gap: Math.max(1, px(1))
    readonly property int innerW: bodyW - 2 * (stroke + gap)

    implicitWidth: Math.ceil(26 * mark.k)
    implicitHeight: mark.size

    Rectangle {
        id: body
        x: mark.bodyX
        y: mark.bodyY
        width: mark.bodyW
        height: mark.bodyH
        radius: Math.max(1, mark.px(2.4))
        color: "transparent"
        border.width: mark.stroke
        border.color: mark.line
    }
    // The nub.
    Rectangle {
        x: body.x + body.width + Math.max(1, mark.px(0.6))
        width: Math.max(2, mark.px(2.2))
        height: Math.max(3, mark.px(4.4))
        y: body.y + Math.round((body.height - height) / 2)
        radius: Math.max(1, mark.px(1))
        color: mark.line
    }
    // The charge, on battery: at least a sliver while there is any.
    Rectangle {
        visible: mark.present && !mark.plugged && mark.level > 0
        x: body.x + mark.stroke + mark.gap
        y: body.y + mark.stroke + mark.gap
        height: body.height - 2 * (mark.stroke + mark.gap)
        width: Math.max(Math.min(2, mark.innerW), Math.round(mark.innerW * Math.min(1, mark.level)))
        radius: Math.max(1, mark.px(1.1))
        color: mark.fill
    }
    // The bolt, plugged in.
    Shape {
        visible: mark.present && mark.plugged
        width: 26
        height: 20
        preferredRendererType: Shape.CurveRenderer
        transform: Scale { xScale: mark.k; yScale: mark.k }
        ShapePath {
            strokeWidth: 0.8
            strokeColor: mark.line
            fillColor: mark.line
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: "M 13.4 5.7 L 7.4 11.1 L 11 11.1 L 9.9 14.3 L 15.9 8.9 L 12.3 8.9 Z" }
        }
    }
}
