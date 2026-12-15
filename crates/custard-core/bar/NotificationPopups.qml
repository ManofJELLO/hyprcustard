import QtQuick
import Quickshell
import Quickshell.Services.Notifications
import Quickshell.Wayland

// The popups, in the corner the Bar page names, on the screen that was
// focused when the first came in. Each has its place in the stack (see
// NotificationCenter): the stack grows away from the corner, and a place
// left empty stays empty until a new popup takes it or every popup after it
// has gone.
//
// Click a popup for what its app does by default; its buttons for the
// rest; the cross, or a right click, to take it down. A popup taken down by
// a right click or by its time stays in the list; the cross dismisses it.
PanelWindow {
    id: root

    required property var center

    readonly property bool top: !Config.notifyPosition.startsWith("bottom")
    readonly property bool left: Config.notifyPosition.endsWith("left")
    readonly property bool right: Config.notifyPosition.endsWith("right")
    // Room around each card for its shadow.
    readonly property int pad: Theme.panelRoom
    readonly property int slot: center.cardHeight + 2 * pad + 4

    visible: closer.shown
    // How many places there are; the last popups keep theirs as they go.
    property int places: 0
    Component.onCompleted: root.places = root.center.stack.length
    Closing {
        id: closer
        open: root.center.stack.length > 0
        onGone: root.places = 0
    }
    Connections {
        target: root.center
        function onStackChanged() {
            if (root.center.stack.length > 0)
                root.places = root.center.stack.length;
        }
    }
    screen: center.popupScreen
    color: "transparent"
    implicitWidth: Config.notifyWidth + 2 * pad
    implicitHeight: Math.max(1, places * slot)
    exclusionMode: ExclusionMode.Normal
    anchors {
        top: root.top
        bottom: !root.top
        left: root.left
        right: root.right
    }
    margins {
        top: Config.menuMargin
        bottom: Config.menuMargin
        left: Config.menuMargin
        right: Config.menuMargin
    }
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "notifications"
    // Blur behind the cards alone, not their shadows.
    BlurArea {
        window: root
        on: Config.notifyBlur
        regions: {
            const out = [];
            for (let i = 0; i < cards.count; i++) {
                const it = cards.itemAt(i);
                if (it && it.visible)
                    out.push(it.blurArea);
            }
            return out;
        }
    }
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None

    HoverHandler {
        onHoveredChanged: root.center.hovered = hovered
    }

    Repeater {
        id: cards
        model: root.places
        delegate: Item {
            id: place
            required property int index
            readonly property Region blurArea: Region {
                item: placeCard.cardItem
                radius: placeCard.cardRadius
            }
            readonly property var held: root.center.stack[index] ?? null
            readonly property var n: held ? held.n : null

            // What the card says, kept when the last popups go so they fade
            // as they were; a place left empty among others is cleared.
            readonly property var live: n ? {
                app: n.appName,
                summary: n.summary,
                body: n.body,
                icon: n.appIcon,
                image: n.image,
                critical: n.urgency === NotificationUrgency.Critical,
                actions: n.actions.filter(a => a.identifier !== "default").map(a => a.text),
                time: root.center.times[n.id] ?? 0
            } : null
            property var said: null
            function keep() {
                if (place.live)
                    place.said = place.live;
                else if (root.center.stack.length > 0)
                    place.said = null;
            }
            onLiveChanged: place.keep()
            Component.onCompleted: place.keep()

            visible: said !== null
            width: root.width
            height: root.slot
            // From the corner outward.
            y: root.top ? index * root.slot : root.height - (index + 1) * root.slot

            Connections {
                target: place.n
                function onClosed() { root.center.hide(place.n); }
            }

            Panel {
                id: placeCard
                anchors { fill: parent; bottomMargin: 4 }
                closing: closer

                // A critical one's edge.
                Rectangle {
                    visible: place.said !== null && place.said.critical
                    anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
                    width: 3
                    color: Theme.red
                }

                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.LeftButton | Qt.RightButton
                    cursorShape: Qt.PointingHandCursor
                    onClicked: mouse => {
                        const n = place.n;
                        if (!n)
                            return;
                        if (mouse.button === Qt.RightButton) {
                            root.center.hide(n);
                            return;
                        }
                        const fallback = n.actions.find(a => a.identifier === "default");
                        if (fallback)
                            fallback.invoke();
                        else
                            root.center.hide(n);
                    }
                }

                NotificationBody {
                    anchors { fill: parent; margins: root.center.cardPad }
                    lines: 3
                    hovered: cardHover.hovered
                    entry: place.said ?? ({})
                    onDismissed: root.center.dismiss(place.n)
                    onInvoked: index => {
                        const a = place.n.actions.filter(a => a.identifier !== "default")[index];
                        if (a)
                            a.invoke();
                    }
                    onLinkOpened: link => Qt.openUrlExternally(link)
                }

                HoverHandler { id: cardHover }
            }
        }
    }
}
