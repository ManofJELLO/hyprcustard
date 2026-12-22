import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets

// The workspace overview: every workspace of the focused screen at a
// glance, each a small picture of the screen with its windows live where
// they are, and an empty one after them for a new workspace. Click a
// window to go to it, or a workspace to go there; drag a window onto
// another workspace to move it there. Escape, or a click outside, closes it.
//
// What it shows is taken as it opens and held still: a window that opens
// or closes behind it moves nothing. Only a window you drag changes the
// pictures, once Hyprland has moved it.
PanelWindow {
    id: root

    property bool open: false
    // [{ ws, id, name, active, wins: [{ t, x, y, w, h, floating, big }] }],
    // as they were when it opened, and the screen they are on.
    property var spaces: []
    property var monitor: null

    // The screen's size where windows are placed: Hyprland gives its mode's
    // size, the wrong way round on a screen turned a quarter.
    readonly property bool turned: root.monitor && root.monitor.lastIpcObject
                                   ? (root.monitor.lastIpcObject.transform ?? 0) % 2 === 1 : false
    readonly property real modeWidth: root.monitor ? root.monitor.width / (root.monitor.scale || 1) : 1920
    readonly property real modeHeight: root.monitor ? root.monitor.height / (root.monitor.scale || 1) : 1080
    readonly property real monWidth: root.turned ? root.modeHeight : root.modeWidth
    readonly property real monHeight: root.turned ? root.modeWidth : root.modeHeight
    readonly property real screenWidth: root.screen ? root.screen.width : 1920
    readonly property real screenHeight: root.screen ? root.screen.height : 1080
    readonly property int perRow: {
        const n = root.spaces.length;
        return n <= 3 ? Math.max(1, n) : n <= 8 ? 4 : 5;
    }
    readonly property int rows: Math.ceil(root.spaces.length / root.perRow)
    readonly property int gap: Config.shaped ? 2 * Theme.reach(Theme.depthSmall) : 10
    readonly property int labelHeight: Math.round(Theme.fontSize * 2)
    // Each workspace's picture, as big as fits on the screen.
    readonly property real tileWidth: Math.floor(Math.min(
        (root.screenWidth * 0.86 - (root.perRow + 1) * root.gap) / root.perRow,
        ((root.screenHeight * 0.8 - (root.rows + 1) * root.gap) / root.rows - root.labelHeight)
            * root.monWidth / root.monHeight,
        root.screenWidth * 0.3))
    readonly property real tileHeight: Math.round(root.tileWidth * root.monHeight / root.monWidth)
    readonly property real scaleBy: root.tileWidth / root.monWidth

    function toggle() {
        if (root.open)
            root.hide();
        else
            root.show();
    }
    function hide() {
        root.open = false;
    }
    // Hyprland is asked first, so the windows are where they are now.
    function show() {
        root.screen = Config.menuScreen();
        Hyprland.refreshMonitors();
        Hyprland.refreshWorkspaces();
        Hyprland.refreshToplevels();
        settle.after = "open";
        settle.interval = 120;
        settle.restart();
    }
    Timer {
        id: settle
        property string after: ""
        interval: 120
        onTriggered: {
            root.take();
            if (settle.after === "open")
                root.open = true;
        }
    }

    function take() {
        const name = root.screen ? root.screen.name : "";
        const mon = Hyprland.monitors.values.find(m => m.name === name) ?? Hyprland.focusedMonitor;
        root.monitor = mon;
        if (!mon)
            return;
        const ox = mon.x, oy = mon.y;
        // Numbered ones in order, then named ones (`name:web`, which have
        // ids below 0); not the special ones.
        const spaces = Hyprland.workspaces.values
            .filter(w => w.monitor === mon && !String(w.name).startsWith("special:") && w.id !== 0)
            .sort((a, b) => (a.id > 0) !== (b.id > 0) ? (a.id > 0 ? -1 : 1)
                          : a.id > 0 ? a.id - b.id : String(a.name).localeCompare(String(b.name)))
            .map(w => ({
                ws: w,
                id: w.id,
                name: w.name,
                active: mon.activeWorkspace === w,
                wins: w.toplevels.values.filter(t => t.wayland && t.lastIpcObject && t.lastIpcObject.at)
                    .map(t => {
                        const o = t.lastIpcObject;
                        return {
                            t: t,
                            x: o.at[0] - ox, y: o.at[1] - oy, w: o.size[0], h: o.size[1],
                            floating: o.floating === true,
                            // A buffer for a window squeezed to nothing gets the
                            // bar disconnected (see Switcher.qml).
                            big: o.size[0] >= 16 && o.size[1] >= 16
                        };
                    })
                    .sort((a, b) => (a.floating ? 1 : 0) - (b.floating ? 1 : 0))
            }));
        // One more, empty, for a new workspace: the lowest number no
        // workspace has.
        const used = Hyprland.workspaces.values.map(w => w.id);
        let free = 1;
        while (used.includes(free))
            free++;
        spaces.push({ ws: null, id: free, name: String(free), active: false, wins: [] });
        root.spaces = spaces;
    }

    // Closed first: as it lets go of the keyboard, Hyprland gives it back to
    // the window used last, and on another workspace that would undo the
    // switch. So the switch waits until that is over.
    function go(space) {
        root.hide();
        later.then = () => {
            if (space.ws)
                space.ws.activate();
            else
                Hyprland.dispatch(Hyprland.usingLua ? "hl.dsp.focus({ workspace = " + space.id + " })"
                                                    : "workspace " + space.id);
        };
        later.restart();
    }
    function focus(win) {
        root.hide();
        later.then = () => {
            if (win.t && win.t.wayland)
                win.t.wayland.activate();
        };
        later.restart();
    }
    Timer {
        id: later
        property var then: null
        interval: 60
        onTriggered: {
            if (later.then)
                later.then();
            later.then = null;
        }
    }
    // Move it there without going along, then look again.
    function move(win, space) {
        const address = "address:0x" + String(win.t.address).replace(/^0x/, "");
        // A named workspace goes by its name; its id is below 0.
        const where = space.id > 0 ? String(space.id) : "name:" + space.name;
        Hyprland.dispatch(Hyprland.usingLua
            ? "hl.dsp.window.move({ workspace = " + (space.id > 0 ? where : JSON.stringify(where))
              + ", window = \"" + address + "\", follow = false })"
            : "movetoworkspacesilent " + where + "," + address);
        Hyprland.refreshWorkspaces();
        Hyprland.refreshToplevels();
        settle.after = "";
        settle.interval = 200;
        settle.restart();
    }

    // The workspace picture under a point on the screen, if any.
    function spaceAt(x, y) {
        for (const tile of grid.children) {
            if (tile.space === undefined)
                continue;
            const p = tile.mapFromItem(null, x, y);
            if (p.x >= 0 && p.y >= 0 && p.x < tile.width && p.y < tile.height)
                return tile.space;
        }
        return null;
    }

    IpcHandler {
        target: "overview"
        function toggle(): void { root.toggle(); }
        function open(): void { if (!root.open) root.show(); }
        function close(): void { root.hide(); }
    }

    visible: closer.shown
    Closing {
        id: closer
        open: root.open
        onGone: root.spaces = []
    }
    color: "transparent"
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "quickshell"
    WlrLayershell.keyboardFocus: root.open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    BlurArea {
        window: root
        on: Config.menuBlur
        item: panel.cardItem
        radius: panel.cardRadius
    }

    onVisibleChanged: if (visible) keys.forceActiveFocus()

    // The rest of the screen, a little darker; a click there closes it.
    Rectangle {
        anchors.fill: parent
        color: Qt.rgba(0, 0, 0, 0.35 * closer.cast)
        TapHandler {
            gesturePolicy: TapHandler.ReleaseWithinBounds
            onTapped: root.hide()
        }
    }

    Item {
        id: keys
        focus: true
        Keys.onPressed: event => {
            if (!root.open)
                return;
            const k = event.key;
            if (k === Qt.Key_Escape)
                root.hide();
            else if (k >= Qt.Key_1 && k <= Qt.Key_9 && k - Qt.Key_1 < root.spaces.length)
                root.go(root.spaces[k - Qt.Key_1]);
            else
                return;
            event.accepted = true;
        }
    }

    Panel {
        id: panel
        anchors.centerIn: parent
        width: 2 * panel.pad + root.gap * (root.perRow + 1) + root.tileWidth * root.perRow
        height: 2 * panel.pad + root.gap * (root.rows + 1) + (root.tileHeight + root.labelHeight) * root.rows
        closing: closer

        // A click between the pictures stays here.
        TapHandler { gesturePolicy: TapHandler.ReleaseWithinBounds }

        Grid {
            id: grid
            x: root.gap
            y: root.gap
            columns: root.perRow
            spacing: root.gap

            Repeater {
                model: root.spaces

                delegate: Item {
                    id: tile
                    required property var modelData
                    required property int index
                    readonly property var space: tile.modelData
                    readonly property bool dropping: dragging.over === tile.space && dragging.from !== tile.space

                    width: root.tileWidth
                    height: root.tileHeight + root.labelHeight

                    Item {
                        id: picture
                        width: root.tileWidth
                        height: root.tileHeight
                        clip: true

                        Rectangle {
                            visible: !Config.shaped
                            anchors.fill: parent
                            radius: 2
                            color: tile.dropping || spaceHover.hovered ? Theme.glass(Theme.selection)
                                 : Theme.glass(Theme.hardBackground)
                            border.width: tile.space.active || tile.dropping ? 2 : 0
                            border.color: Theme.aqua
                        }
                        Neu {
                            visible: Config.shaped
                            anchors.fill: parent
                            sunk: (tile.space.active || tile.dropping || spaceHover.hovered) !== Theme.raiseChosen
                            depth: Theme.depthSmall
                            radius: 8
                            lit: tile.space.active || tile.dropping
                            tint: Theme.aqua
                        }
                        Text {
                            visible: tile.space.ws === null
                            anchors.centerIn: parent
                            text: "+"
                            color: Theme.dim
                            font.family: Theme.font
                            font.pixelSize: Math.round(root.tileHeight * 0.3)
                        }

                        HoverHandler { id: spaceHover }
                        TapHandler {
                            gesturePolicy: TapHandler.ReleaseWithinBounds
                            onTapped: root.go(tile.space)
                        }

                        Repeater {
                            model: tile.space.wins
                            delegate: Item {
                                id: win
                                required property var modelData
                                readonly property bool lifted: dragging.win === win.modelData
                                x: Math.round(win.modelData.x * root.scaleBy)
                                y: Math.round(win.modelData.y * root.scaleBy)
                                width: Math.max(4, Math.round(win.modelData.w * root.scaleBy))
                                height: Math.max(4, Math.round(win.modelData.h * root.scaleBy))
                                opacity: win.lifted ? 0.35 : 1

                                Rectangle {
                                    anchors.fill: parent
                                    radius: 3
                                    color: Theme.glass(Theme.background)
                                    border.width: winHover.hovered ? 2 : 1
                                    border.color: winHover.hovered ? Theme.aqua : Theme.wash(Theme.dim, 0.4)
                                }
                                ScreencopyView {
                                    id: copy
                                    anchors.fill: parent
                                    anchors.margins: 1
                                    captureSource: root.open && win.modelData.big ? win.modelData.t.wayland : null
                                    live: root.open && win.modelData.big
                                    constraintSize: Qt.size(width, height)
                                }
                                IconImage {
                                    anchors.centerIn: parent
                                    visible: !copy.hasContent
                                    implicitSize: Math.max(8, Math.round(Math.min(parent.width, parent.height) * 0.4))
                                    source: {
                                        const e = DesktopEntries.heuristicLookup(
                                            win.modelData.t.wayland ? win.modelData.t.wayland.appId : "");
                                        return Quickshell.iconPath(e ? e.icon : "", "application-x-executable");
                                    }
                                }

                                HoverHandler {
                                    id: winHover
                                    cursorShape: Qt.PointingHandCursor
                                }
                                TapHandler {
                                    gesturePolicy: TapHandler.ReleaseWithinBounds
                                    onTapped: root.focus(win.modelData)
                                }
                                DragHandler {
                                    target: null
                                    onActiveChanged: {
                                        if (active) {
                                            dragging.win = win.modelData;
                                            dragging.from = tile.space;
                                            dragging.size = Qt.size(win.width, win.height);
                                        } else {
                                            const there = dragging.over;
                                            const what = dragging.win;
                                            dragging.win = null;
                                            dragging.over = null;
                                            if (there && what && there !== dragging.from)
                                                root.move(what, there);
                                        }
                                    }
                                    onCentroidChanged: {
                                        if (!active)
                                            return;
                                        const p = centroid.scenePosition;
                                        dragging.at = p;
                                        dragging.over = root.spaceAt(p.x, p.y);
                                    }
                                }
                            }
                        }
                    }

                    Text {
                        anchors { top: picture.bottom; horizontalCenter: picture.horizontalCenter }
                        height: root.labelHeight
                        width: root.tileWidth
                        verticalAlignment: Text.AlignVCenter
                        horizontalAlignment: Text.AlignHCenter
                        text: tile.space.ws === null ? "New workspace"
                            : tile.space.id > 0 && tile.space.name !== String(tile.space.id)
                                ? tile.space.id + "  " + tile.space.name
                            : tile.space.name
                        elide: Text.ElideRight
                        color: tile.space.active ? (Config.shaped ? Theme.aqua : Theme.foreground) : Theme.dim
                        font.family: Theme.font
                        font.pixelSize: Theme.fontSize
                        font.bold: tile.space.active
                    }
                }
            }
        }
    }

    // The window being dragged, under the pointer.
    QtObject {
        id: dragging
        property var win: null
        property var from: null
        property var over: null
        property point at: Qt.point(0, 0)
        property size size: Qt.size(0, 0)
    }
    Rectangle {
        visible: dragging.win !== null
        x: dragging.at.x - width / 2
        y: dragging.at.y - height / 2
        width: dragging.size.width
        height: dragging.size.height
        radius: 3
        color: Theme.glass(Theme.selection)
        border.width: 2
        border.color: Theme.aqua
        IconImage {
            anchors.centerIn: parent
            implicitSize: Math.max(8, Math.round(Math.min(parent.width, parent.height) * 0.4))
            source: {
                const t = dragging.win ? dragging.win.t : null;
                const e = DesktopEntries.heuristicLookup(t && t.wayland ? t.wayland.appId : "");
                return Quickshell.iconPath(e ? e.icon : "", "application-x-executable");
            }
        }
    }
}
