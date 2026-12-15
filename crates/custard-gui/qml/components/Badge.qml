import QtQuick
import dev.hyprcustard.gui

// A small tinted label: a tag name, a warning, a state. In neubrutalism a
// sticker: the tint at full strength, black text, outlined in the ink over
// a small hard shadow. A muted one stays gray there: at full strength the
// gray would turn into a color, and say something it does not mean.
Rectangle {
    id: badge

    property string text: ""
    property color tint: Theme.accent
    property bool solid: false

    implicitWidth: label.implicitWidth + 14
    implicitHeight: 20
    radius: Theme.brutal ? 0 : height / 2
    color: Theme.brutal ? (Qt.colorEqual(badge.tint, Theme.muted) ? Theme.muted : Theme.pop(badge.tint))
         : badge.solid ? badge.tint : Theme.wash(badge.tint, Theme.dark ? 0.14 : 0.16)
    border.width: Theme.brutal ? Theme.inkWidth - 1 : 0
    border.color: Theme.ink

    // The sticker's shadow, under it.
    Rectangle {
        visible: Theme.brutal
        z: -1
        x: Theme.depthSmall
        y: Theme.depthSmall
        width: badge.width
        height: badge.height
        color: Theme.ink
    }

    Text {
        id: label
        anchors.centerIn: parent
        text: badge.text
        color: Theme.brutal ? Theme.ink : badge.solid ? Theme.onAccent : badge.tint
        font.pixelSize: Theme.fontSizeSmall
        font.weight: Theme.brutal ? Font.Bold : Font.DemiBold
    }
}
