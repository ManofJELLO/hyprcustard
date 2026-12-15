import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Services.Notifications
import Quickshell.Wayland

// What has come in, newest first, opened from the bar's bell or with
// `qs ipc -p <this folder> call notifications toggle`, in the popups'
// corner. Its list is what was there when it opened, so nothing is pushed
// down while it is open: a new one is counted in the row under the title,
// which is always there, and shows when that row is clicked. A dismissed
// one stays in its place, dimmed, until the list opens again, so the one
// under it does not slide up under the pointer. The list scrolls only by
// wheel or drag.
PanelWindow {
    id: root

    required property var center

    property bool open: false
    property double clearedAt: 0
    // [{ n, entry }], newest first.
    property var shown: []
    property int fresh: 0

    readonly property bool top: !Config.notifyPosition.startsWith("bottom")
    readonly property bool left: Config.notifyPosition.endsWith("left")
    readonly property bool right: Config.notifyPosition.endsWith("right")
    // Room for the Panel's shadow, as the Panel leaves it.
    readonly property int pad: Theme.panelRoom
    readonly property int gap: 14
    readonly property int rowHeight: Math.round(Theme.fontSize * 2.2)
    readonly property int maxHeight: screen ? Math.round(screen.height * 0.75) : 600

    function toggle() {
        if (open)
            hide();
        else
            show();
    }

    function show() {
        if (open || Date.now() - clearedAt < 300)
            return;
        root.screen = Config.menuScreen();
        root.take();
        // The list has them now.
        root.center.stack = [];
        open = true;
        keys.forceActiveFocus();
    }

    function hide() {
        open = false;
    }

    function take() {
        root.shown = root.center.history.map(n => ({ n: n, entry: root.entryOf(n) }));
        root.fresh = 0;
        list.contentY = 0;
    }

    function entryOf(n) {
        return {
            app: n.appName,
            summary: n.summary,
            body: n.body,
            icon: n.appIcon,
            image: n.image,
            critical: n.urgency === NotificationUrgency.Critical,
            actions: n.actions.filter(a => a.identifier !== "default").map(a => a.text),
            time: root.center.times[n.id] ?? 0
        };
    }

    Connections {
        target: root.center
        function onArrived() {
            if (root.open)
                root.fresh++;
        }
    }

    visible: closer.shown
    Closing {
        id: closer
        open: root.open
    }
    color: "transparent"
    implicitWidth: Config.notifyWidth + 2 * pad + 2 * gap
    implicitHeight: Math.min(maxHeight, 2 * pad + 2 * gap + 2 * rowHeight + 8 + Math.max(rowHeight, items.implicitHeight))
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
    // Blur behind the card alone, not its shadow.
    BlurArea {
        window: root
        on: Config.notifyBlur
        item: panel.cardItem
        radius: panel.cardRadius
    }
    WlrLayershell.keyboardFocus: open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    HyprlandFocusGrab {
        windows: [root]
        active: root.visible && root.open
        onCleared: {
            root.clearedAt = Date.now();
            root.hide();
        }
    }

    Item {
        id: keys
        focus: true
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Escape) {
                root.hide();
                event.accepted = true;
            }
        }
    }

    // A word that does something when clicked.
    component Link: Text {
        id: link
        signal activated()
        color: linkHover.hovered ? Theme.foreground : Theme.dim
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
        HoverHandler { id: linkHover }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: link.activated()
        }
    }

    Panel {
        id: panel
        anchors.fill: parent
        closing: closer

        Item {
            anchors { fill: parent; margins: root.gap }

            // The title, and what can be done to all of them.
            Item {
                id: head
                width: parent.width
                height: root.rowHeight
                Text {
                    anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                    text: "Notifications"
                    color: Theme.foreground
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize + 2
                    font.bold: true
                }
                Row {
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    spacing: 16
                    Link {
                        text: (Config.glyphs ? String.fromCodePoint(root.center.dnd ? 0xf009b : 0xf009a) + " " : "")
                              + "Do not disturb: " + (root.center.dnd ? "on" : "off")
                        onActivated: root.center.toggleDnd()
                    }
                    Link {
                        text: "Clear all"
                        onActivated: {
                            root.center.clear();
                            root.shown = [];
                            root.fresh = 0;
                        }
                    }
                }
            }

            // Always here, so the list under it never moves.
            Item {
                id: news
                anchors.top: head.bottom
                width: parent.width
                height: root.rowHeight
                Link {
                    anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                    visible: root.fresh > 0
                    text: root.fresh + " new since this opened · Show"
                    onActivated: root.take()
                }
                Text {
                    anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                    visible: root.fresh === 0 && root.center.dnd
                    text: "Popups are held back; critical ones still show."
                    color: Theme.dim
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize - 1
                }
            }

            Rectangle {
                id: rule
                anchors.top: news.bottom
                width: parent.width
                height: 1
                color: Theme.wash(Theme.dim, 0.3)
            }

            Flickable {
                id: list
                anchors { top: rule.bottom; topMargin: 8; left: parent.left; right: parent.right; bottom: parent.bottom }
                contentHeight: items.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Text {
                    visible: root.shown.length === 0
                    width: parent.width
                    topPadding: 8
                    horizontalAlignment: Text.AlignHCenter
                    text: "Nothing here"
                    color: Theme.dim
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize
                }

                Column {
                    id: items
                    width: list.width
                    spacing: 14

                    Repeater {
                        model: root.shown
                        delegate: NotificationBody {
                            id: row
                            required property var modelData
                            width: items.width
                            entry: modelData.entry
                            hovered: rowHover.hovered
                            gone: false

                            Connections {
                                target: row.modelData.n
                                function onClosed() { row.gone = true; }
                            }
                            HoverHandler { id: rowHover }

                            onDismissed: {
                                row.gone = true;
                                if (row.modelData.n)
                                    root.center.dismiss(row.modelData.n);
                            }
                            onInvoked: index => {
                                const n = row.modelData.n;
                                const a = n ? n.actions.filter(a => a.identifier !== "default")[index] : null;
                                if (a)
                                    a.invoke();
                            }
                            onLinkOpened: link => Qt.openUrlExternally(link)
                        }
                    }
                }
            }
        }
    }
}
