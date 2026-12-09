import QtQuick
import dev.hyprcustard.gui

// A shape raised out of the background, lit at the top left and shadowed at
// the bottom right. Cards, buttons and handles are drawn on one. With `sunk`
// it is pressed into the background instead, which is how a held button, a
// field or the item that is chosen looks.
//
// The shading is one shader (shaders/neu.frag), so shadows are smooth rather
// than banded. The software renderer cannot run it and gets a flat shape.
//
// In the neubrutalism style (Theme.brutal) it is a flat face with a thick
// outline over a hard shadow `depth` pixels to the bottom right; sunk, it
// keeps the outline and has no shadow. The face never moves.
Item {
    id: neu

    property bool sunk: false
    property real radius: Theme.radius
    property real depth: neu.sunk ? Theme.depthInset : Theme.depth
    property color fill: neu.sunk ? Theme.well : Theme.face
    // What has the keyboard's focus. It shows as depth, not as an outline: a
    // raised shape stands further out with darker shadows, and a pressed-in
    // one sinks further in. Neubrutalism outlines it in `ringColor`.
    property bool ring: false
    property color ringColor: Theme.accent
    // Neubrutalism only: the outline's color, for a shape that needs one
    // besides the ink. Without outlines, shadow alone sets a shape apart.
    property color edge: "transparent"
    // Pressed in only: paint the background around the shape, inside this
    // item's own rectangle. A well that content scrolls in is drawn over it
    // with a clear `fill` and `framed`, which hides the content in its
    // rounded corners.
    property bool framed: false

    readonly property bool _lift: neu.ring && !neu._brutal
    // A pressed-in shape never shades more than a quarter of its own height,
    // so a thin slider track does not go entirely dark.
    readonly property real _depth: neu.sunk
        ? Math.min(neu.depth + (neu._lift ? 2 : 0), Math.min(neu.width, neu.height) / 4)
        : neu.depth + (neu._lift ? 1.5 : 0)
    readonly property real _strength: neu._lift && !neu.sunk ? 1.5 : 1
    readonly property real _blur: Math.max(1, neu._depth * (neu.sunk ? Theme.specNeuSunkBlur : Theme.raisedBlur))
    // Room around a raised shape for its shadows to fade out in.
    readonly property real _room: neu.sunk ? 0 : Math.ceil(neu._depth + neu._blur * 3)
    readonly property bool _software: GraphicsInfo.api === GraphicsInfo.Software
    readonly property bool _brutal: Theme.brutal

    ShaderEffect {
        visible: !neu._software && !neu._brutal
        x: -neu._room
        y: -neu._room
        width: neu.width + neu._room * 2
        height: neu.height + neu._room * 2

        readonly property size size: Qt.size(width, height)
        readonly property rect shape: Qt.rect(neu._room, neu._room, neu.width, neu.height)
        readonly property real radius: neu.radius
        // Acrylic's floating card is lit from straight above, so its
        // shadow falls down rather than to the bottom right.
        readonly property real offset: neu.sunk ? neu._depth * Theme.specNeuSunkOffset
                                                : neu._depth * (Theme.acrylic ? Theme.specAcrylicDropOffset : 1)
        readonly property real blur: neu._blur
        readonly property real sunk: neu.sunk ? 1 : 0
        readonly property color fill: neu.fill
        readonly property color dark: neu._stronger(Theme.acrylic
            ? (neu.sunk ? Theme.innerShadow : Theme.dropShadow)
            : (neu.sunk ? Theme.innerDark : Theme.shadowDark))
        readonly property color light: neu._stronger(Theme.acrylic
            ? Theme.rim
            : (neu.sunk ? Theme.innerLight : Theme.shadowLight))
        readonly property color ground: Theme.bg
        readonly property real convex: neu.sunk || Theme.acrylic ? 0 : Theme.convex
        readonly property real framed: neu.sunk && neu.framed ? 1 : 0
        // Acrylic: a raised card floats, with one shadow under it outside
        // its edge only, so the face stays see-through, and a lit rim; a
        // pressed-in one is shaded from straight above.
        readonly property real glass: Theme.acrylic ? 1 : 0
        // The window is opaque under its shapes: their shadows may fall
        // under them (the bar draws its shadows only outside).
        readonly property real outside: 0

        fragmentShader: "qrc:/qt/qml/dev/hyprcustard/gui/shaders/neu.frag.qsb"
    }

    // The flat stand-in for the software renderer.
    Rectangle {
        visible: neu._software && !neu._brutal
        anchors.fill: parent
        radius: neu.radius
        color: neu.fill
        border.width: 1
        // No shading here to show focus with, so it is a hairline instead.
        border.color: neu.ring ? Theme.wash(neu.ringColor, 0.7) : Theme.wash(Theme.fg, 0.08)
    }

    // Neubrutalism: the hard shadow, then the outlined face. An `edge` is
    // the outline's color, at full strength.
    // A faded shape (a disabled button) lies flat: its shadow would show
    // through the face.
    Rectangle {
        visible: neu._brutal && !neu.sunk && neu.depth > 0 && neu.opacity >= 1
        x: Math.round(neu.depth)
        y: Math.round(neu.depth)
        width: neu.width
        height: neu.height
        radius: neu.radius
        color: Theme.drop
    }
    Rectangle {
        visible: neu._brutal
        anchors.fill: parent
        radius: neu.radius
        color: neu.fill
        border.width: Theme.inkWidth
        border.color: neu.edge.a > 0 ? Theme.opaque(neu.edge) : Theme.ink
    }

    // Neubrutalism's focus ring, outside the outline so the two do not merge.
    Rectangle {
        visible: neu.ring && neu._brutal
        anchors.fill: parent
        anchors.margins: -(Theme.inkWidth + 2)
        radius: neu.radius + Theme.inkWidth + 2
        color: "transparent"
        border.width: 2
        border.color: neu.ringColor
    }

    function _stronger(c) {
        return neu._strength === 1 ? c : Qt.rgba(c.r, c.g, c.b, Math.min(1, c.a * neu._strength))
    }
}
