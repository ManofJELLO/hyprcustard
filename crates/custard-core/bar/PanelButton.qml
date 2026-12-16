import QtQuick

// A button in one of the bar's panels, drawn in the bar's style: raised, and
// pressed in under the pointer. `chosen`, it is on: lit, and left pressed.
// Its size is its label's, and nothing about it moves.
Item {
    id: btn
    property var panel: null
    property string label: ""
    property bool chosen: false
    property bool active: true
    // Blank but still taking its room, so nothing beside it moves.
    property bool present: true
    property int slot: 0
    // In a list's row, shorter: it fits inside the row's own shape, with
    // room for its edge and shadow.
    property bool inRow: false
    signal pressed()

    width: Math.max(btnText.implicitWidth + 24, btn.slot)
    height: Math.round((btn.panel?.rowHeight ?? 30) * (btn.inRow ? 0.6 : 0.76))
    opacity: !btn.present ? 0 : btn.active ? 1 : 0.45

    Rectangle {
        visible: !Config.shaped
        anchors.fill: parent
        radius: 2
        color: btn.chosen ? Theme.glass(Theme.selection)
             : btnHover.hovered ? Qt.rgba(Theme.selection.r, Theme.selection.g, Theme.selection.b,
                                          Config.opacity * 0.6)
             : Theme.glass(Theme.hardBackground)
    }
    Neu {
        visible: Config.shaped
        anchors.fill: parent
        sunk: (btn.chosen || btnHover.hovered) !== Theme.raiseChosen
        depth: Theme.depthSmall
        radius: 6
        lit: btn.chosen
    }
    Text {
        id: btnText
        anchors.centerIn: parent
        text: btn.label
        color: btn.chosen && Config.brutal ? Theme.ink
             : btn.chosen && Config.shaped ? Theme.aqua : Theme.foreground
        font.family: Theme.font
        font.pixelSize: Theme.fontSize - 1
    }
    HoverHandler {
        id: btnHover
        enabled: btn.present && btn.active
        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        enabled: btn.present && btn.active
        // Takes the click for itself: by default the row under the
        // button is clicked too, and Forget would join the network.
        gesturePolicy: TapHandler.ReleaseWithinBounds
        onTapped: btn.pressed()
    }
}
