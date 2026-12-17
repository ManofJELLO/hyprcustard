import QtQuick
import QtQuick.Shapes
import Quickshell.Hyprland
import Quickshell.Io

// What every hotkey of this Hyprland does, as it has them now, folded away
// under a row of the notification panel until that is clicked.
//
// They are read by the app's own small program (custard-watch --hotkeys),
// from the running Hyprland rather than from its config's text: when the bar
// starts, when Hyprland reads its config again, and when the list unfolds.
//
// Nothing moves under the pointer. The row stays where it is when it is
// clicked: the list unfolds away from the screen's edge the panel is at,
// below the row, or above it (`up`) in a panel at the bottom. What it shows
// is what was known as it unfolded; where that has changed since, a word in
// the row says so, and shows the new ones when clicked. The list scrolls
// only by wheel, drag or keys.
Item {
    id: root

    property var panel: null
    // The panel is open.
    property bool live: false
    property bool up: false
    // The most room the list may take.
    property real room: 0

    property bool unfolded: false
    // What was last read, and what the list shows.
    property string latest: "[]"
    property string taken: "[]"
    property bool tried: false
    // [{ name, keys: [{ keys: ["Super", "E"], label }] }]
    property var groups: []
    readonly property bool changed: root.unfolded && root.taken !== root.latest
    // Settled as it unfolds: the list's whole height.
    property real wanted: 0

    readonly property int rowHeight: root.panel?.rowHeight ?? 24
    readonly property int labelHeight: root.rowHeight
    readonly property real listHeight: root.unfolded ? Math.min(root.wanted, root.room) : 0
    implicitHeight: root.rowHeight + root.listHeight
    height: implicitHeight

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
    // Unfolded before the first answer: there is nothing in the list yet to
    // move, so it fills in.
    onLatestChanged: if (root.live && root.unfolded && root.groups.length === 0) root.fill()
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

    function fill() {
        root.taken = root.latest;
        try {
            root.groups = JSON.parse(root.taken);
        } catch (e) {
            root.groups = [];
        }
        list.contentY = 0;
    }
    function take() {
        root.fill();
        root.wanted = root.groups.length > 0
            ? root.groups.reduce((h, g) => h + root.labelHeight + g.keys.length * root.rowHeight, 0)
            : root.tried || Config.watcher === "" ? root.rowHeight : 100000;
    }
    function fold(away) {
        if (!away) {
            root.take();
            root.read();
        }
        root.unfolded = !away;
    }
    // Scroll by so many rows, or pages.
    function scroll(rows, pages) {
        const by = rows * root.rowHeight + pages * (list.height - root.rowHeight);
        list.contentY = Math.max(0, Math.min(list.contentHeight - list.height, list.contentY + by));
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

    Item {
        id: head
        y: root.up ? root.listHeight : 0
        width: parent.width
        height: root.rowHeight

        // The row up to where Show can turn up, so that never comes up
        // under a pointer on its way to fold the list.
        Item {
            id: handle
            width: parent.width - showNew.width - 12
            height: parent.height

            // It points where the list is, or would be.
            Shape {
                id: arrow
                anchors.verticalCenter: parent.verticalCenter
                width: Math.round(Theme.fontSize * 0.8)
                height: width
                rotation: root.unfolded ? (root.up ? -90 : 90) : 0
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeWidth: Config.brutal ? 2.4 : 1.6
                    strokeColor: title.color
                    fillColor: "transparent"
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    PathSvg {
                        path: "M " + arrow.width * 0.3 + " " + arrow.width * 0.1
                            + " L " + arrow.width * 0.7 + " " + arrow.width * 0.5
                            + " L " + arrow.width * 0.3 + " " + arrow.width * 0.9
                    }
                }
            }
            Text {
                id: title
                anchors { left: arrow.right; leftMargin: 8; verticalCenter: parent.verticalCenter }
                text: "Hotkeys"
                color: handleHover.hovered ? Theme.aqua : Theme.foreground
                font.family: Theme.font
                font.pixelSize: Theme.fontSize + 2
                font.bold: true
            }
            Text {
                visible: root.changed
                anchors {
                    left: title.right
                    leftMargin: 12
                    right: parent.right
                    verticalCenter: parent.verticalCenter
                }
                horizontalAlignment: Text.AlignRight
                elide: Text.ElideRight
                text: "Changed since this opened"
                color: Theme.dim
                font.family: Theme.font
                font.pixelSize: Theme.fontSize
            }
            HoverHandler {
                id: handleHover
                cursorShape: Qt.PointingHandCursor
            }
            TapHandler {
                onTapped: root.fold(root.unfolded)
            }
        }
        PanelButton {
            id: showNew
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            panel: root.panel
            label: "Show"
            present: root.changed
            onPressed: root.take()
        }
    }

    Flickable {
        id: list
        visible: root.unfolded
        y: root.up ? 0 : root.rowHeight
        width: parent.width
        height: root.listHeight
        contentHeight: body.implicitHeight
        // Only when there is more than fits, so the keys' shadows are not
        // cut off at its edges otherwise.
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
                model: root.unfolded ? root.groups : []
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

    // How far down the list is, where it is longer than its room.
    Rectangle {
        visible: list.visible && list.contentHeight > list.height
        anchors.right: parent.right
        y: list.y + (list.height - height) * list.contentY / Math.max(1, list.contentHeight - list.height)
        width: 3
        height: Math.max(20, list.height * list.height / Math.max(1, list.contentHeight))
        radius: Config.brutal ? 0 : 1.5
        color: Theme.wash(Theme.dim, 0.6)
    }
}
