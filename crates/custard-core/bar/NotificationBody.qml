import QtQuick
import Quickshell

// One notification's face: its app's icon or its own picture, which app
// sent it and when, its summary, its text and its buttons. A popup gives
// it a fixed height (`lines` lines of text, or one line and the buttons);
// in the list it is as tall as its text. Its close button shows while the
// pointer is over it, in a place kept for it, so nothing moves.
Item {
    id: body

    // { app, summary, body, icon, image, critical, actions: [text…], time }
    required property var entry
    // A popup's text lines; 0 in the list, for all of it.
    property int lines: 0
    // Dismissed in the list: left in its place, dimmed, until it reopens.
    property bool gone: false
    property bool hovered: false

    signal dismissed()
    signal invoked(int index)
    signal linkOpened(string link)

    readonly property int iconSize: 40
    readonly property int line: Math.round(Theme.fontSize * 1.45)
    readonly property bool hasActions: !gone && (entry.actions ?? []).length > 0
    implicitHeight: lines > 0 ? fixedHeight : column.implicitHeight
    readonly property int fixedHeight: Math.round(Theme.fontSize * 1.35) + line + 3 * line + 6

    function ago(t) {
        if (!t)
            return "";
        const s = (Date.now() - t) / 1000;
        if (s < 60)
            return "now";
        if (s < 3600)
            return Math.floor(s / 60) + " min ago";
        return Qt.formatTime(new Date(t), "h:mm AP");
    }

    readonly property string picture: {
        const image = entry.image ?? "";
        if (image !== "")
            return image;
        const icon = entry.icon ?? "";
        if (icon === "")
            return "";
        if (icon.startsWith("/"))
            return "file://" + icon;
        if (icon.indexOf("://") >= 0)
            return icon;
        return Quickshell.iconPath(icon, true);
    }

    opacity: gone ? 0.45 : 1
    clip: lines > 0

    Image {
        id: pic
        visible: body.picture !== "" && status === Image.Ready
        x: 0
        y: 2
        width: body.iconSize
        height: body.iconSize
        sourceSize: Qt.size(body.iconSize * 2, body.iconSize * 2)
        fillMode: Image.PreserveAspectFit
        source: body.picture
        asynchronous: true
        smooth: true
    }
    Text {
        visible: !pic.visible
        x: 0
        y: 2
        width: body.iconSize
        height: body.iconSize
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        text: Config.glyphs ? String.fromCodePoint(0xf009a) : "!"
        color: entry.critical ? Theme.red : Theme.dim
        font.family: Theme.font
        font.pixelSize: Math.round(body.iconSize * 0.55)
    }

    Column {
        id: column
        x: body.iconSize + 12
        width: body.width - x
        spacing: 2

        // Which app, and when; the close button's place is at its end.
        Item {
            width: parent.width
            height: Math.round(Theme.fontSize * 1.35)
            Text {
                anchors { left: parent.left; right: parent.right; rightMargin: 24; verticalCenter: parent.verticalCenter }
                text: (body.gone ? "Dismissed · " : "") + (entry.app || "Notification")
                      + (entry.time ? " · " + body.ago(entry.time) : "")
                elide: Text.ElideRight
                color: entry.critical && !body.gone ? Theme.red : Theme.dim
                font.family: Theme.font
                font.pixelSize: Theme.fontSize - 1
            }
            Text {
                id: close
                visible: !body.gone && body.hovered
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                width: 20
                horizontalAlignment: Text.AlignHCenter
                text: Config.glyphs ? String.fromCodePoint(0xf0156) : "×"
                color: closeHover.hovered ? Theme.foreground : Theme.dim
                font.family: Theme.font
                font.pixelSize: Theme.fontSize + 2
                HoverHandler { id: closeHover }
                // A MouseArea takes the click, so the card under it does not.
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: body.dismissed()
                }
            }
        }

        Text {
            width: parent.width
            height: body.line
            verticalAlignment: Text.AlignVCenter
            text: entry.summary ?? ""
            elide: Text.ElideRight
            color: Theme.foreground
            font.family: Theme.font
            font.pixelSize: Theme.fontSize + 1
            font.bold: true
        }

        Text {
            width: parent.width
            visible: text !== ""
            text: entry.body ?? ""
            textFormat: Text.StyledText
            wrapMode: Text.Wrap
            // In a popup: three lines, or one above the buttons.
            maximumLineCount: body.lines > 0 ? (body.hasActions ? 1 : 3) : 12
            elide: Text.ElideRight
            color: Theme.foreground
            linkColor: Theme.blue
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
            lineHeightMode: Text.FixedHeight
            lineHeight: body.line
            onLinkActivated: link => body.linkOpened(link)
            HoverHandler { cursorShape: parent.hoveredLink !== "" ? Qt.PointingHandCursor : Qt.ArrowCursor }
        }

        Row {
            visible: body.hasActions
            spacing: 6
            topPadding: 4
            Repeater {
                model: body.hasActions ? entry.actions : []
                delegate: Item {
                    required property string modelData
                    required property int index
                    width: Math.min(label.implicitWidth + 20, (column.width - 12) / Math.max(1, entry.actions.length))
                    height: Math.round(body.line * 1.4)
                    Rectangle {
                        visible: !Config.shaped
                        anchors.fill: parent
                        radius: 4
                        color: buttonHover.hovered ? Theme.selection : Theme.glass(Theme.well)
                    }
                    // Raised, as hyprcustard's own buttons are, and pressed in
                    // while held; lit when the pointer is on it. Its place and
                    // size never change.
                    Neu {
                        visible: Config.shaped
                        anchors.fill: parent
                        sunk: buttonArea.pressed
                        depth: Theme.depthSmall
                        radius: 4
                        fill: buttonHover.hovered && !buttonArea.pressed ? Theme.glass(Theme.selection)
                              : buttonArea.pressed ? (Config.acrylic ? Theme.frostWell : Theme.glass(Theme.well))
                              : (Config.acrylic ? Theme.frostFace : Theme.background)
                    }
                    Text {
                        id: label
                        anchors.centerIn: parent
                        width: Math.min(implicitWidth, parent.width - 12)
                        text: modelData
                        elide: Text.ElideRight
                        color: Theme.foreground
                        font.family: Theme.font
                        font.pixelSize: Theme.fontSize
                    }
                    HoverHandler { id: buttonHover }
                    MouseArea {
                        id: buttonArea
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: body.invoked(index)
                    }
                }
            }
        }
    }
}
