import QtQuick

// The machine's own settings in the notification panel, under its readings: the
// screen's brightness, the night light and the power profile, each where
// the machine has it, and drives that are plugged in, to open or eject. Which are there is settled when the panel opens
// (take), so nothing in it moves while it is open.
Column {
    id: root

    property var panel: null
    // While the panel is open, what is shown is kept up to date.
    property bool live: false

    property bool hasLight: false
    property bool hasNight: false
    property var profiles: []
    property string heldBack: ""
    // The drives as they were when the panel opened: one pulled out stays,
    // grayed, and a new one waits for the next time.
    property var drives: []

    readonly property int rowHeight: root.panel?.rowHeight ?? 24
    // One width for the names, so what is beside them lines up.
    readonly property int nameWidth: Math.ceil(Math.max(lightName.advanceWidth, nightName.advanceWidth,
                                                        profileName.advanceWidth)) + 14

    spacing: 6

    function take() {
        root.hasLight = Backlight.folder !== "";
        root.hasNight = NightLight.found;
        root.profiles = Profiles.found ? Profiles.all : [];
        root.heldBack = Profiles.heldBack;
        root.drives = Drives.all;
        // Its height is the window's, so settled before that opens.
        buttons.forceLayout();
        root.forceLayout();
    }

    Component.onCompleted: {
        Backlight.search();
        NightLight.search();
        Profiles.search();
    }

    property bool watching: false
    function watch(on) {
        if (on === root.watching)
            return;
        root.watching = on;
        Backlight.watchers += on ? 1 : -1;
        NightLight.watchers += on ? 1 : -1;
    }
    onLiveChanged: root.watch(root.live)
    Component.onDestruction: root.watch(false)

    TextMetrics { id: lightName; font.family: Theme.font; font.pixelSize: Theme.fontSize; text: "Brightness" }
    TextMetrics { id: nightName; font.family: Theme.font; font.pixelSize: Theme.fontSize; text: "Night light" }
    TextMetrics { id: profileName; font.family: Theme.font; font.pixelSize: Theme.fontSize; text: "Power profile" }
    TextMetrics { id: full; font.family: Theme.font; font.pixelSize: Theme.fontSize; text: "100%" }

    Item {
        visible: root.hasLight
        width: root.width
        height: root.rowHeight
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: lightName.text
            color: Theme.foreground
            font: lightName.font
        }
        SoundSlider {
            anchors {
                left: parent.left
                leftMargin: root.nameWidth
                right: percent.left
                rightMargin: 10
                verticalCenter: parent.verticalCenter
            }
            value: Backlight.percent / 100
            active: Backlight.ready
            onMoved: v => Backlight.set(v)
        }
        Text {
            id: percent
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            width: Math.ceil(full.advanceWidth)
            horizontalAlignment: Text.AlignRight
            text: Backlight.ready ? Backlight.percent + "%" : ""
            color: Theme.foreground
            font: full.font
        }
    }

    Item {
        visible: root.hasNight
        width: root.width
        height: root.rowHeight
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: nightName.text
            color: Theme.foreground
            font: nightName.font
        }
        Text {
            anchors { right: nightSwitch.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
            visible: NightLight.on
            text: NightLight.kelvin + "K"
            color: Theme.dim
            font: nightName.font
        }
        PanelSwitch {
            id: nightSwitch
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            on: NightLight.on
            onFlipped: NightLight.flip()
        }
    }

    // The buttons beside the name where there is room, else under it.
    Item {
        id: profileRow
        visible: root.profiles.length > 0
        readonly property real buttonsWidth: {
            let w = 0;
            for (const c of buttons.children)
                if (c.slot !== undefined) w += c.width + buttons.spacing;
            return w - buttons.spacing;
        }
        readonly property bool beside: root.nameWidth + buttonsWidth <= root.width
        width: root.width
        height: beside ? root.rowHeight : root.rowHeight + buttons.height + 4
        Text {
            height: root.rowHeight
            verticalAlignment: Text.AlignVCenter
            text: profileName.text
            color: Theme.foreground
            font: profileName.font
        }
        Flow {
            id: buttons
            x: profileRow.beside ? profileRow.width - width : 0
            y: profileRow.beside ? Math.round((root.rowHeight - height) / 2) : root.rowHeight
            width: profileRow.beside ? Math.ceil(profileRow.buttonsWidth) : profileRow.width
            spacing: Theme.controlGap
            Repeater {
                model: root.profiles
                PanelButton {
                    required property var modelData
                    panel: root.panel
                    label: modelData.label
                    chosen: Profiles.current === modelData.id
                    onPressed: Profiles.use(modelData.id)
                }
            }
        }
    }

    Text {
        visible: root.heldBack !== "" && root.profiles.length > 0
        width: root.width
        wrapMode: Text.WordWrap
        text: root.heldBack
        color: Theme.dim
        font.family: Theme.font
        font.pixelSize: Theme.fontSize - 1
    }

    Repeater {
        model: root.drives
        // Its name and size, Open and Eject beside them, and under them
        // where it is mounted, or what is being done or went wrong: two
        // lines always, so nothing below moves.
        Item {
            id: driveRow
            required property var modelData
            readonly property var now: Drives.drive(modelData.key)
            readonly property bool gone: driveRow.now === null
            readonly property string doing: Drives.busy[modelData.key] ?? ""
            readonly property string wrong: Drives.trouble[modelData.key] ?? ""
            width: root.width
            height: 2 * root.rowHeight
            opacity: driveRow.gone ? 0.45 : 1

            Text {
                id: driveName
                width: Math.min(implicitWidth, driveButtons.x - 10 - driveSize.implicitWidth - 8)
                height: root.rowHeight
                verticalAlignment: Text.AlignVCenter
                text: driveRow.modelData.label
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: Theme.foreground
                font.family: Theme.font
                font.pixelSize: Theme.fontSize
            }
            Text {
                id: driveSize
                anchors { left: driveName.right; leftMargin: 8 }
                height: root.rowHeight
                verticalAlignment: Text.AlignVCenter
                text: driveRow.modelData.size
                color: Theme.dim
                font.family: Theme.font
                font.pixelSize: Theme.fontSize - 1
            }
            Text {
                y: root.rowHeight
                width: parent.width
                height: root.rowHeight
                verticalAlignment: Text.AlignVCenter
                text: driveRow.gone ? "Unplugged"
                    : driveRow.doing !== "" ? driveRow.doing
                    : driveRow.wrong !== "" ? driveRow.wrong
                    : driveRow.now.mounted !== "" ? driveRow.now.mounted : "Not mounted"
                textFormat: Text.PlainText
                elide: Text.ElideMiddle
                color: driveRow.wrong !== "" && driveRow.doing === "" && !driveRow.gone ? Theme.red : Theme.dim
                font.family: Theme.font
                font.pixelSize: Theme.fontSize - 1
            }
            Row {
                id: driveButtons
                anchors.right: parent.right
                height: root.rowHeight
                spacing: Theme.controlGap
                PanelButton {
                    anchors.verticalCenter: parent.verticalCenter
                    panel: root.panel
                    inRow: true
                    label: "Open"
                    active: !driveRow.gone && driveRow.doing === ""
                    onPressed: Drives.mount(driveRow.modelData.key, true, false)
                }
                PanelButton {
                    anchors.verticalCenter: parent.verticalCenter
                    panel: root.panel
                    inRow: true
                    label: driveRow.modelData.canEject ? "Eject" : "Unmount"
                    present: driveRow.modelData.canEject || driveRow.modelData.mounted !== ""
                    active: !driveRow.gone && driveRow.doing === ""
                            && (driveRow.now.canEject || driveRow.now.mounted !== "")
                    onPressed: Drives.eject(driveRow.modelData.key)
                }
            }
        }
    }
}
