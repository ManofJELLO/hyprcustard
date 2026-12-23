import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Wayland
import Quickshell.Widgets

// The window switcher: hold Alt and press Tab, and the open windows show
// as live pictures, the last used first; Tab goes on, Shift+Tab back, and
// letting go of Alt switches to the one picked. Escape leaves things as
// they were; a click on a picture switches to it.
//
// The keys stay with Hyprland, in a submap the Keys page writes, so the
// window in front keeps the keyboard and nothing is lost when Alt is let go
// before this has opened. They reach the bar as global shortcuts
// (hyprcustard:switch-next, -prev, -commit, -cancel), which cost no new
// process per key, and `qs ipc -p <this folder> call switcher next` does
// the same from a script.
PanelWindow {
    id: root

    property bool open: false
    property int selected: 0
    // The windows, as they were when it opened: the list holds still while
    // it is open, whatever changes behind it.
    property var shown: []
    // Window addresses, the last used first.
    property var order: []

    // A picture's width and height, smaller when many windows share a row.
    readonly property int perRow: Math.max(1, Math.min(root.shown.length, 5))
    readonly property int rows: Math.max(1, Math.ceil(root.shown.length / root.perRow))
    readonly property real screenWidth: root.screen ? root.screen.width : 1920
    readonly property int tileWidth: Math.round(Math.min(Theme.fontSize * 22,
        (root.screenWidth * 0.8 - (root.perRow + 1) * root.gap) / root.perRow))
    readonly property int pictureHeight: Math.round(root.tileWidth * 0.6)
    readonly property int titleHeight: Math.round(Theme.fontSize * 2.4)
    readonly property int tileHeight: root.pictureHeight + root.titleHeight + 2 * root.inset
    readonly property int inset: Config.shaped ? 10 : 6
    readonly property int gap: Config.shaped ? 2 * Theme.reach(Theme.depthSmall) : 8
    readonly property int maxRows: 3

    // The windows worth switching to: those of this desktop, not the
    // special workspaces, each with the Wayland handle that switches to it.
    function windows() {
        // By name: named workspaces (`name:web`) have ids below 0 too.
        const all = Hyprland.toplevels.values.filter(t => t && t.wayland
            && !(t.workspace && String(t.workspace.name).startsWith("special:")));
        const rank = t => {
            const i = root.order.indexOf(t.address);
            if (i >= 0)
                return i;
            const h = t.lastIpcObject ? t.lastIpcObject.focusHistoryID : undefined;
            return 1000 + (typeof h === "number" ? h : 1000);
        };
        return all.slice().sort((a, b) => rank(a) - rank(b));
    }

    function touch(t) {
        // Held still while open: picking is not using.
        if (!t || root.open)
            return;
        root.order = [t.address].concat(root.order.filter(a => a !== t.address)).slice(0, 200);
    }

    Connections {
        target: Hyprland
        function onActiveToplevelChanged() { root.touch(Hyprland.activeToplevel); }
    }
    // What was used before the bar started, as Hyprland remembers it.
    Component.onCompleted: Hyprland.refreshToplevels()

    function openAt(step) {
        const list = root.windows();
        if (list.length === 0)
            return;
        root.screen = Config.menuScreen();
        // Each window's size, fresh: see `big` below.
        Hyprland.refreshToplevels();
        root.shown = list;
        const n = list.length;
        // Forward starts on the window used before this one.
        root.selected = step > 0 ? Math.min(1, n - 1) : n - 1;
        root.open = true;
        // Opens on the picked one, whatever was in view the time before.
        flick.contentY = 0;
        root.reveal();
    }

    // Keep the picked one in view, by a key; the list itself never moves
    // under the pointer. Worked out from its place in the grid, so it holds
    // before the grid has laid its pictures out.
    function reveal() {
        const top = Math.floor(root.selected / root.perRow) * (root.tileHeight + root.gap);
        const seen = Math.min(root.rows, root.maxRows) * (root.tileHeight + root.gap) - root.gap;
        if (top < flick.contentY)
            flick.contentY = top;
        else if (top + root.tileHeight > flick.contentY + seen)
            flick.contentY = top + root.tileHeight - seen;
    }
    onSelectedChanged: root.reveal()

    function next() {
        if (!root.open)
            root.openAt(1);
        else if (root.shown.length > 0)
            root.selected = (root.selected + 1) % root.shown.length;
    }

    function prev() {
        if (!root.open)
            root.openAt(-1);
        else if (root.shown.length > 0)
            root.selected = (root.selected + root.shown.length - 1) % root.shown.length;
    }

    function commit() {
        if (!root.open)
            return;
        const t = root.shown[root.selected];
        root.open = false;
        if (t && t.wayland)
            t.wayland.activate();
    }

    function cancel() {
        root.open = false;
    }

    GlobalShortcut {
        appid: "hyprcustard"
        name: "switch-next"
        description: "Window switcher: open, or the next window"
        onPressed: root.next()
    }
    GlobalShortcut {
        appid: "hyprcustard"
        name: "switch-prev"
        description: "Window switcher: open, or the window before"
        onPressed: root.prev()
    }
    GlobalShortcut {
        appid: "hyprcustard"
        name: "switch-commit"
        description: "Window switcher: switch to the window picked"
        onPressed: root.commit()
    }
    GlobalShortcut {
        appid: "hyprcustard"
        name: "switch-cancel"
        description: "Window switcher: close without switching"
        onPressed: root.cancel()
    }

    visible: closer.shown
    Closing {
        id: closer
        open: root.open
        onGone: root.shown = []
    }
    color: "transparent"
    implicitWidth: panel.pad * 2 + root.gap * (root.perRow + 1) + root.tileWidth * root.perRow
    implicitHeight: panel.pad * 2 + root.gap * (Math.min(root.rows, root.maxRows) + 1)
                    + root.tileHeight * Math.min(root.rows, root.maxRows)
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "quickshell"
    // Hyprland keeps the keys: the window in front stays focused.
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    BlurArea {
        window: root
        on: Config.menuBlur
        item: panel.cardItem
        radius: panel.cardRadius
    }

    // No focus grab: Hyprland would hand this the keyboard, and the window
    // in front is to keep it. Escape and letting go close it.

    Panel {
        id: panel
        anchors.fill: parent
        closing: closer

        Flickable {
            id: flick
            anchors.fill: parent
            anchors.margins: root.gap
            contentWidth: grid.width
            contentHeight: grid.height
            clip: true
            interactive: root.rows > root.maxRows
            boundsBehavior: Flickable.StopAtBounds

            Grid {
                id: grid
                columns: root.perRow
                spacing: root.gap

                Repeater {
                    model: root.shown

                    delegate: Item {
                        id: tile
                        required property var modelData
                        required property int index
                        readonly property bool chosen: tile.index === root.selected
                        readonly property var entry: DesktopEntries.heuristicLookup(
                            tile.modelData.wayland ? tile.modelData.wayland.appId : "")

                        // A picture is asked for only of a window of some
                        // size: Hyprland squeezes a crowded workspace's windows
                        // down to nothing or less, and a buffer for one of those
                        // gets the bar disconnected.
                        readonly property var size: tile.modelData.lastIpcObject
                                                    ? tile.modelData.lastIpcObject.size : undefined
                        readonly property bool big: !!tile.size && tile.size[0] >= 16
                                                    && tile.size[1] >= 16

                        width: root.tileWidth
                        height: root.tileHeight

                        Rectangle {
                            visible: !Config.shaped
                            anchors.fill: parent
                            radius: 2
                            color: tile.chosen ? Theme.glass(Theme.selection)
                                 : hover.hovered ? Qt.rgba(Theme.selection.r, Theme.selection.g,
                                                           Theme.selection.b, Config.opacity * 0.6)
                                 : Theme.glass(Theme.hardBackground)
                        }
                        Rectangle {
                            visible: tile.chosen && !Config.shaped
                            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                            height: 3
                            color: Theme.aqua
                        }
                        Neu {
                            visible: Config.shaped
                            anchors.fill: parent
                            sunk: (tile.chosen || hover.hovered) !== Theme.raiseChosen
                            depth: Theme.depthSmall
                            radius: 8
                            lit: tile.chosen
                            tint: Theme.aqua
                        }

                        // The window, live while the switcher is open.
                        Item {
                            id: picture
                            x: root.inset
                            y: root.inset
                            width: parent.width - 2 * root.inset
                            height: root.pictureHeight

                            ScreencopyView {
                                id: copy
                                anchors.centerIn: parent
                                readonly property real ratio: copy.sourceSize.height > 0
                                    ? copy.sourceSize.width / copy.sourceSize.height : 16 / 9
                                width: Math.min(picture.width, picture.height * copy.ratio)
                                height: Math.min(picture.height, picture.width / copy.ratio)
                                captureSource: root.open && tile.big ? tile.modelData.wayland : null
                                live: root.open && tile.big
                                constraintSize: Qt.size(picture.width, picture.height)
                            }
                            // Until a picture arrives, or when none can: the
                            // app's icon.
                            IconImage {
                                anchors.centerIn: parent
                                visible: !copy.hasContent
                                implicitSize: Math.round(picture.height * 0.4)
                                source: Quickshell.iconPath(tile.entry ? tile.entry.icon : "",
                                                            "application-x-executable")
                            }
                        }

                        Row {
                            x: root.inset
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: root.inset
                            width: parent.width - 2 * root.inset
                            height: root.titleHeight
                            spacing: 8

                            IconImage {
                                anchors.verticalCenter: parent.verticalCenter
                                implicitSize: Math.round(Theme.fontSize * 1.4)
                                source: Quickshell.iconPath(tile.entry ? tile.entry.icon : "",
                                                            "application-x-executable")
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - Theme.fontSize * 1.4 - 8
                                text: tile.modelData.title || (tile.entry ? tile.entry.name : "")
                                elide: Text.ElideRight
                                color: tile.chosen && Config.brutal ? Theme.ink
                                     : tile.chosen && Config.shaped ? Theme.aqua : Theme.foreground
                                font.family: Theme.font
                                font.pixelSize: Theme.fontSize
                            }
                        }

                        HoverHandler {
                            id: hover
                            cursorShape: Qt.PointingHandCursor
                        }
                        TapHandler {
                            onTapped: {
                                root.selected = tile.index;
                                root.commit();
                            }
                        }
                    }
                }
            }
        }
    }
}
