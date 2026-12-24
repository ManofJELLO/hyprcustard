import QtQuick

// A shape raised out of the background or pressed into it, lit at the top
// left and shadowed at the bottom right, like hyprcustard's own window. The
// shading is hyprcustard's own shape shader (neu.frag.qsb, beside this file,
// built from crates/custard-gui/shaders/neu.frag), so the shadows are smooth
// rather than banded; without a GPU it is a flat shape. Its numbers come
// from style/spec.toml, shared with the window and the Qt style.
//
// In acrylic (Config.acrylic) it is a frosted sheet with a shadow cast
// straight down and a lit rim along its top; sunk, a darker coat shaded
// along its top edge.
//
// In neubrutalism (Config.brutal) it is a face with a thick outline over a
// hard shadow offset to the bottom right; sunk, it has no shadow. The
// shadow is drawn outside the face only, so a see-through face stays
// see-through. Nothing moves when it sinks: only the shadow goes. `lit`, it
// is filled with `tint` at full strength: the chosen one among several.
Item {
    id: neu

    property bool sunk: false
    // Standing on the wallpaper rather than on the bar's own color: in
    // neumorphic, one plain shadow to the bottom right instead of the light
    // and dark pair, which would not belong to anything there. In acrylic
    // it is a window, not a sheet on one: a window's own tint, the same as a
    // terminal's and the title bars' beside it.
    property bool floating: false
    // How much of its shadow it casts, 1 to 0: a window on its way out has
    // none (Closing).
    property real cast: 1
    property real radius: 6
    property real depth: neu.sunk ? Theme.depth : Theme.depth
    property color fill: Config.acrylic ? (neu.sunk ? Theme.frostWell
                                                           : neu.floating ? Theme.background : Theme.frostFace)
                                        : neu.sunk ? Theme.glass(Theme.well)
                                        : Config.brutal ? Theme.glass(Theme.face) : Theme.background
    // Neubrutalism only: filled with `tint` at full strength.
    property bool lit: false
    property color tint: Theme.aqua

    // A pressed-in shape never shades more than a quarter of its height.
    readonly property real _depth: neu.sunk ? Math.min(neu.depth, Math.min(neu.width, neu.height) / 4)
                                            : neu.depth
    readonly property bool _float: neu.floating && !neu.sunk && Theme.floats
    readonly property real _blur: Math.max(1, neu._depth * (neu.sunk ? Theme.specNeuSunkBlur
                                                            : neu._float ? Theme.specNeuFloatBlur
                                                            : Theme.blurShare))
    readonly property real _room: neu.sunk ? 0 : Math.ceil(neu._depth + neu._blur * 3)
    readonly property bool _software: GraphicsInfo.api === GraphicsInfo.Software
    readonly property bool _brutal: Config.brutal
    // The hard shadow's offset.
    readonly property int _offset: Math.round(neu.depth)

    function _casting(c) { return Qt.rgba(c.r, c.g, c.b, c.a * neu.cast); }

    ShaderEffect {
        visible: !neu._software && !neu._brutal
        x: -neu._room
        y: -neu._room
        width: neu.width + neu._room * 2
        height: neu.height + neu._room * 2

        readonly property size size: Qt.size(width, height)
        readonly property rect shape: Qt.rect(neu._room, neu._room, neu.width, neu.height)
        readonly property real radius: neu.radius
        // Acrylic's sheet is lit from straight above, so its shadow falls
        // down, a little short of the depth.
        readonly property real offset: neu.sunk ? neu._depth * Theme.specNeuSunkOffset
                                                : neu._float ? neu._depth * Theme.specNeuFloatOffset
                                                : neu._depth * (Config.acrylic ? Theme.specAcrylicDropOffset : 1)
        readonly property real blur: neu._blur
        readonly property real sunk: neu.sunk ? 1 : 0
        readonly property color fill: neu.fill
        readonly property color dark: neu._casting(Config.acrylic ? (neu.sunk ? Theme.innerShadow : Theme.dropShadow)
                                                   : neu._float ? Theme.floatShadow
                                                   : neu.sunk ? Theme.innerDark : Theme.shadowDark)
        readonly property color light: Config.acrylic ? Theme.rim
                                                      : neu._float ? "transparent"
                                                      : neu.sunk ? Theme.innerLight : Theme.shadowLight
        readonly property color ground: Theme.base
        readonly property real glass: Config.acrylic ? 1 : 0
        readonly property real convex: neu.sunk || Config.acrylic ? 0 : Theme.convex
        readonly property real framed: 0
        // The bar floats over the wallpaper and its fill may be see-through:
        // a shadow under the fill would darken it and hide the wallpaper.
        readonly property real outside: 1

        fragmentShader: Qt.resolvedUrl("neu.frag.qsb")
    }

    Rectangle {
        visible: neu._software && !neu._brutal
        anchors.fill: parent
        radius: neu.radius
        color: neu.fill
    }

    // Neubrutalism's shadow, as an L past the right and bottom edges.
    Rectangle {
        visible: neu._brutal && !neu.sunk
        opacity: neu.cast
        x: neu.width
        y: neu._offset
        width: neu._offset
        height: neu.height
        color: Theme.ink
    }
    Rectangle {
        visible: neu._brutal && !neu.sunk
        opacity: neu.cast
        x: neu._offset
        y: neu.height
        width: neu.width - neu._offset
        height: neu._offset
        color: Theme.ink
    }
    Rectangle {
        visible: neu._brutal
        anchors.fill: parent
        radius: Theme.specBrutalRadius
        color: neu.lit ? Theme.pop(neu.tint) : neu.fill
        border.width: Theme.inkWidth
        border.color: Theme.ink
    }
}
