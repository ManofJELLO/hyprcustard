pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.UPower

// The power profiles: power saver, balanced and, where the machine has it,
// performance. They need a power profiles service (power-profiles-daemon or
// tuned-ppd), which laptop.sh looks for once.
Singleton {
    id: prof

    property bool searched: false
    property bool found: false

    // Read only once the service is found, so a machine without one never
    // starts Quickshell's client for it.
    readonly property int current: found ? PowerProfiles.profile : PowerProfile.Balanced
    readonly property var all: {
        const list = [
            { id: PowerProfile.PowerSaver, label: "Saver" },
            { id: PowerProfile.Balanced, label: "Balanced" }
        ];
        if (found && PowerProfiles.hasPerformanceProfile)
            list.push({ id: PowerProfile.Performance, label: "Performance" });
        return list;
    }
    // Why performance is less than it should be, or nothing.
    readonly property string heldBack: found && PowerProfiles.degradationReason !== PerformanceDegradationReason.None
        ? "Performance is held back: " + PerformanceDegradationReason.toString(PowerProfiles.degradationReason) : ""

    function use(id) {
        if (prof.found)
            PowerProfiles.profile = id;
    }

    function search() {
        if (!prof.searched && !finder.running)
            finder.running = true;
    }

    Process {
        id: finder
        command: ["sh", Quickshell.shellPath("laptop.sh"), "profiles"]
        stdout: StdioCollector {
            onStreamFinished: {
                prof.found = text.trim() === "yes";
                prof.searched = true;
            }
        }
    }
}
