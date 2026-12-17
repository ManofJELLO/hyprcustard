pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// The screen's backlight, as laptop.sh finds it: its level, read every two
// seconds while a panel shows it so keys that change it show there too. It is
// set through brightnessctl when installed, else through logind, which lets
// the user's own session set it. Never below 1%, so the screen never goes
// black.
Singleton {
    id: light

    // How many things show it.
    property int watchers: 0
    property bool searched: false
    property string folder: ""
    property string device: ""
    property string how: ""
    property int max: 0
    property int raw: 0
    // Where it is being taken, not yet set.
    property int wanted: -1
    // A read just after setting it may still give the old level.
    property double heldUntil: 0
    // Steps asked for before the level was known, or while what is known of
    // it is old.
    property int waiting: 0
    property double readAt: 0

    readonly property bool ready: max > 0 && known
    property bool known: false
    readonly property int percent: max > 0 ? Math.round((wanted >= 0 ? wanted : raw) * 100 / max) : 0

    // A step brighter (1) or dimmer (-1).
    function step(way) {
        const old = light.watchers === 0 && light.wanted < 0 && Date.now() - light.readAt > 3000;
        if (!light.ready || old) {
            light.waiting += way;
            light.search();
            if (light.folder !== "")
                level.reload();
            return;
        }
        const by = Math.max(1, Math.round(light.max * 0.05));
        const from = light.wanted >= 0 ? light.wanted : light.raw;
        const floor = Math.max(1, Math.ceil(light.max * 0.01));
        light.wanted = Math.max(floor, Math.min(light.max, from + way * by));
        apply.restart();
    }
    // To a part of its full brightness, 0 to 1, as a slider is dragged.
    function set(part) {
        if (!light.ready)
            return;
        const floor = Math.max(1, Math.ceil(light.max * 0.01));
        light.wanted = Math.max(floor, Math.min(light.max, Math.round(light.max * part)));
        // Not put off by the next move, so the screen follows the drag.
        if (!apply.running)
            apply.start();
    }
    function settle() {
        if (!light.ready || light.waiting === 0)
            return;
        const way = light.waiting > 0 ? 1 : -1;
        light.waiting = 0;
        light.step(way);
    }
    onReadyChanged: light.settle()

    // Many steps become one change.
    Timer {
        id: apply
        interval: 60
        onTriggered: {
            if (light.wanted < 0)
                return;
            const v = String(light.wanted);
            const argv = light.how === "brightnessctl"
                ? ["brightnessctl", "-q", "-d", light.device, "set", v]
                : ["busctl", "call", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto",
                   "org.freedesktop.login1.Session", "SetBrightness", "ssu", "backlight", light.device, v];
            Quickshell.execDetached(argv);
            light.raw = light.wanted;
            light.wanted = -1;
            light.heldUntil = Date.now() + 1000;
            light.readAt = Date.now();
        }
    }

    function search() {
        if (!light.searched && !finder.running)
            finder.running = true;
    }
    onWatchersChanged: {
        if (light.watchers > 0) {
            light.search();
            if (light.folder !== "")
                level.reload();
        }
    }

    Process {
        id: finder
        command: ["sh", Quickshell.shellPath("laptop.sh"), "backlight"]
        stdout: StdioCollector {
            onStreamFinished: {
                const f = text.split("\n")[0].split("\t");
                if (f.length >= 3 && f[0] !== "") {
                    light.folder = f[0];
                    light.device = f[1];
                    light.how = f[2];
                } else {
                    light.waiting = 0;
                }
                light.searched = true;
            }
        }
    }

    FileView {
        id: maxFile
        path: light.folder !== "" ? light.folder + "/max_brightness" : ""
        printErrors: false
        onLoaded: light.max = parseInt(text()) || 0
    }

    FileView {
        id: level
        path: light.folder !== "" ? light.folder + "/brightness" : ""
        printErrors: false
        onLoaded: {
            const v = parseInt(text());
            if (!isNaN(v) && Date.now() >= light.heldUntil) {
                light.raw = v;
                light.readAt = Date.now();
                light.known = true;
            }
            light.settle();
        }
    }

    Timer {
        interval: 2000
        running: light.watchers > 0 && light.folder !== ""
        repeat: true
        onTriggered: level.reload()
    }
}
