import QtQuick

// The sound panel's list of where an app plays, or what it records from:
// the default, then each device. It opens over the panel, under the app's
// row (over it when there is no room below), so nothing in the panel moves
// and the app it is for stays in sight; a click anywhere else closes it.
//
// Its rows are the devices there when it opened. One that goes, or the app
// itself, leaves them in place, dimmed. It fills the area it may open in.
Item {
    id: root

    property var panel: null
    property bool open: false
    // The app's stream, and whether it goes to an output (or comes from one)
    // rather than from an input.
    property var node: null
    property bool sink: true
    property var rows: []
    // Where the app's row is, in this item, as wide as the line clicked.
    property rect from: Qt.rect(0, 0, 0, 0)

    readonly property bool gone: !root.panel || root.panel.audio.indexOf(root.node) < 0
    readonly property var target: root.panel && !root.gone ? root.panel.targetOf(root.node) : null

    readonly property int inset: 8
    readonly property int space: 6
    readonly property int rowHeight: root.panel?.rowHeight ?? 30
    readonly property real wanted: (root.rows.length + 1) * root.rowHeight + 2 * root.inset
    readonly property real below: root.height - root.from.y - root.from.height - root.space
    readonly property real above: root.from.y - root.space
    readonly property bool down: root.wanted <= root.below || root.below >= root.above

    function show(node, sink, row, line) {
        root.node = node;
        root.sink = sink;
        root.rows = root.panel.devices(sink);
        root.from = Qt.rect(line.mapToItem(root, 0, 0).x, row.mapToItem(root, 0, 0).y, line.width, row.height);
        root.open = true;
        // Open with the one in use in view. By the rows' height, not the
        // list's own, which is not worked out again until the next frame.
        const i = root.rows.indexOf(root.target) + 1;
        list.contentY = Math.max(0, Math.min((root.rows.length + 1) * root.rowHeight - list.height,
                                             (i + 0.5) * root.rowHeight - list.height / 2));
    }

    function pick(device) {
        if (root.gone)
            return;
        // Default is always told: an app sent to a device that is not there
        // now plays on the default, and would go back to it otherwise.
        if (!device || device !== root.target)
            root.panel.sendTo(root.node, device);
        root.open = false;
    }

    visible: root.open

    // Everything under it waits: a click closes it and does nothing else.
    MouseArea {
        anchors.fill: parent
        anchors.margins: -(root.panel?.gap ?? 0)
        acceptedButtons: Qt.AllButtons
        hoverEnabled: true
        onClicked: root.open = false
        onWheel: wheel => wheel.accepted = true
    }

    Item {
        id: card
        x: root.from.x
        width: root.from.width
        height: Math.min(root.wanted, Math.max(root.rowHeight, root.down ? root.below : root.above))
        y: root.down ? root.from.y + root.from.height + root.space : root.from.y - root.space - card.height

        // Solid under the shape: the panel's own text is behind it, and a
        // see-through face would show it.
        Rectangle {
            anchors.fill: parent
            radius: Config.brutal ? Theme.specBrutalRadius : Config.shaped ? 6 : 2
            color: Qt.rgba(Theme.base.r, Theme.base.g, Theme.base.b, 1)
            border.width: Config.shaped ? 0 : 1
            border.color: Theme.wash(Theme.dim, 0.5)
        }
        Neu {
            visible: Config.shaped
            anchors.fill: parent
            depth: Theme.depth
            radius: 6
        }
        // Between the rows a click does nothing.
        MouseArea { anchors.fill: parent }

        Flickable {
            id: list
            anchors { fill: parent; margins: root.inset }
            contentHeight: body.implicitHeight
            clip: contentHeight > height
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: body
                width: list.width
                SoundChoice {
                    panel: root.panel
                    label: "Default"
                    note: root.panel?.nameOf(root.panel?.defaultOf(root.sink)) ?? ""
                    chosen: !root.gone && !root.target
                    gone: root.gone
                    onPicked: root.pick(null)
                }
                Repeater {
                    model: root.rows
                    delegate: SoundChoice {
                        id: row
                        required property var modelData
                        readonly property bool here: !!root.panel && root.panel.audio.indexOf(row.modelData) >= 0
                        property string kept: ""
                        readonly property string live: row.here ? root.panel.nameOf(row.modelData) : ""
                        onLiveChanged: if (row.live !== "") row.kept = row.live
                        Component.onCompleted: row.kept = row.live
                        panel: root.panel
                        label: row.kept
                        chosen: row.here && row.modelData === root.target
                        gone: root.gone || !row.here
                        onPicked: root.pick(row.modelData)
                    }
                }
            }
        }
    }
}
