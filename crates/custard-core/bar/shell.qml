//@ pragma UseQApplication
// hyprcustard's bar. hyprcustard writes this folder and rewrites it when it
// updates, so change the bar on its Bar page rather than here. To make the
// bar your own, copy the folder to another name under ~/.config/quickshell
// and start that one instead.
import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    // An update to hyprcustard brings new files for this bar. As it starts,
    // the bar asks hyprcustard to write them if they are older than it, and
    // to start the bar again on them; that is quick when they are not.
    // Detached, so it outlives the bar it restarts. It names this folder:
    // hyprcustard leaves a bar alone that is not the one it set up.
    Component.onCompleted: Quickshell.execDetached(["hyprcustard", "--update-bar",
                                                    Quickshell.shellDir])

    // One bar per chosen monitor, or on every monitor when none is chosen.
    // Variants rebuilds a bar when its monitor goes away and comes back.
    Variants {
        model: Quickshell.screens.filter(s => Config.monitors.length === 0
                                              || Config.monitors.indexOf(s.name) >= 0)
        // Named apart from the bar's own properties: inside Bar { }, a bare
        // `launcher` would be the bar's own (empty) property, not this one.
        delegate: Bar {
            launcher: launcherWindow
            powerMenu: powerWindow
            notes: noteCenter
            sound: soundWindow
            wireless: wirelessWindow
        }
    }

    // One of each, opened on the focused monitor or the one the Bar page names.
    Launcher { id: launcherWindow }
    PowerMenu { id: powerWindow }
    // Notifications, while the Bar page has them on: the server, the
    // popups and the list.
    NotificationCenter { id: noteCenter }
    // The low battery warning starts with the bar: a singleton runs only
    // once something reads it.
    readonly property bool batteryWarned: BatteryWarning.warned > 0
    // And the drives, so one plugged in is mounted with the panel closed.
    readonly property bool drivesFound: Drives.found
    readonly property bool keyboardLayouts: Keyboard.several
    // The sound panel, under the volume.
    SoundPanel { id: soundWindow }
    // Wi-Fi and Bluetooth, under the wireless mark.
    WirelessPanel { id: wirelessWindow }

    // Alt+Tab: the open windows as live pictures (the Keys page's Window
    // switcher key).
    Switcher { id: switcherWindow }

    // Super+Tab (the Keys page's Workspace overview key): every workspace
    // of the screen, with its windows live. `... call overview toggle`.
    Overview { id: overviewWindow }

    // The volume or the brightness, for a moment, as a key changes it.
    LevelPopup {
        id: levelWindow
        hushed: soundWindow.open
    }

    // `qs ipc -p <this folder> call launcher toggle`, and `... call power
    // toggle`: what a key binding runs.
    // `... call recorder screen` records the focused screen, `area` one
    // picked with slurp; either stops a recording that runs.
    IpcHandler {
        target: "recorder"
        function screen(): void { Recorder.toggle(false); }
        function area(): void { Recorder.toggle(true); }
        function stop(): void { Recorder.stop(); }
    }
    // A moment's frame on every screen, so wf-recorder can finish (see
    // Recorder.qml).
    Variants {
        model: Recorder.nudging ? Quickshell.screens : []
        PanelWindow {
            required property var modelData
            screen: modelData
            anchors.top: true
            anchors.left: true
            implicitWidth: 1
            implicitHeight: 1
            color: "transparent"
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.namespace: "hyprcustard-nudge"
            WlrLayershell.layer: WlrLayer.Overlay
        }
    }
    IpcHandler {
        target: "launcher"
        function toggle(): void { launcherWindow.toggle(); }
        function open(): void { launcherWindow.show(); }
        function close(): void { launcherWindow.hide(); }
        // Open with this already typed: `... call launcher search firefox`.
        function search(query: string): void { launcherWindow.showWith(query); }
    }
    // `... call clipboard toggle`: the launcher showing the clipboard
    // history, from cliphist.
    IpcHandler {
        target: "clipboard"
        function toggle(): void { launcherWindow.toggle("clips"); }
        function open(): void { launcherWindow.show("clips"); }
        function close(): void { launcherWindow.hide(); }
    }
    // `... call notifications toggle` opens or closes the list; `dnd` turns
    // do not disturb on or off; `clear` dismisses them all.
    IpcHandler {
        target: "notifications"
        function toggle(): void { noteCenter.togglePanel(); }
        function open(): void { noteCenter.openPanel(); }
        function close(): void { noteCenter.closePanel(); }
        function dnd(): void { noteCenter.toggleDnd(); }
        function clear(): void { noteCenter.clear(); }
    }
    // `... call sound toggle`: the sound panel, at the right of the focused
    // monitor.
    IpcHandler {
        target: "sound"
        function toggle(): void { soundWindow.toggleAt(Config.menuScreen(), -1); }
        function open(): void { soundWindow.showAt(Config.menuScreen(), -1); }
        function close(): void { soundWindow.hide(); }
    }
    // `... call wireless toggle`: the Wi-Fi and Bluetooth panel.
    IpcHandler {
        target: "wireless"
        function toggle(): void { wirelessWindow.toggleAt(Config.menuScreen(), -1); }
        function open(): void { wirelessWindow.showAt(Config.menuScreen(), -1); }
        function close(): void { wirelessWindow.hide(); }
    }
    // `... call system toggle`: the same panel with the hotkeys unfolded,
    // under the system stats.
    IpcHandler {
        target: "system"
        function toggle(): void { noteCenter.toggleHotkeys(); }
        function open(): void { noteCenter.openHotkeys(); }
        function close(): void { noteCenter.closePanel(); }
    }
    // `... call switcher next`, `prev`, `commit` or `cancel`: the window
    // switcher, as its keys work it.
    IpcHandler {
        target: "switcher"
        function next(): void { switcherWindow.next(); }
        function prev(): void { switcherWindow.prev(); }
        function commit(): void { switcherWindow.commit(); }
        function cancel(): void { switcherWindow.cancel(); }
    }
    // `... call brightness up` or `down`: the backlight, a step.
    IpcHandler {
        target: "brightness"
        function up(): void { levelWindow.brightness(1); }
        function down(): void { levelWindow.brightness(-1); }
    }
    // `... call media toggle`, `next` or `previous`: the player the bar
    // shows.
    IpcHandler {
        target: "media"
        function toggle(): void { Players.current?.togglePlaying(); }
        function next(): void { Players.current?.next(); }
        function previous(): void { Players.current?.previous(); }
    }
    IpcHandler {
        target: "power"
        function toggle(): void { powerWindow.toggle(); }
        function open(): void { powerWindow.show(); }
        function close(): void { powerWindow.hide(); }
    }
}
