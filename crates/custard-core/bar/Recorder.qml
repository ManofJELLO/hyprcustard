pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io

// Screen recordings with wf-recorder: the focused screen, or an area picked
// with slurp, into the Keys page's folder, with the sound the computer plays
// when the Keys page says so. The same key stops it, as does the bar's
// recording mark; a notification says where it went.
//
// wf-recorder finishes its file on SIGINT, but only once one more frame
// comes: a still screen sends none. So after asking it to stop, every
// screen gets a moment's 1-pixel window (shell.qml), which is a frame.
Singleton {
    id: root

    readonly property bool active: rec.running
    property date started: new Date()
    property string file: ""
    property bool stopping: false
    property bool nudging: false

    // `area` picks one with slurp first. Either stops one that runs.
    function toggle(area) {
        if (rec.running) {
            root.stop();
            return;
        }
        if (picker.running)
            return;
        if (area)
            picker.running = true;
        else
            root.start("");
    }

    function start(geometry) {
        const dir = Config.recordings;
        root.file = dir + "/Recording " + Qt.formatDateTime(new Date(), "yyyy-MM-dd HH.mm.ss") + ".mp4";
        let args = ["-f", root.file];
        // Always one screen or area: with neither, wf-recorder asks which
        // screen on stdin when there are several.
        const screen = Hyprland.focusedMonitor ? Hyprland.focusedMonitor.name
                     : (Quickshell.screens.length > 0 ? Quickshell.screens[0].name : "");
        if (geometry !== "")
            args.push("-g", geometry);
        else if (screen !== "")
            args.push("-o", screen);
        // What the computer plays, rather than the microphone.
        if (Config.recordAudio)
            args.push("--audio=@DEFAULT_MONITOR@");
        rec.command = ["sh", "-c", 'mkdir -p "$1" && shift && exec wf-recorder "$@" </dev/null', "sh", dir].concat(args);
        root.stopping = false;
        root.started = new Date();
        rec.running = true;
    }

    function stop() {
        if (!rec.running || root.stopping)
            return;
        root.stopping = true;
        rec.signal(2);
        nudge.restart();
        giveUp.restart();
    }

    function notify(summary, body, urgency) {
        Quickshell.execDetached(["busctl", "--user", "call", "--", "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify",
            "susssasa{sv}i", "Recording", "0", "media-record", summary, body, "0", "1",
            "urgency", "y", String(urgency), "-1"]);
    }

    function home(path) {
        const h = Quickshell.env("HOME") || "";
        return h !== "" && path.startsWith(h + "/") ? "~" + path.slice(h.length) : path;
    }

    Process {
        id: picker
        command: ["slurp"]
        stdout: StdioCollector {
            id: picked
        }
        // Escape in slurp ends it with nothing picked: nothing to record.
        onExited: code => {
            const g = picked.text.trim();
            if (code === 0 && g !== "")
                root.start(g);
        }
    }

    Process {
        id: rec
        stderr: StdioCollector {
            id: said
        }
        onExited: code => {
            nudge.stop();
            giveUp.stop();
            root.nudging = false;
            const asked = root.stopping;
            root.stopping = false;
            if (asked || code === 0) {
                root.notify("Recording saved", root.home(root.file), 0);
            } else {
                const lines = said.text.trim().split("\n").filter(l => l.trim() !== "");
                root.notify("Recording failed", lines.length ? lines[lines.length - 1] : "wf-recorder stopped", 1);
            }
        }
    }

    // A frame on every screen, until wf-recorder has finished the file.
    Timer {
        id: nudge
        interval: 300
        repeat: true
        onTriggered: root.nudging = !root.nudging
    }
    // It never takes this long; stop it harder rather than leave it running.
    Timer {
        id: giveUp
        interval: 8000
        onTriggered: rec.signal(15)
    }
}
