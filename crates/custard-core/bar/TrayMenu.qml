import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Hyprland
import Quickshell.Widgets

// A tray item's menu drawn in QML with Theme's colors, so it follows a color
// scheme change at once. (QsMenuAnchor shows a native Qt menu, whose colors
// come from qt6ct and are read only when Quickshell starts.)
//
// A submenu opens beside its entry on click, as another TrayMenu.
//
// Set `open` rather than `visible`. A menu loads its entries only while open
// and is shown once the app has sent them, so it never grows or slides while
// shown (growing left artifacts behind with Steam).
//
// Holding the menu while closed would skip that fresh load on open, and
// Quickshell 0.3.2 mishandles a partial update to an entry: an app that sends
// only a changed label or check (as the spec says) loses the entry's other
// properties, so a submenu entry turns into a plain one until the menu loads
// again. A fresh load each time it opens keeps the menu whole.
//
// A click outside closes it through Hyprland's focus grab. The bar is in the
// grab (`grabWindows`), so a click on another tray icon reaches that icon.
PopupWindow {
    id: root

    property QsMenuHandle handle: null
    property Item anchorItem: null
    property bool isSub: false
    // Space between the anchor and a top-level menu (past the bar's edge).
    property real gap: 14

    property bool open: false
    // Windows besides the menus that a click may land in without closing them.
    property var grabWindows: []
    // This menu and its open submenus.
    readonly property var chain: [root].concat(sub.item ? sub.item.chain : [])

    // Chosen an entry, clicked outside or pressed Escape: every level closes.
    signal dismissed()

    property QsMenuEntry subEntry: null
    property Item subRow: null

    anchor.item: anchorItem
    // The card keeps its place in every style: the window grows by the room
    // its shadow needs, and moves back by as much.
    anchor.rect.x: isSub ? (anchorItem ? anchorItem.width - slack : 0) : 0
    anchor.rect.y: isSub ? -pad - slack
                         : Config.bottom ? -(gap - slack)
                         : (anchorItem ? anchorItem.height + gap - slack : 0)
    anchor.rect.width: isSub ? 0 : (anchorItem ? anchorItem.width : 0)
    anchor.rect.height: 0
    anchor.edges: isSub ? (Edges.Top | Edges.Left) : Config.bottom ? Edges.Top : Edges.Bottom
    anchor.gravity: isSub ? (Edges.Bottom | Edges.Right) : Config.bottom ? Edges.Top : Edges.Bottom

    readonly property real pad: 4
    // Room around the card for its shadow, in the bar's style.
    readonly property int room: Config.shaped ? Theme.floatReach(Theme.depthSmall) + 1 : 1
    readonly property int slack: room - 1

    color: "transparent"
    // Blur behind the card alone, not its shadow, where the bar's rule
    // blurs its popups (blur_popups).
    BlurArea {
        window: root
        on: Config.blur
        item: card
        radius: Config.brutal ? Theme.specBrutalRadius : Config.shaped ? 6 : 2
    }
    implicitWidth: card.width + 2 * room
    implicitHeight: card.height + 2 * room
    // Its entries are here, so it can be shown.
    property bool settled: false
    visible: closer.shown
    Closing {
        id: closer
        open: root.open && root.settled
    }

    onOpenChanged: {
        if (open) {
            if (count > 0) {
                settled = true;
            } else {
                settle.restart();
                giveUp.restart();
            }
        } else {
            settle.stop();
            giveUp.stop();
            settled = false;
            grab.active = false;
            // An open submenu goes with it.
            closeSub(null, null);
        }
    }
    onVisibleChanged: {
        if (visible) {
            // Grab once the menu's surface exists, or the grab misses it.
            if (!isSub) Qt.callLater(() => { if (root.visible && root.open) grab.active = true; });
            return;
        }
        grab.active = false;
        nextEntry = null;
        nextRow = null;
        subEntry = null;
        subRow = null;
    }

    // The entry whose submenu opens once the open one has closed.
    property QsMenuEntry nextEntry: null
    property Item nextRow: null
    // Close the open submenu, its shadow first, then open the one for
    // `entry`, if any. A new one is built for it rather than reshaped.
    function closeSub(entry, row) {
        nextEntry = entry;
        nextRow = row;
        if (sub.item && sub.item.visible)
            sub.item.open = false;
        else
            subGone();
    }
    function subGone() {
        const e = nextEntry, r = nextRow;
        nextEntry = null;
        nextRow = null;
        subEntry = null;
        subRow = null;
        if (e)
            Qt.callLater(() => { if (root.open) { root.subEntry = e; root.subRow = r; } });
    }

    // Kept while it closes, so its entries stay until it has gone.
    QsMenuOpener {
        id: opener
        menu: root.open || root.visible ? root.handle : null
    }

    HyprlandFocusGrab {
        id: grab
        windows: root.grabWindows.concat(root.chain)
        // Hyprland ends the grab on a click outside every window in it.
        onCleared: if (root.open) root.dismissed()
    }

    readonly property int count: opener.children ? opener.children.values.length : 0
    onCountChanged: if (open && !visible) settle.restart()

    // Shown once the entries have stopped arriving for a moment.
    Timer {
        id: settle
        interval: 40
        onTriggered: if (root.open && root.count > 0) root.settled = true
    }
    // An app that sends no entries: give up rather than stay "open" unseen.
    Timer {
        id: giveUp
        interval: 1500
        onTriggered: if (root.open && !root.visible) root.open = false
    }

    // Dbusmenu labels mark a mnemonic with "_" and a literal underscore with "__".
    function label(t) { return (t || "").replace(/_(_)?/g, "$1"); }

    Rectangle {
        visible: !Config.shaped
        anchors.fill: card
        anchors.margins: -1
        radius: 3
        color: "transparent"
        opacity: closer.cast
        border.width: 1
        border.color: Qt.rgba(Theme.shadow.r, Theme.shadow.g, Theme.shadow.b, 0.6)
    }
    // Solid in the neumorphic and neubrutal styles, as the flat one is: a
    // menu over a window is only readable see-through when it is blurred,
    // as acrylic's is.
    Neu {
        floating: true
        cast: closer.cast
        visible: Config.shaped
        anchors.fill: card
        depth: Theme.depthSmall
        radius: 6
        fill: Config.acrylic || Config.brutal ? Theme.popupFace : Theme.base
    }

    Rectangle {
        id: card
        x: root.room; y: root.room
        width: Math.max(list.implicitWidth, 120) + 2 * root.pad
        height: list.implicitHeight + 2 * root.pad
        radius: 2
        color: Config.shaped ? "transparent" : Theme.hardBackground

        focus: true
        Keys.onEscapePressed: root.dismissed()

        ColumnLayout {
            id: list
            x: root.pad; y: root.pad
            width: card.width - 2 * root.pad
            spacing: 0

            Repeater {
                model: opener.children

                delegate: Item {
                    id: row
                    required property QsMenuEntry modelData
                    readonly property QsMenuEntry entry: modelData
                    readonly property bool isOpenSub: root.subEntry === entry

                    Layout.fillWidth: true
                    implicitWidth: entry.isSeparator ? 0 : line.implicitWidth + 16
                    implicitHeight: entry.isSeparator ? 9 : 24

                    Rectangle {
                        visible: row.entry.isSeparator
                        anchors.verticalCenter: parent.verticalCenter
                        x: 6; width: parent.width - 12; height: 1
                        color: Qt.rgba(Theme.foreground.r, Theme.foreground.g, Theme.foreground.b, 0.15)
                    }

                    Rectangle {
                        visible: !Config.shaped && !row.entry.isSeparator && row.entry.enabled
                                 && (rowHover.hovered || row.isOpenSub)
                        anchors.fill: parent
                        radius: 2
                        color: Qt.rgba(Theme.blue.r, Theme.blue.g, Theme.blue.b, 0.25)
                    }
                    // In the shaped styles the row under the pointer is
                    // pressed in, as the launcher's chosen row is.
                    Neu {
                        visible: Config.shaped && !row.entry.isSeparator && row.entry.enabled
                                 && (rowHover.hovered || row.isOpenSub)
                        anchors.fill: parent
                        sunk: true
                        radius: 4
                    }

                    RowLayout {
                        id: line
                        visible: !row.entry.isSeparator
                        anchors { fill: parent; leftMargin: 8; rightMargin: 8 }
                        spacing: 8
                        opacity: row.entry.enabled ? 1 : 0.4

                        // Check box or radio button.
                        Rectangle {
                            visible: row.entry.buttonType !== QsMenuButtonType.None
                            implicitWidth: 12; implicitHeight: 12
                            radius: row.entry.buttonType === QsMenuButtonType.RadioButton ? 6 : 2
                            color: "transparent"
                            border.width: 1
                            border.color: Theme.foreground
                            Rectangle {
                                anchors { fill: parent; margins: 3 }
                                radius: parent.radius > 2 ? width / 2 : 1
                                visible: row.entry.checkState === Qt.Checked
                                color: Theme.blue
                            }
                        }

                        IconImage {
                            visible: row.entry.icon !== ""
                            implicitSize: 16
                            source: row.entry.icon
                            asynchronous: true
                        }

                        Text {
                            Layout.fillWidth: true
                            text: root.label(row.entry.text)
                            color: Theme.foreground
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize
                        }

                        Text {
                            visible: row.entry.hasChildren
                            text: "›"
                            color: Theme.foreground
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize + 2
                        }
                    }

                    HoverHandler { id: rowHover; enabled: !row.entry.isSeparator }

                    MouseArea {
                        anchors.fill: parent
                        enabled: !row.entry.isSeparator && row.entry.enabled
                        onClicked: {
                            // Not from a menu on its way out.
                            if (!root.open)
                                return;
                            if (row.entry.hasChildren) {
                                if (row.isOpenSub)
                                    root.closeSub(null, null);
                                else
                                    root.closeSub(row.entry, row);
                            } else {
                                row.entry.triggered();
                                root.dismissed();
                            }
                        }
                    }
                }
            }
        }
    }

    Loader {
        id: sub
        active: root.visible && root.subEntry !== null && root.subRow !== null
        source: "TrayMenu.qml"
        onLoaded: {
            item.isSub = true;
            item.handle = Qt.binding(() => root.subEntry);
            item.anchorItem = Qt.binding(() => root.subRow);
            // A submenu closing because another entry was chosen here is not
            // a dismissal (subEntry is already null then).
            item.dismissed.connect(() => { if (root.subEntry !== null) root.dismissed(); });
            item.visibleChanged.connect(() => {
                if (sub.item && !sub.item.visible && !sub.item.open)
                    Qt.callLater(root.subGone);
            });
            item.open = true;
        }
    }
}
