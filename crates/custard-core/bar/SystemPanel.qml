import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Wayland

// The bar's system panel, in the bar's style: the machine's readings, and
// under them what every hotkey of this Hyprland does, as it has them now.
// The system mark opens it under the mark, and so does `qs ipc -p <this
// folder> call system toggle`.
//
// The hotkeys are read by the app's own small program (custard-watch
// --hotkeys), from the running Hyprland rather than from its config's text:
// when the bar starts, when Hyprland reads its config again, and when the
// panel opens.
//
// Nothing moves under the pointer. The readings keep their places and only
// their numbers change; the hotkeys are the ones known when it opened, and
// where they have changed since, a word at their title shows the new ones
// when clicked. The window keeps the height it opened with, and the list
// scrolls only by wheel or drag.
PanelWindow {
    id: root

    property bool open: false
    property double clearedAt: 0
    // The middle of the system mark on its screen, or -1: the right side.
    property real atX: -1

    // What was last read, and what the panel opened with.
    property string latest: "[]"
    property string taken: "[]"
    property bool tried: false
    // [{ name, keys: [{ keys: ["Super", "E"], label }] }]
    property var groups: []
    property var stats: []
    readonly property bool changed: root.open && root.taken !== root.latest

    Process {
        id: reader
        command: [Config.watcher, "--hotkeys"]
        stdout: StdioCollector {
            onStreamFinished: {
                root.tried = true;
                if (text.trim() !== "")
                    root.latest = text.trim();
            }
        }
    }
    function read() {
        if (Config.watcher !== "" && !reader.running)
            reader.running = true;
    }
    Component.onCompleted: root.read()
    // The bar's settings, which say where the reader is, come a moment after.
    Connections {
        target: Config
        function onWatcherChanged() { root.read(); }
    }
    // Opened before the first answer: there is nothing in the list yet to
    // move, so it fills in.
    onLatestChanged: if (root.open && root.groups.length === 0) root.take()
    // Hyprland's config was read again, which can come in bursts.
    Connections {
        target: Hyprland
        function onRawEvent(event) {
            if (event.name === "configreloaded")
                soon.restart();
        }
    }
    Timer {
        id: soon
        interval: 400
        onTriggered: root.read()
    }

    Need { stat: "cpu"; on: root.open }
    Need { stat: "memory"; on: root.open }
    Need { stat: "cpu_temp"; on: root.open }
    Need { stat: "gpu_temp"; on: root.open }

    readonly property int pad: Theme.panelRoom
    readonly property int gap: 14
    readonly property int rowHeight: Math.round(Theme.fontSize * 2.3)
    readonly property int labelHeight: Math.round(Theme.fontSize * 2.3)
    readonly property int tileHeight: Math.round(Theme.fontSize * 5.2)
    readonly property int tileGap: 18
    readonly property int sectionGap: 8
    readonly property int innerWidth: Math.round(Theme.fontSize * 38)
    readonly property int maxHeight: screen ? Math.round(screen.height * 0.8) : 700
    // Set when it opens, from what it opened with.
    property int frozenHeight: 200

    readonly property int headHeight: Math.ceil(root.stats.length / 2) * root.tileHeight + 1 + root.sectionGap
        + root.rowHeight

    function listHeight() {
        if (root.groups.length === 0)
            return root.rowHeight;
        return root.groups.reduce((h, g) => h + root.labelHeight + g.keys.length * root.rowHeight, 0);
    }

    function take() {
        root.taken = root.latest;
        try {
            root.groups = JSON.parse(root.taken);
        } catch (e) {
            root.groups = [];
        }
        list.contentY = 0;
    }

    function toggleAt(screen, x) {
        if (open)
            hide();
        else
            showAt(screen, x);
    }

    function showAt(screen, x) {
        if (open || Date.now() - clearedAt < 300)
            return;
        root.screen = screen ?? Config.menuScreen();
        root.atX = x;
        root.stats = ["cpu", "memory", "cpu_temp", "gpu_temp"].filter(s => Stats.there(s));
        root.take();
        const wants = 2 * root.pad + 2 * root.gap + root.headHeight + root.listHeight();
        root.frozenHeight = root.tried || Config.watcher === "" ? Math.min(root.maxHeight, wants) : root.maxHeight;
        open = true;
        root.read();
        keys.forceActiveFocus();
    }

    function hide() {
        open = false;
    }

    visible: closer.shown
    Closing {
        id: closer
        open: root.open
    }
    color: "transparent"
    implicitWidth: 2 * pad + 2 * gap + innerWidth
    implicitHeight: frozenHeight
    // Kept out of the bar's space, so it opens under (or over) the bar.
    exclusionMode: ExclusionMode.Normal
    anchors {
        top: !Config.bottom
        bottom: Config.bottom
        left: true
    }
    margins {
        left: {
            const w = root.implicitWidth;
            const sw = root.screen ? root.screen.width : 1920;
            const room = Config.menuMargin;
            if (root.atX < 0)
                return Math.max(0, sw - w - room);
            return Math.max(room, Math.min(sw - w - room, Math.round(root.atX - w / 2)));
        }
    }
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "quickshell"
    // Blur behind the card alone, not its shadow.
    BlurArea {
        window: root
        on: Config.blur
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
            const page = list.height - root.rowHeight;
            const by = event.key === Qt.Key_Down ? root.rowHeight : event.key === Qt.Key_Up ? -root.rowHeight
                     : event.key === Qt.Key_PageDown ? page : event.key === Qt.Key_PageUp ? -page : 0;
            if (event.key === Qt.Key_Escape)
                root.hide();
            else if (by !== 0)
                list.contentY = Math.max(0, Math.min(list.contentHeight - list.height, list.contentY + by));
            else
                return;
            event.accepted = true;
        }
    }

    // A reading: its name and number over a meter, and more about it under.
    component Tile: Item {
        id: tile
        property string stat: ""
        readonly property bool high: Stats.high(tile.stat)

        Text {
            id: tileName
            anchors { left: parent.left; top: parent.top; topMargin: 2 }
            text: Stats.name(tile.stat)
            color: Theme.dim
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
        Text {
            anchors { right: parent.right; baseline: tileName.baseline }
            text: Stats.reading(tile.stat)
            color: tile.high ? Theme.red : Theme.foreground
            font.family: Theme.font
            font.pixelSize: Theme.fontSize + 2
            font.bold: true
        }
        Meter {
            id: meter
            anchors {
                left: parent.left
                right: parent.right
                top: tileName.bottom
                topMargin: Math.round(Theme.fontSize * 0.5)
            }
            value: Stats.level(tile.stat)
            tint: tile.high ? Theme.red : Theme.aqua
        }
        Text {
            anchors {
                left: parent.left
                right: parent.right
                top: meter.bottom
                topMargin: Math.round(Theme.fontSize * 0.3)
            }
            text: Stats.detail(tile.stat)
            elide: Text.ElideRight
            color: Theme.dim
            font.family: Theme.font
            font.pixelSize: Theme.fontSize - 1
        }
    }

    // A key as it is on a keyboard.
    component Cap: Item {
        id: cap
        property string name: ""
        width: Math.max(height, capText.implicitWidth + Math.round(Theme.fontSize * 0.9))
        height: Math.round(Theme.fontSize * 1.65)

        Rectangle {
            visible: !Config.shaped
            anchors.fill: parent
            radius: 2
            color: Theme.glass(Theme.selection)
        }
        Neu {
            visible: Config.shaped
            anchors.fill: parent
            depth: Config.brutal ? 2 : 1
            radius: 4
        }
        Text {
            id: capText
            anchors.centerIn: parent
            text: cap.name
            color: Theme.foreground
            font.family: Theme.font
            font.pixelSize: Theme.fontSize - 1
        }
    }

    Panel {
        id: panel
        anchors.fill: parent
        closing: closer

        Item {
            anchors { fill: parent; margins: root.gap }

            Grid {
                id: tiles
                width: parent.width
                columns: 2
                columnSpacing: root.tileGap
                Repeater {
                    model: root.stats
                    delegate: Tile {
                        required property string modelData
                        stat: modelData
                        width: Math.floor((tiles.width - root.tileGap) / 2)
                        height: root.tileHeight
                    }
                }
            }

            Rectangle {
                id: rule
                anchors.top: tiles.bottom
                width: parent.width
                height: 1
                color: Theme.wash(Theme.dim, 0.3)
            }

            Item {
                id: head
                anchors { top: rule.bottom; topMargin: root.sectionGap }
                width: parent.width
                height: root.rowHeight
                Text {
                    anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                    text: "Hotkeys"
                    color: Theme.foreground
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize + 2
                    font.bold: true
                }
                Text {
                    visible: root.changed
                    anchors { right: showNew.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
                    text: "Changed since this opened"
                    color: Theme.dim
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize
                }
                PanelButton {
                    id: showNew
                    visible: root.changed
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    panel: root
                    label: "Show"
                    onPressed: root.take()
                }
            }

            Flickable {
                id: list
                anchors {
                    top: head.bottom
                    left: parent.left
                    right: parent.right
                    bottom: parent.bottom
                }
                contentHeight: body.implicitHeight
                // Only when there is more than fits, so the keys' shadows
                // are not cut off at its edges otherwise.
                clip: contentHeight > height
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: body
                    // Room for the scroll mark, kept whether it shows or not.
                    width: list.width - 10

                    Text {
                        visible: root.groups.length === 0
                        height: root.rowHeight
                        width: body.width
                        verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                        text: Config.watcher === "" ? "custard-watch, which comes with hyprcustard, was not found"
                            : root.tried ? "Hyprland has no hotkeys" : "Reading the hotkeys…"
                        color: Theme.dim
                        font.family: Theme.font
                        font.pixelSize: Theme.fontSize
                    }
                    Repeater {
                        model: root.groups
                        delegate: Column {
                            id: group
                            required property var modelData
                            width: body.width

                            Text {
                                height: root.labelHeight
                                verticalAlignment: Text.AlignBottom
                                bottomPadding: 4
                                text: group.modelData.name
                                color: Theme.dim
                                font.family: Theme.font
                                font.pixelSize: Theme.fontSize
                                font.bold: true
                            }
                            Repeater {
                                model: group.modelData.keys
                                delegate: Item {
                                    id: entry
                                    required property var modelData
                                    width: body.width
                                    height: root.rowHeight

                                    Text {
                                        anchors {
                                            left: parent.left
                                            right: caps.left
                                            rightMargin: 12
                                            verticalCenter: parent.verticalCenter
                                        }
                                        text: entry.modelData.label
                                        textFormat: Text.PlainText
                                        elide: Text.ElideRight
                                        color: Theme.foreground
                                        font.family: Theme.font
                                        font.pixelSize: Theme.fontSize
                                    }
                                    Row {
                                        id: caps
                                        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                                        spacing: 6
                                        Repeater {
                                            model: entry.modelData.keys
                                            delegate: Cap {
                                                required property string modelData
                                                name: modelData
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // How far down the list is, where it is longer than the panel.
            Rectangle {
                visible: list.contentHeight > list.height
                anchors.right: parent.right
                y: list.y + (list.height - height) * list.contentY / Math.max(1, list.contentHeight - list.height)
                width: 3
                height: Math.max(20, list.height * list.height / Math.max(1, list.contentHeight))
                radius: Config.brutal ? 0 : 1.5
                color: Theme.wash(Theme.dim, 0.6)
            }
        }
    }
}
