pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// The night light, through hyprsunset: on, it warms the screen to the Bar
// page's temperature; off, the screen has its own colors. hyprsunset is
// started when it is not running yet, and left running after, so a schedule
// of the user's own (hyprsunset.conf) carries on.
//
// hyprsunset tells the temperature it was last given, even while its
// colors are off, so off is given as 6500K and then "identity": what it
// tells then reads back as off, after the bar restarts too. Asked every 15
// seconds while something shows it, so a schedule's change shows.
Singleton {
    id: night

    // How many things show it.
    property int watchers: 0
    property bool searched: false
    property bool found: false
    property bool running: false
    property int kelvin: 6500
    readonly property bool on: running && kelvin < 6500
    // An answer just after a change may still be the old one.
    property double heldUntil: 0

    function flip() {
        const k = String(Config.nightLightTemperature);
        if (night.on) {
            Quickshell.execDetached(["sh", "-c", "hyprctl hyprsunset temperature 6500 && hyprctl hyprsunset identity"]);
            night.kelvin = 6500;
        } else if (night.running) {
            Quickshell.execDetached(["hyprctl", "hyprsunset", "temperature", k]);
            night.kelvin = Config.nightLightTemperature;
        } else {
            Quickshell.execDetached(Config.inUnit(["hyprsunset", "-t", k]));
            night.running = true;
            night.kelvin = Config.nightLightTemperature;
        }
        night.heldUntil = Date.now() + 1000;
        again.restart();
    }

    function search() {
        if (!night.searched && !finder.running)
            finder.running = true;
    }
    function ask() {
        if (night.found && !query.running)
            query.running = true;
    }
    onWatchersChanged: {
        if (night.watchers > 0) {
            night.search();
            night.ask();
        }
    }

    Process {
        id: finder
        command: ["sh", Quickshell.shellPath("laptop.sh"), "sunset"]
        stdout: StdioCollector {
            onStreamFinished: {
                night.found = text.trim() === "yes";
                night.searched = true;
                night.ask();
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
                if (Date.now() < night.heldUntil)
                    return;
                const v = parseInt(text.trim());
                night.running = !isNaN(v) && /^\d+$/.test(text.trim());
                if (night.running)
                    night.kelvin = v;
            }
        }
    }

    // After a change, ask again once hyprsunset has had time to start.
    Timer {
        id: again
        interval: 1500
        onTriggered: night.ask()
    }

    Timer {
        interval: 15000
        running: night.watchers > 0 && night.found
        repeat: true
        onTriggered: night.ask()
    }
}
