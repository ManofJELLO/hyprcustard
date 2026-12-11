import QtQuick
import Quickshell
import Quickshell.Io

// The screen's backlight, as laptop.sh finds it: its level, read every two
// seconds so keys that change it show here; scroll changes it by 5%. It is
// set through brightnessctl when installed, else through logind, which
// lets the user's own session set it. Never below 1%, so the screen never
// goes black. A machine without a backlight (a desktop's monitors) hides
// it.
Module {
    id: light

    property bool searched: false
    property string folder: ""
    property string device: ""
    property string how: ""
    property int max: 0
    property int raw: 0
    // Where scrolling has taken it, not yet set.
    property int wanted: -1
    // A read just after setting it may still give the old level.
    property double heldUntil: 0

    readonly property int percent: max > 0 ? Math.round((wanted >= 0 ? wanted : raw) * 100 / max) : 0
    readonly property var icons: [0xf00de, 0xf00df, 0xf00e0]

    // Kept in place while it looks, so finding a backlight moves nothing.
    visible: shown && (!searched || folder !== "")
    text: Config.glyphs ? percent + "% " + String.fromCodePoint(icons[Math.min(2, Math.floor(percent / 34))])
                        : "Light " + percent + "%"
    textAlign: "right"
    minText: Config.glyphs ? "100% " + String.fromCodePoint(icons[2]) : "Light 100%"
    tooltip: device !== "" ? "Screen brightness (" + device + ")\nScroll to change it." : "No backlight found"

    onScrolled: wheel => {
        if (light.max <= 0 || wheel.angleDelta.y === 0)
            return;
        const step = Math.max(1, Math.round(light.max * 0.05));
        const from = light.wanted >= 0 ? light.wanted : light.raw;
        const floor = Math.max(1, Math.ceil(light.max * 0.01));
        light.wanted = Math.max(floor, Math.min(light.max, from + (wheel.angleDelta.y > 0 ? step : -step)));
        apply.restart();
    }

    // Many wheel steps become one change.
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
        }
    }

    function search() {
        if (light.shown && !light.searched && !finder.running)
            finder.running = true;
    }
    onShownChanged: search()
    Component.onCompleted: search()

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
            if (!isNaN(v) && Date.now() >= light.heldUntil)
                light.raw = v;
        }
    }

    Timer {
        interval: 2000
        running: light.shown && light.folder !== ""
        repeat: true
        onTriggered: level.reload()
    }
}
