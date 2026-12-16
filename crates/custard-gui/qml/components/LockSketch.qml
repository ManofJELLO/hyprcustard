import QtQuick
import QtQuick.Effects
import dev.hyprcustard.gui

// The lock screen as hyprlock will draw it: the card from the engine's own
// numbers and colors (lock.rs, `sketch`), which the config is written from
// too. The card is drawn larger against the screen than it will be, so its
// text can be read.
Rectangle {
    id: screen

    // `state.away.lock`: the sketch, the choices, and the wallpaper's still.
    property var lock: ({})
    readonly property var card: screen.lock.sketch || ({})
    readonly property var choice: screen.lock.settings || ({})
    readonly property real zoom: Math.min(1, (height - 2 * Theme.gap) / 300)

    property date now: new Date()
    Timer {
        interval: 10000
        running: screen.visible
        repeat: true
        onTriggered: screen.now = new Date()
    }

    implicitHeight: 290
    color: screen.card.ground || Theme.bg
    clip: true

    Image {
        id: picture
        // Without a GPU there is no blur, and the sharp picture will do.
        readonly property bool soft: (screen.choice.blur || 0) > 0 && GraphicsInfo.api !== GraphicsInfo.Software
        readonly property bool wanted: screen.choice.background === "wallpaper" && status === Image.Ready
        anchors.fill: parent
        visible: wanted && !soft
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        cache: false
        sourceSize.width: 960
        source: screen.lock.picture ? "file://" + screen.lock.picture + "?" + (screen.lock.pictureStamp || 0) : ""
    }
    MultiEffect {
        anchors.fill: picture
        visible: picture.wanted && picture.soft
        source: picture
        autoPaddingEnabled: false
        blurEnabled: true
        blurMax: 48
        blur: (screen.choice.blur || 0) / 10
    }

    Text {
        anchors { left: parent.left; bottom: parent.bottom; margins: Theme.gap }
        visible: text !== ""
        text: screen.choice.background === "desktop" ? "Your desktop, blurred, goes here"
              : screen.choice.background === "wallpaper" && !screen.lock.picture
                ? "No wallpaper was found, so this color is used" : ""
        color: screen.card.dim || Theme.muted
        font.pixelSize: Theme.fontSizeSmall
    }

    Item {
        id: sheet
        anchors.centerIn: parent
        width: screen.card.width || 380
        height: screen.card.height || 260
        scale: screen.zoom

        // The shadow: one hard shape, or a soft one built up in steps.
        Repeater {
            model: screen.card.shadowSoft ? 8 : 1
            Rectangle {
                required property int index
                readonly property int moved: screen.card.shadowMoved || 0
                readonly property int spread: screen.card.shadowSoft ? 2 * (index + 1) - moved : 0
                x: moved - spread
                y: moved - spread
                width: sheet.width + 2 * spread
                height: sheet.height + 2 * spread
                radius: (screen.card.radius || 0) + Math.max(0, spread)
                visible: !screen.card.shadowSoft || moved > 0
                color: screen.card.shadow || "transparent"
                opacity: screen.card.shadowSoft ? 0.07 : 1
            }
        }
        Rectangle {
            anchors.fill: parent
            color: screen.card.face || "transparent"
            radius: screen.card.radius || 0
            border.width: screen.card.border || 0
            border.color: screen.card.borderColor || "transparent"
        }

        Repeater {
            model: screen.card.rows || []

            Item {
                id: row
                required property var modelData
                readonly property bool field: modelData.is === "field"
                y: modelData.top
                width: sheet.width
                height: modelData.height

                Rectangle {
                    visible: row.field
                    anchors.fill: parent
                    anchors.leftMargin: screen.card.pad || 0
                    anchors.rightMargin: screen.card.pad || 0
                    color: screen.card.field || "transparent"
                    radius: screen.card.fieldRadius || 0
                    border.width: screen.card.fieldBorder || 0
                    border.color: screen.card.fieldBorderColor || "transparent"
                }
                Text {
                    anchors.centerIn: parent
                    text: {
                        switch (row.modelData.is) {
                        case "clock":
                            return Qt.formatTime(screen.now, screen.choice.clock_24 ? "HH:mm" : "h:mm ap").replace(/ ?[ap]m$/i, "")
                        case "date":
                            return Qt.formatDate(screen.now, "dddd, MMMM d")
                        case "name":
                            return screen.lock.user || ""
                        case "layout":
                            return "Keyboard layout"
                        default:
                            return screen.choice.fingerprint ? "Password or fingerprint" : "Password"
                        }
                    }
                    color: (row.modelData.is === "clock" || row.modelData.is === "name"
                            ? screen.card.text : screen.card.dim) || Theme.fg
                    font.family: screen.card.font || Qt.application.font.family
                    font.pixelSize: row.modelData.points * 4 / 3
                }
            }
        }
    }
}
