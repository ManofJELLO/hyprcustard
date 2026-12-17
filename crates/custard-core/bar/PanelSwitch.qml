import QtQuick

// On or off, in one of the bar's panels: a knob in a track, in the bar's
// style. The knob moves only when clicked.
Item {
    id: tog
    property var panel: null
    property bool on: false
    property bool active: true
    signal flipped()

    width: Math.round(Theme.fontSize * 2.6)
    height: Math.round(Theme.fontSize * 1.4)
    opacity: tog.active ? 1 : 0.45

    Rectangle {
        visible: !Config.shaped
        anchors.fill: parent
        radius: height / 2
        color: tog.on ? Theme.wash(Theme.aqua, 0.55) : Theme.glass(Theme.hardBackground)
        border.width: 1
        border.color: Theme.wash(Theme.dim, 0.4)
    }
    Neu {
        visible: Config.shaped
        anchors.fill: parent
        sunk: true
        depth: Theme.depthSmall
        radius: Config.brutal ? 0 : height / 2
        lit: tog.on
        tint: Theme.aqua
    }
    // On, plainly: the track filled in the accent.
    Rectangle {
        visible: Config.shaped && tog.on
        anchors { fill: parent; margins: Config.brutal ? 2 : 3 }
        radius: Config.brutal ? 0 : height / 2
        color: Config.brutal ? Theme.pop(Theme.aqua) : Theme.wash(Theme.aqua, 0.5)
    }
    Item {
        id: knob
        width: tog.height - 6
        height: width
        anchors.verticalCenter: parent.verticalCenter
        x: tog.on ? tog.width - width - 3 : 3
        Rectangle {
            visible: !Config.shaped
            anchors.fill: parent
            radius: width / 2
            color: tog.on ? Theme.aqua : Theme.dim
        }
        Neu {
            visible: Config.shaped
            anchors.fill: parent
            depth: Theme.depthSmall
            radius: Config.brutal ? 0 : width / 2
            lit: Config.brutal && tog.on
        }
    }
    HoverHandler { enabled: tog.active; cursorShape: Qt.PointingHandCursor }
    TapHandler {
        enabled: tog.active
        onTapped: tog.flipped()
    }
}
