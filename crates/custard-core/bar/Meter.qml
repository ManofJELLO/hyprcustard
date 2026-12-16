import QtQuick

// How full something is, in the bar's style: SoundSlider's track without
// its knob. It only shows; nothing about it can be clicked.
Item {
    id: root

    // 0 to 1.
    property real value: 0
    property color tint: Theme.aqua
    readonly property real shown: Math.max(0, Math.min(1, root.value))

    implicitHeight: Config.shaped ? 8 : 4

    Rectangle {
        visible: !Config.shaped
        anchors.fill: parent
        radius: 2
        color: Theme.glass(Theme.hardBackground)
    }
    Neu {
        visible: Config.shaped
        anchors.fill: parent
        sunk: true
        depth: Theme.depthSmall
        radius: Config.brutal ? 0 : height / 2
    }
    Rectangle {
        visible: root.shown > 0
        width: Math.max(Config.brutal ? 0 : height, root.shown * parent.width)
        height: parent.height
        radius: Config.brutal ? 0 : height / 2
        color: Config.brutal ? Theme.pop(root.tint) : Theme.wash(root.tint, 0.75)
        border.width: Config.brutal ? Theme.inkWidth - 1 : 0
        border.color: Theme.ink
    }
}
