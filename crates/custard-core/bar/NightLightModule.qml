import QtQuick
import Quickshell
import Quickshell.Io

// Night light, through hyprsunset: click to warm the screen to the Bar
// page's temperature, click again for its own colors. hyprsunset is started
// when it is not running yet, and left running after, so a schedule of the
// user's own (hyprsunset.conf) carries on.
//
// hyprsunset tells the temperature it was last given, even while its
// colors are off, so off is given as 6500K and then "identity": what it
// tells then reads back as off, after the bar restarts too. Asked every 15
// seconds, so a schedule's change shows.
Module {
    id: night

    property bool searched: false
    property bool found: false
    property bool running: false
    property int kelvin: 6500
    readonly property bool on: running && kelvin < 6500

    // Kept in place while it looks, so finding hyprsunset moves nothing.
    visible: shown && (!searched || found)
    text: Config.glyphs ? String.fromCodePoint(on ? 0xf0594 : 0xf05a8) : (on ? "Night" : "Day")
    minText: Config.glyphs ? "" : "Night"
    tooltip: on ? "Night light on, " + night.kelvin + "K\nClick to turn it off."
                : "Night light off\nClick to warm the screen to " + Config.nightLightTemperature + "K."

    buttons: found ? Qt.LeftButton : Qt.NoButton
    onClicked: {
        const k = String(Config.nightLightTemperature);
        if (night.on) {
            Quickshell.execDetached(["sh", "-c", "hyprctl hyprsunset temperature 6500 && hyprctl hyprsunset identity"]);
            night.kelvin = 6500;
        } else if (night.running) {
            Quickshell.execDetached(["hyprctl", "hyprsunset", "temperature", k]);
            night.kelvin = Config.nightLightTemperature;
        } else {
            Quickshell.execDetached(["hyprsunset", "-t", k]);
            night.running = true;
            night.kelvin = Config.nightLightTemperature;
        }
        ask.restart();
    }

    function search() {
        if (night.shown && !night.searched && !finder.running)
            finder.running = true;
    }
    onShownChanged: search()
    Component.onCompleted: search()

    Process {
        id: finder
        command: ["sh", Quickshell.shellPath("laptop.sh"), "sunset"]
        stdout: StdioCollector {
            onStreamFinished: {
                night.found = text.trim() === "yes";
                night.searched = true;
                if (night.found)
                    query.running = true;
            }
        }
    }

    // What hyprsunset was last told; it is not running when it does not
    // answer.
    Process {
        id: query
        command: ["hyprctl", "hyprsunset", "temperature"]
        stdout: StdioCollector {
            onStreamFinished: {
                const v = parseInt(text.trim());
                night.running = !isNaN(v) && /^\d+$/.test(text.trim());
                if (night.running)
                    night.kelvin = v;
            }
        }
    }

    // After a click, ask again once hyprsunset has had time to start.
    Timer {
        id: ask
        interval: 1500
        onTriggered: if (!query.running) query.running = true
    }

    Timer {
        interval: 15000
        running: night.shown && night.found
        repeat: true
        onTriggered: if (!query.running) query.running = true
    }
}
