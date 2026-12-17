import QtQuick

// The machine's own settings at the top of the notification panel: the
// screen's brightness, the night light and the power profile, each where
// the machine has it. Which are there is settled when the panel opens
// (take), so nothing in it moves while it is open.
Column {
    id: root

    property var panel: null
    // While the panel is open, what is shown is kept up to date.
    property bool live: false

    // Any of them, as the machine is known so far.
    readonly property bool any: Backlight.folder !== "" || NightLight.found || Profiles.found

    property bool hasLight: false
    property bool hasNight: false
    property var profiles: []
    property string heldBack: ""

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
}
