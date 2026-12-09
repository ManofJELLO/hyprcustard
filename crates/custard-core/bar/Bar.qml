import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland

PanelWindow {
    id: bar

    required property var modelData
    required property var launcher
    required property var powerMenu
    required property var notes
    screen: modelData

    // The buttons call these; say so at once if either is missing, rather
    // than only when a button is clicked.
    Component.onCompleted: {
        if (!bar.launcher || !bar.powerMenu || !bar.notes)
            console.error("Bar.qml: the bar was given no launcher, power menu or notifications");
    }

    // Room around the box for its shadow: a neumorphic or neubrutal shadow
    // reaches further than the flat one.
    readonly property int pad: Config.shaped ? Theme.floatReach(Theme.depth) + 1 : 4
    // The spaces set on the Bar page are measured to the box itself. On the
    // screen's side the shadow's room comes out of that space, and a shadow
    // with no room there runs off the screen.
    readonly property int edgeRoom: Math.min(pad, Config.edgeMargin)
    readonly property int sideRoom: Math.min(pad, Config.sideMargin)

    anchors { top: !Config.bottom; bottom: Config.bottom; left: true; right: true }
    margins {
        top: Config.bottom ? 0 : Config.edgeMargin - edgeRoom
        bottom: Config.bottom ? Config.edgeMargin - edgeRoom : 0
        left: Config.sideMargin - sideRoom
        right: Config.sideMargin - sideRoom
    }
    // The box with its shadow's room on both sides.
    implicitHeight: edgeRoom + Config.height + pad
    // Windows are kept clear of the box and the gap set for them, not of the
    // shadow's room, which lies over them...
    exclusiveZone: edgeRoom + Config.height + Config.windowGap
    // ...and lets clicks through to them: only the box takes the pointer.
    mask: Region { item: box }
    color: "transparent"
    WlrLayershell.layer: WlrLayer.Top
    WlrLayershell.namespace: "quickshell"

    Item {
        id: box
        anchors {
            fill: parent
            leftMargin: bar.sideRoom
            rightMargin: bar.sideRoom
            topMargin: Config.bottom ? bar.pad : bar.edgeRoom
            bottomMargin: Config.bottom ? bar.edgeRoom : bar.pad
        }

        // A soft shadow drawn outside the box only, so the translucent
        // background is not darkened from underneath.
        Repeater {
            model: Config.shaped ? [] : [0.55, 0.3, 0.14, 0.05]
            delegate: Rectangle {
                required property real modelData
                required property int index
                anchors.fill: parent
                anchors.margins: -(index + 1)
                radius: 2 + index + 1
                color: "transparent"
                border.width: 1
                border.color: Qt.rgba(Theme.shadow.r, Theme.shadow.g, Theme.shadow.b, modelData)
            }
        }

        Rectangle {
            visible: !Config.shaped
            anchors.fill: parent
            radius: 2
            color: Theme.background
        }

        Neu {
            floating: true
            visible: Config.shaped
            anchors.fill: parent
            radius: 8
        }

        RowLayout {
            anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
            // Inside neubrutalism's outline.
            anchors.margins: Config.brutal ? Theme.inkWidth : 0
            spacing: 0
            LauncherModule { shown: Config.has("launcher"); launcher: bar.launcher }
            ClockModule { shown: Config.has("clock") }
            WorkspacesModule { shown: Config.has("workspaces"); screen: bar.screen }
        }

        WindowModule {
            anchors.centerIn: parent
            height: parent.height
            shown: Config.has("window")
        }

        // Anchored on the right, so a module changing width moves only the
        // ones to its left. The two that come and go (what is playing, and
        // tray icons) are therefore at the far left; the rest keep their
        // place and reserve the width of their widest text.
        RowLayout {
            anchors { right: parent.right; top: parent.top; bottom: parent.bottom }
            anchors.margins: Config.brutal ? Theme.inkWidth : 0
            spacing: 0
            MediaModule { shown: Config.has("media") }
            TrayModule { bar: bar; shown: Config.has("tray") }
            VolumeModule { shown: Config.has("volume") }
            BrightnessModule { shown: Config.has("brightness") }
            NightLightModule { shown: Config.has("night_light") }
            BluetoothModule { shown: Config.has("bluetooth") }
            NetworkModule { shown: Config.has("network") }
            // The green edge opens the system group, so it goes on whichever
            // of these four shows first, not on CPU alone.
            CpuModule {
                id: cpuMod
                shown: Config.has("cpu")
                edgeLeft: 3; padLeft: 16.5; edgeColor: Theme.green
            }
            MemoryModule {
                id: memMod
                readonly property bool leads: !cpuMod.visible
                shown: Config.has("memory")
                edgeLeft: leads ? 3 : 0; padLeft: leads ? 16.5 : 11; edgeColor: Theme.green
            }
            TempModule {
                id: cpuTempMod
                readonly property bool leads: !cpuMod.visible && !memMod.visible
                kind: "cpu"; glyph: 0xf050f; shown: Config.has("cpu_temp")
                edgeLeft: leads ? 3 : 0; padLeft: leads ? 16.5 : 11; edgeColor: Theme.green
            }
            TempModule {
                readonly property bool leads: !cpuMod.visible && !memMod.visible && !cpuTempMod.visible
                kind: "gpu"; glyph: 0xf08ae; shown: Config.has("gpu_temp")
                edgeLeft: leads ? 3 : 0; padLeft: leads ? 16.5 : 11; edgeColor: Theme.green
            }
            ProfileModule { shown: Config.has("power_profile") }
            BatteryModule { shown: Config.has("battery") }
            NotesModule { shown: Config.has("notifications"); center: bar.notes }
            PowerModule { shown: Config.has("power"); menu: bar.powerMenu }
        }
    }
}
