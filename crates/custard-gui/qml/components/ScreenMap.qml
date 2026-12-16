import QtQuick
import dev.hyprcustard.gui

// The screens as they stand beside each other, to scale, for the Displays
// page. Click one to choose it, drag it to move it.
//
// Nothing here moves but the screen being dragged, until it is let go. An
// outline shows where it will land: the session works that out, always
// beside another screen. The picture keeps its scale and place from one
// change to the next, and is fitted anew only when a screen no longer fits
// in it, one joins or leaves, or the window is resized.
Item {
    id: map

    // The screens with a place of their own: name, label, x, y, w, h, turn,
    // flipped, changed.
    property var screens: []
    property string chosen: ""
    // The connector this window is on.
    property string here: ""

    signal picked(string name)
    signal dropped(string name, real x, real y)

    implicitHeight: 300

    // Canvas pixels for one of the desktop's, and where its 0, 0 is.
    property real unit: 0.1
    property real originX: 0
    property real originY: 0

    // The screen being dragged, and where it would land.
    property string dragging: ""
    property var landing: null

    property string _names: ""
    property var _last: []

    function bounds(list) {
        var b = { l: Infinity, t: Infinity, r: -Infinity, b: -Infinity, w: 0, h: 0 }
        for (var i = 0; i < list.length; ++i) {
            var s = list[i]
            b.l = Math.min(b.l, s.x)
            b.t = Math.min(b.t, s.y)
            b.r = Math.max(b.r, s.x + s.w)
            b.b = Math.max(b.b, s.y + s.h)
            b.w = Math.max(b.w, s.w)
            b.h = Math.max(b.h, s.h)
        }
        return b
    }

    function fit() {
        if (map.screens.length === 0 || map.width <= 0 || map.height <= 0)
            return
        var b = map.bounds(map.screens)
        // With more than one, room around them to drag one to any side.
        var room = map.screens.length > 1 ? 0.42 : 0.12
        var w = b.r - b.l + 2 * room * b.w
        var h = b.b - b.t + 2 * room * b.h
        map.unit = Math.min(map.width / w, map.height / h)
        map.originX = (map.width - (b.l + b.r) * map.unit) / 2
        map.originY = (map.height - (b.t + b.b) * map.unit) / 2
    }

    // New places for the screens. Applying counts them from 0, 0 again, which
    // shifts them all alike: the picture shifts back, so nothing is seen to.
    function follow() {
        var names = map.screens.map(s => s.name).join(" ")
        var was = map._last
        var now = map.screens.map(s => ({ x: s.x, y: s.y, w: s.w, h: s.h }))
        map._last = now
        if (names !== map._names) {
            map._names = names
            map.fit()
            return
        }
        if (now.length === 0)
            return
        var dx = now[0].x - was[0].x
        var dy = now[0].y - was[0].y
        if ((dx !== 0 || dy !== 0) && now.every((s, i) => s.x - was[i].x === dx && s.y - was[i].y === dy
                                                && s.w === was[i].w && s.h === was[i].h)) {
            map.originX -= dx * map.unit
            map.originY -= dy * map.unit
        }
        var b = map.bounds(map.screens)
        var edge = 4
        if (map.originX + b.l * map.unit < edge || map.originY + b.t * map.unit < edge
                || map.originX + b.r * map.unit > map.width - edge
                || map.originY + b.b * map.unit > map.height - edge)
            map.fit()
    }

    onScreensChanged: map.follow()
    onWidthChanged: map.fit()
    onHeightChanged: map.fit()

    Inset {
        anchors.fill: parent
        radius: Theme.radiusSmall
    }

    // Where the dragged screen will land.
    Rectangle {
        readonly property var of: map.screens.find(s => s.name === map.dragging) || null
        visible: map.landing !== null && of !== null
        x: visible ? map.originX + map.landing.x * map.unit : 0
        y: visible ? map.originY + map.landing.y * map.unit : 0
        width: of ? of.w * map.unit : 0
        height: of ? of.h * map.unit : 0
        radius: Theme.brutal ? 0 : 4
        color: Theme.wash(Theme.accent, 0.14)
        border.width: 2
        border.color: Theme.accent
    }

    Repeater {
        // A count, not the list: a new state changes the screens in place
        // rather than making them again, which would drop a drag.
        model: map.screens.length

        Item {
            id: tile

            required property int index
            readonly property var screen: map.screens[tile.index]
                                          || ({ name: "", label: "", x: 0, y: 0, w: 1, h: 1, turn: 0, flipped: false })
            readonly property bool chosen: map.chosen === tile.screen.name
            readonly property bool held: map.dragging === tile.screen.name && map.dragging !== ""
            // Where the pointer has taken it, while held.
            property real heldX: 0
            property real heldY: 0

            x: tile.held ? tile.heldX : map.originX + tile.screen.x * map.unit
            y: tile.held ? tile.heldY : map.originY + tile.screen.y * map.unit
            width: tile.screen.w * map.unit
            height: tile.screen.h * map.unit
            z: tile.held ? 2 : tile.chosen ? 1 : 0

            activeFocusOnTab: true
            Accessible.role: Accessible.Button
            Accessible.name: tile.screen.label + ", " + tile.screen.name
            Keys.onSpacePressed: map.picked(tile.screen.name)
            Keys.onReturnPressed: map.picked(tile.screen.name)

            Raised {
                id: face
                anchors.fill: parent
                // A hairline between two that touch.
                anchors.margins: 1.5
                radius: Theme.brutal ? 0 : 5
                depth: Theme.brutal ? 0 : 2
                outline: 2
                ring: tile.activeFocus
                opacity: tile.held ? 0.85 : 1
                fill: tile.chosen ? (Theme.brutal ? Theme.pop(Theme.accent)
                                                  : Qt.tint(Theme.opaque(Theme.face), Theme.wash(Theme.accent, 0.28)))
                                  : Theme.opaque(Theme.face)
            }
            Rectangle {
                visible: !Theme.brutal
                anchors.fill: face
                radius: face.radius
                color: "transparent"
                border.width: tile.chosen ? 2 : 1
                border.color: tile.chosen ? Theme.accent : Theme.border
            }

            // The screen's own bottom edge, where its stand is: at the side
            // once it is turned. Flipped and turned, it could be either side,
            // so it is left out.
            Rectangle {
                readonly property int turn: tile.screen.turn
                readonly property bool upright: turn % 2 === 0
                readonly property real span: Math.min(46, (upright ? face.width : face.height) * 0.4)
                visible: upright || !tile.screen.flipped
                width: upright ? span : 4
                height: upright ? 4 : span
                radius: Theme.brutal ? 0 : 2
                color: Theme.brutal && tile.chosen ? Theme.ink : tile.chosen ? Theme.accent : Theme.muted
                x: face.x + (turn === 1 ? 5 : turn === 3 ? face.width - width - 5 : (face.width - width) / 2)
                y: face.y + (turn === 0 ? face.height - height - 5 : turn === 2 ? 5 : (face.height - height) / 2)
            }

            Column {
                id: words
                anchors.centerIn: parent
                width: parent.width - 22
                spacing: 1
                visible: width > 20

                readonly property color ink: Theme.brutal && tile.chosen ? Theme.ink : Theme.fg
                readonly property color dim: Theme.brutal && tile.chosen ? Theme.ink : Theme.fgDim

                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    text: tile.screen.label
                    color: words.ink
                    font.pixelSize: Theme.fontSize
                    font.weight: Font.DemiBold
                    wrapMode: Text.WordWrap
                    maximumLineCount: tile.height > 90 ? 3 : 1
                    elide: Text.ElideRight
                }
                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    visible: text !== tile.screen.label && tile.height > 64
                    text: tile.screen.name
                    color: words.dim
                    font.pixelSize: Theme.fontSizeSmall
                    elide: Text.ElideRight
                }
                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    visible: map.here === tile.screen.name && map.screens.length > 1 && tile.height > 84
                    text: "This window is here"
                    color: words.dim
                    font.pixelSize: Theme.fontSizeSmall
                    elide: Text.ElideRight
                }
            }

            MouseArea {
                id: area
                anchors.fill: parent
                cursorShape: map.screens.length > 1 ? (pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor)
                                                    : Qt.ArrowCursor
                // The page must not scroll away under a drag.
                preventStealing: true

                property real fromX: 0
                property real fromY: 0

                function let_go() {
                    map.dragging = ""
                    map.landing = null
                }

                onPressed: function (mouse) {
                    var at = mapToItem(map, mouse.x, mouse.y)
                    area.fromX = at.x
                    area.fromY = at.y
                    map.picked(tile.screen.name)
                }
                onPositionChanged: function (mouse) {
                    if (!pressed || map.screens.length < 2)
                        return
                    var at = mapToItem(map, mouse.x, mouse.y)
                    var dx = at.x - area.fromX
                    var dy = at.y - area.fromY
                    // A click that slips a little is not a drag.
                    if (!tile.held && Math.abs(dx) + Math.abs(dy) < 8)
                        return
                    var x = map.originX + tile.screen.x * map.unit + dx
                    var y = map.originY + tile.screen.y * map.unit + dy
                    tile.heldX = Math.max(0, Math.min(map.width - tile.width, x))
                    tile.heldY = Math.max(0, Math.min(map.height - tile.height, y))
                    map.dragging = tile.screen.name
                    var found = App.queryJson("displayLanding", {
                        name: tile.screen.name,
                        x: (tile.heldX - map.originX) / map.unit,
                        y: (tile.heldY - map.originY) / map.unit
                    })
                    map.landing = found && found.x !== undefined ? found : null
                }
                onReleased: {
                    if (!tile.held)
                        return
                    var x = (tile.heldX - map.originX) / map.unit
                    var y = (tile.heldY - map.originY) / map.unit
                    var name = tile.screen.name
                    area.let_go()
                    map.dropped(name, x, y)
                }
                onCanceled: area.let_go()
            }
        }
    }
}
