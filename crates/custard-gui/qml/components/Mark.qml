import QtQuick

// A button's icon, drawn rather than typed. For a character the app's font
// does not have, Qt goes through the fonts installed until one does, and where
// there are many that holds the page up for a tenth of a second or more.
Item {
    id: mark

    // duplicate, close, up or down.
    property string kind: ""
    property color color: "black"
    // What it stands on: the front sheet of `duplicate` covers the back one.
    property color ground: "transparent"

    implicitWidth: 12
    implicitHeight: 12

    // Two sheets, one over the other.
    Rectangle {
        visible: mark.kind === "duplicate"
        x: 3.5
        width: 8.5
        height: 8.5
        radius: 1.5
        color: "transparent"
        border.width: 1.2
        border.color: mark.color
    }
    Rectangle {
        visible: mark.kind === "duplicate"
        y: 3.5
        width: 8.5
        height: 8.5
        radius: 1.5
        color: mark.ground
        border.width: 1.2
        border.color: mark.color
    }

    Repeater {
        model: mark.kind === "close" ? [45, -45] : []

        Rectangle {
            required property real modelData
            anchors.centerIn: parent
            width: 13
            height: 1.6
            radius: 0.8
            antialiasing: true
            rotation: modelData
            color: mark.color
        }
    }

    // An arrow: the shaft, and the two halves of its head.
    Item {
        anchors.fill: parent
        visible: mark.kind === "up" || mark.kind === "down"
        rotation: mark.kind === "down" ? 180 : 0

        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 1
            width: 1.6
            height: 10
            radius: 0.8
            antialiasing: true
            color: mark.color
        }
        Repeater {
            model: mark.kind === "up" || mark.kind === "down" ? [45, -45] : []

            Rectangle {
                required property real modelData
                x: 6 - width / 2 + (modelData > 0 ? 1.8 : -1.8)
                y: 2.2
                width: 6
                height: 1.6
                radius: 0.8
                antialiasing: true
                rotation: modelData
                color: mark.color
            }
        }
    }
}
