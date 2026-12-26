import QtQuick

// One device in a list to choose from, in the sound panel: the chosen one is
// lit in the bar's style, and one that has gone stays in its place, dimmed.
Item {
    id: choice

    property var panel: null
    property string label: ""
    // Said after the label, quieter.
    property string note: ""
    property bool chosen: false
    property bool gone: false
    signal picked()

    width: parent ? parent.width : 0
    height: choice.panel?.rowHeight ?? 0
    opacity: choice.gone ? 0.45 : 1

    Item {
        anchors { fill: parent; topMargin: 3; bottomMargin: 3 }
        Rectangle {
            visible: !Config.shaped && (choice.chosen || hover.hovered)
            anchors.fill: parent
            radius: 2
            color: choice.chosen ? Theme.glass(Theme.selection)
                                 : Qt.rgba(Theme.selection.r, Theme.selection.g, Theme.selection.b,
                                           Config.opacity * 0.6)
        }
        Rectangle {
            visible: choice.chosen && !Config.shaped
            anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
            width: 3
            color: Theme.aqua
        }
        Neu {
            visible: Config.shaped && (choice.chosen || hover.hovered)
            anchors.fill: parent
            sunk: (choice.chosen || hover.hovered) !== Theme.raiseChosen
            depth: Theme.depthSmall
            radius: 6
            lit: choice.chosen
        }
        Text {
            id: name
            readonly property real room: parent.width - 24
            anchors { left: parent.left; leftMargin: 12; verticalCenter: parent.verticalCenter }
            width: Math.min(Math.ceil(implicitWidth), name.room)
            text: choice.label + (choice.gone ? " (gone)" : "")
            elide: Text.ElideRight
            color: choice.chosen && Config.brutal ? Theme.ink
                 : choice.chosen && Config.shaped ? Theme.aqua : Theme.foreground
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
        Text {
            visible: choice.note !== ""
            anchors {
                left: name.right
                leftMargin: 8
                right: parent.right
                rightMargin: 12
                verticalCenter: parent.verticalCenter
            }
            text: choice.note
            elide: Text.ElideRight
            color: choice.chosen && Config.brutal ? Theme.ink : Theme.dim
            font.family: Theme.font
            font.pixelSize: Theme.fontSize - 1
        }
        HoverHandler {
            id: hover
            enabled: !choice.gone
            cursorShape: Qt.PointingHandCursor
        }
        TapHandler {
            enabled: !choice.gone
            onTapped: choice.picked()
        }
    }
}
