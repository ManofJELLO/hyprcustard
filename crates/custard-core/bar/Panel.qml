import QtQuick

// The launcher's and power menu's card, in the bar's style: flat with a thin
// shadow, or raised (neumorphic). It leaves room around the card for its
// shadow. Children go inside the card.
Item {
    id: panel

    // Room around the card for its shadow.
    readonly property int pad: Theme.panelRoom
    default property alias content: inner.data
    // What Hyprland is asked to blur behind the window: the card, and not
    // its shadow (Config.blur).
    readonly property Item cardItem: card
    // The window's Closing: the shadow goes first, and the card takes no
    // more clicks.
    property var closing: null
    readonly property real cast: panel.closing ? panel.closing.cast : 1
    readonly property int cardRadius: Config.brutal ? Theme.specBrutalRadius : Config.shaped ? 10 : 2

    Item {
        id: card
        anchors { fill: parent; margins: panel.pad }

        Repeater {
            model: Config.shaped ? [] : [0.55, 0.3, 0.14, 0.05]
            delegate: Rectangle {
                required property real modelData
                required property int index
                anchors.fill: parent
                anchors.margins: -(index + 1)
                radius: 2 + index + 1
                color: "transparent"
                opacity: panel.cast
                border.width: 1
                border.color: Qt.rgba(Theme.shadow.r, Theme.shadow.g, Theme.shadow.b, modelData)
            }
        }

        Rectangle {
            visible: !Config.shaped
            anchors.fill: parent
            radius: 2
            color: Theme.background
        }

        Neu {
            floating: true
            cast: panel.cast
            visible: Config.shaped
            anchors.fill: parent
            depth: Theme.depthPopup
            radius: 10
        }

        Item {
            id: inner
            anchors.fill: parent
        }

        MouseArea {
            anchors.fill: parent
            enabled: !!panel.closing && panel.closing.closing
            acceptedButtons: Qt.AllButtons
            onWheel: wheel => wheel.accepted = true
        }
    }
}
