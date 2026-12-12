import QtQuick

// A volume slider in the bar's style, as hyprcustard's own window draws one:
// a track pressed into the card, filled with the accent up to the value,
// and a small raised knob. In neubrutalism the track and knob are square,
// outlined in ink, and the fill is the accent at full strength. Flat, it is
// a thin track and a round knob.
//
// Click or drag to set it; the wheel moves it by 1%. It only moves the
// value: nothing around it shifts.
Item {
    id: root

    // 0 to 1.
    property real value: 0
    property color tint: Theme.aqua
    property bool active: true
    readonly property bool pressed: drag.pressed

    // While it is held, what the pointer says rather than what came back.
    property real held: 0
    readonly property real shown: drag.pressed ? root.held : Math.max(0, Math.min(1, root.value))

    signal moved(real value)

    readonly property int knob: Math.round(Theme.fontSize * 1.25)
    readonly property int trackHeight: Config.shaped ? 8 : 4
    readonly property real travel: Math.max(0, width - knob)

    implicitHeight: knob + 4
    opacity: active ? 1 : 0.45

    function at(x) {
        return root.travel <= 0 ? 0 : Math.max(0, Math.min(1, (x - root.knob / 2) / root.travel));
    }

    // The track.
    Rectangle {
        visible: !Config.shaped
        x: root.knob / 2
        width: root.travel
        height: root.trackHeight
        anchors.verticalCenter: parent.verticalCenter
        radius: 2
        color: Theme.glass(Theme.hardBackground)
    }
    Neu {
        visible: Config.shaped
        x: root.knob / 2 - 4
        width: root.travel + 8
        height: root.trackHeight
        anchors.verticalCenter: parent.verticalCenter
        sunk: true
        depth: Theme.depthSmall
        radius: Config.brutal ? 0 : 4
    }

    // The filled part.
    Rectangle {
        visible: root.shown > 0
        x: Config.shaped ? root.knob / 2 - 4 : root.knob / 2
        width: Math.max(Config.brutal ? 0 : height, root.shown * root.travel + (Config.shaped ? 4 : 0))
        height: root.trackHeight
        anchors.verticalCenter: parent.verticalCenter
        radius: Config.brutal ? 0 : height / 2
        color: Config.brutal ? Theme.pop(root.tint) : Theme.wash(root.tint, 0.75)
        border.width: Config.brutal ? Theme.inkWidth - 1 : 0
        border.color: Theme.ink
    }

    // The knob.
    Item {
        x: root.shown * root.travel
        width: root.knob
        height: root.knob
        anchors.verticalCenter: parent.verticalCenter

        Rectangle {
            visible: !Config.shaped
            anchors.fill: parent
            radius: width / 2
            color: drag.pressed || hover.hovered ? Theme.foreground : Theme.dim
        }
        Neu {
            visible: Config.shaped
            anchors.fill: parent
            depth: Theme.depthSmall
            radius: Config.brutal ? 0 : width / 2
            // Held, a neubrutal knob sits down into its shadow.
            sunk: Config.brutal && drag.pressed
            lit: Config.brutal
            tint: root.tint
        }
    }

    HoverHandler {
        id: hover
        enabled: root.active
        cursorShape: Qt.PointingHandCursor
    }
    MouseArea {
        id: drag
        anchors.fill: parent
        enabled: root.active
        preventStealing: true
        onPressed: mouse => {
            root.held = root.at(mouse.x);
            root.moved(root.held);
        }
        onPositionChanged: mouse => {
            if (!pressed)
                return;
            root.held = root.at(mouse.x);
            root.moved(root.held);
        }
        onWheel: wheel => {
            if (wheel.angleDelta.y === 0) {
                wheel.accepted = false;
                return;
            }
            const step = wheel.angleDelta.y > 0 ? 0.01 : -0.01;
            root.moved(Math.max(0, Math.min(1, root.value + step)));
        }
    }
}
