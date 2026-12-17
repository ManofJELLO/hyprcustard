import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Services.Notifications
import Quickshell.Wayland

// The machine's readings (StatTiles), the brightness, night light and power
// profile (Controls), the hotkeys (Hotkeys), folded away until they are
// asked for, and what has come in, newest first. Opened from the bar's
// notification mark or with `qs ipc -p <this folder> call notifications
// toggle`, in the popups' corner; `... call system toggle` opens it with the
// hotkeys unfolded. They are under the settings, or, in a panel at the
// bottom of the screen, at the panel's foot: there the row that unfolds them
// stays under the pointer, as the panel grows away from the screen's edge.
//
// The list of what has come in is what was there when it opened, so nothing is pushed
// down while it is open: a new one is counted in the row under the title,
// which is always there, and shows when that row is clicked. A dismissed
// one stays in its place, dimmed, until the list opens again, so the one
// under it does not slide up under the pointer. The list scrolls only by
// wheel or drag. Print jobs come first in it, the same way: the ones there
// were when it opened, each in its place until it opens again.
PanelWindow {
    id: root

    required property var center
    readonly property bool keysShown: hotkeys.unfolded

    property bool open: false
    property double clearedAt: 0
    // [{ n, entry }], newest first.
    property var shown: []
    // The print jobs, as they were then.
    property var prints: []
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
        root.openWith(false);
    }

    function showKeys() {
        if (!open)
            root.openWith(true);
        else if (!hotkeys.unfolded)
            hotkeys.fold(false);
    }

    function openWith(keysToo) {
        if (open || Date.now() - clearedAt < 300)
            return;
        root.screen = Config.menuScreen();
        tiles.take();
        controls.take();
        hotkeys.fold(!keysToo);
        root.take();
        // The list has them now.
        root.center.stack = [];
        open = true;
        keys.forceActiveFocus();
    }

    function hide() {
        open = false;
    }

    // A thin line between two sections, with the room around it.
    readonly property int between: 17
    // Where what is under the readings starts, and under the controls.
    readonly property int underTiles: tiles.height + root.between
    readonly property int under: root.underTiles + (controls.height > 0 ? controls.height + root.between : 0)
    // The panel but for the hotkeys' list and the notifications.
    readonly property int fixedHeight: 2 * root.pad + 2 * root.gap + root.under + root.rowHeight + root.between
    readonly property int notesHead: 2 * root.rowHeight + 9
    readonly property real notesHeight: !root.center.on ? off.height
        : root.notesHead + Math.max(root.rowHeight, items.implicitHeight)
    // What the notifications keep when the hotkeys want the room: the first.
    readonly property real notesLeast: !root.center.on ? off.height
        : root.notesHead + Math.min(Math.max(root.rowHeight, items.implicitHeight), Math.round(Theme.fontSize * 8))
    // Where the notifications start and end inside the panel.
    readonly property real notesTop: root.top ? root.under + hotkeys.height + root.between : root.under

    function take() {
        root.shown = root.center.history.map(n => ({ n: n, entry: root.entryOf(n) }));
        root.prints = Printing.going;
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

    Connections {
        target: Printing
        function onStarted() {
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
    implicitHeight: Math.min(maxHeight, root.fixedHeight + hotkeys.listHeight + root.notesHeight)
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
            const rows = event.key === Qt.Key_Down ? 1 : event.key === Qt.Key_Up ? -1 : 0;
            const pages = event.key === Qt.Key_PageDown ? 1 : event.key === Qt.Key_PageUp ? -1 : 0;
            if (event.key === Qt.Key_Escape)
                root.hide();
            else if (hotkeys.unfolded && (rows !== 0 || pages !== 0))
                hotkeys.scroll(rows, pages);
            else
                return;
            event.accepted = true;
        }
    }

    // A document on its way to a printer, as tall whatever is said of it.
    component PrintRow: Item {
        id: sheet
        // The job as it was when the list opened.
        required property var job
        readonly property var now: Printing.job(sheet.job.id) ?? sheet.job
        readonly property int iconSize: 40
        property bool canceling: false

        height: Math.round(Theme.fontSize * 1.35) + 2 * Math.round(Theme.fontSize * 1.45) + 4

        Text {
            y: 2
            width: sheet.iconSize
            height: sheet.iconSize
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: Config.glyphs ? String.fromCodePoint(0xf042a) : "P"
            color: sheet.now.trouble ? Theme.red : Theme.dim
            opacity: sheet.now.over ? 0.45 : 1
            font.family: Theme.font
            font.pixelSize: Math.round(sheet.iconSize * 0.55)
        }
        Column {
            anchors {
                left: parent.left
                leftMargin: sheet.iconSize + 12
                right: cancel.left
                rightMargin: 12
            }
            spacing: 2
            opacity: sheet.now.over ? 0.45 : 1
            Text {
                width: parent.width
                height: Math.round(Theme.fontSize * 1.35)
                verticalAlignment: Text.AlignVCenter
                text: "Printing" + (sheet.now.printer !== "" ? " \u00b7 " + sheet.now.printer : "")
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: Theme.dim
                font.family: Theme.font
                font.pixelSize: Theme.fontSize - 1
            }
            Text {
                width: parent.width
                height: Math.round(Theme.fontSize * 1.45)
                verticalAlignment: Text.AlignVCenter
                text: sheet.now.name
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: Theme.foreground
                font.family: Theme.font
                font.pixelSize: Theme.fontSize + 1
                font.bold: true
            }
            Text {
                width: parent.width
                height: Math.round(Theme.fontSize * 1.45)
                verticalAlignment: Text.AlignVCenter
                text: sheet.canceling && !sheet.now.over ? "Canceling" : sheet.now.status
                elide: Text.ElideRight
                color: sheet.now.trouble ? Theme.red : Theme.foreground
                font.family: Theme.font
                font.pixelSize: Theme.fontSize
            }
        }
        // Its place is kept once there is nothing left to cancel.
        PanelButton {
            id: cancel
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            panel: root
            label: "Cancel"
            present: !sheet.now.over
            active: !sheet.canceling
            onPressed: {
                sheet.canceling = true;
                Printing.cancel(sheet.job.id);
            }
        }
    }

    Panel {
        id: panel
        anchors.fill: parent
        closing: closer

        Item {
            anchors { fill: parent; margins: root.gap }

            StatTiles {
                id: tiles
                width: parent.width
                live: root.open
            }
            Rectangle {
                y: tiles.height + 8
                width: parent.width
                height: 1
                color: Theme.wash(Theme.dim, 0.3)
            }
            Controls {
                id: controls
                y: root.underTiles
                width: parent.width
                panel: root
                live: root.open
            }
            Rectangle {
                visible: controls.height > 0
                y: root.underTiles + controls.height + 8
                width: parent.width
                height: 1
                color: Theme.wash(Theme.dim, 0.3)
            }
            Hotkeys {
                id: hotkeys
                y: root.top ? root.under : parent.height - height
                width: parent.width
                panel: root
                live: root.open
                up: !root.top
                room: Math.max(4 * root.rowHeight, root.maxHeight - root.fixedHeight - root.notesLeast)
            }
            Rectangle {
                y: root.top ? hotkeys.y + hotkeys.height + 8 : hotkeys.y - 9
                width: parent.width
                height: 1
                color: Theme.wash(Theme.dim, 0.3)
            }

            Text {
                id: off
                visible: !root.center.on
                y: root.notesTop
                width: parent.width
                topPadding: 6
                bottomPadding: 6
                wrapMode: Text.WordWrap
                text: "The bar does not show notifications. hyprcustard's Notifications page can turn them on."
                color: Theme.dim
                font.family: Theme.font
                font.pixelSize: Theme.fontSize
            }

            // The title, and what can be done to all of them.
            Item {
                id: head
                visible: root.center.on
                y: root.notesTop
                width: parent.width
                height: root.rowHeight
                Text {
                    anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                    // Left out where the panel is too narrow for it beside the buttons.
                    visible: implicitWidth + 10 <= head.width - headButtons.width
                    text: "Notifications"
                    color: Theme.foreground
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize + 2
                    font.bold: true
                }
                Row {
                    id: headButtons
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    spacing: Theme.controlGap
                    // Lit while it is on; its words stay, so it keeps its size.
                    PanelButton {
                        panel: root
                        label: (Config.glyphs ? String.fromCodePoint(0xf009b) + "  " : "") + "Do not disturb"
                        chosen: root.center.dnd
                        onPressed: root.center.toggleDnd()
                    }
                    PanelButton {
                        panel: root
                        label: "Clear all"
                        active: root.shown.length > 0
                        onPressed: {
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
                visible: root.center.on
                anchors.top: head.bottom
                width: parent.width
                height: root.rowHeight
                Text {
                    anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                    visible: root.fresh > 0
                    text: root.fresh + " new since this opened"
                    color: Theme.dim
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize
                }
                PanelButton {
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    panel: root
                    label: "Show"
                    visible: root.fresh > 0
                    onPressed: root.take()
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
                visible: root.center.on
                anchors.top: news.bottom
                width: parent.width
                height: 1
                color: Theme.wash(Theme.dim, 0.3)
            }

            Flickable {
                id: list
                visible: root.center.on
                anchors {
                    top: rule.bottom
                    topMargin: 8
                    left: parent.left
                    right: parent.right
                    bottom: parent.bottom
                    bottomMargin: root.top ? 0 : hotkeys.height + root.between
                }
                contentHeight: items.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Text {
                    visible: root.shown.length === 0 && root.prints.length === 0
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
                        model: root.prints
                        delegate: PrintRow {
                            required property var modelData
                            job: modelData
                            width: items.width
                        }
                    }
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
