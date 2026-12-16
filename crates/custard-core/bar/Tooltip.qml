import QtQuick
import Quickshell

// Hover tooltip shown under a bar item. It opens in its own popup surface,
// so it never pushes or covers anything in the bar itself.
PopupWindow {
    id: tip

    required property Item target
    property bool hovered: false
    property string text: ""
    property bool rich: false

    anchor.item: target
    anchor.rect.x: 0
    anchor.rect.y: Config.bottom ? 0 : target.height
    anchor.rect.width: target.width
    anchor.rect.height: 0
    anchor.edges: Config.bottom ? Edges.Top : Edges.Bottom
    anchor.gravity: Config.bottom ? Edges.Top : Edges.Bottom

    visible: closer.shown
    Closing {
        id: closer
        open: tip.shown && tip.text !== ""
    }
    // What it says, kept as it closes.
    property string said: ""
    onTextChanged: if (tip.text !== "") tip.said = tip.text
    Component.onCompleted: tip.said = tip.text
    color: "transparent"
    // Blur behind the card alone, not its shadow, where the bar's rule
    // blurs its popups (blur_popups).
    BlurArea {
        window: tip
        on: Config.blur && !tip.dismissed
        item: card
        radius: Config.brutal ? Theme.specBrutalRadius : Config.shaped ? 4 : 2
    }
    // Room around the card for its shadow, in the bar's style.
    readonly property int room: Config.shaped ? Theme.floatReach(Theme.depthSmall) + 1 : 8
    implicitWidth: card.width + 2 * room
    implicitHeight: card.height + 2 * room

    property bool shown: false
    onHoveredChanged: {
        if (hovered) {
            away.stop();
            if (!dismissed) delay.restart();
        } else {
            delay.stop();
            shown = false;
            if (dismissed) away.restart();
        }
    }
    Timer { id: delay; interval: 400; onTriggered: tip.shown = true }

    // Off at once, for a click that opens something here. Hyprland fades a
    // closed popup from a picture of it, over every other popup: one closed
    // as usual came back over the menu that had just opened. So it is empty
    // by the time it closes.
    //
    // It stays off until the pointer has been away a moment: a menu taking
    // the pointer makes it leave and come back.
    property bool dismissed: false
    function dismiss() {
        delay.stop();
        shown = false;
        dismissed = true;
        if (!hovered) away.restart();
    }
    Timer { id: away; interval: 300; onTriggered: tip.dismissed = false }

    Rectangle {
        visible: !Config.shaped && !tip.dismissed
        anchors.fill: card
        anchors.margins: -1
        radius: 3
        color: "transparent"
        opacity: closer.cast
        border.width: 1
        border.color: Qt.rgba(Theme.shadow.r, Theme.shadow.g, Theme.shadow.b, 0.6)
    }
    Neu {
        floating: true
        cast: closer.cast
        visible: Config.shaped && !tip.dismissed
        anchors.fill: card
        depth: Theme.depthSmall
        radius: 4
        fill: Theme.popupFace
    }
    Rectangle {
        id: card
        visible: !tip.dismissed
        x: tip.room; y: tip.room
        width: label.implicitWidth + 8
        height: label.implicitHeight + 8
        radius: 2
        color: Config.shaped ? "transparent" : Theme.background
        Text {
            id: label
            anchors.centerIn: parent
            text: tip.said
            textFormat: tip.rich ? Text.RichText : Text.PlainText
            color: Theme.foreground
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
    }
}
