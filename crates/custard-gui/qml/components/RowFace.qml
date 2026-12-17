import QtQuick
import dev.hyprcustard.gui

// What is behind a row of a list: nothing, a wash under the pointer, and for
// the chosen one the same shape the sidebar's has, pressed in, or raised in
// acrylic. Its text is readable on that in any color scheme, which it was not
// on the scheme's own selection color. Neubrutalism fills it with the accent:
// take the row's text colors through Theme.onRow.
Item {
    id: face

    property bool chosen: false
    property bool hovered: false

    Rectangle {
        anchors.fill: shape
        visible: face.hovered && !face.chosen
        radius: Theme.radiusSmall
        color: Theme.wash(Theme.accent, 0.07)
    }
    Raised {
        id: shape
        anchors.fill: parent
        anchors.margins: 4
        visible: face.chosen
        sunk: !Theme.raiseChosen && !Theme.brutal
        depth: Theme.raiseChosen || Theme.brutal ? Theme.depthSmall : Theme.depthInset
        radius: Theme.radiusSmall
        fill: Theme.brutal ? Theme.pop(Theme.accent) : (shape.sunk ? Theme.well : Theme.face)
    }
}
