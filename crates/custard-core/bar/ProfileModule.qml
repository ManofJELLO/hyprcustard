import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.UPower

// The power profile: power saver, balanced or performance. Click for the
// next one. It needs a power profiles service (power-profiles-daemon or
// tuned-ppd), which laptop.sh looks for once, at start; without one it
// hides.
Module {
    id: prof

    property bool searched: false
    property bool found: false

    // Read only once the service is found, so a machine without one never
    // starts Quickshell's client for it.
    readonly property int profile: found ? PowerProfiles.profile : PowerProfile.Balanced
    readonly property var names: ["Power saver", "Balanced", "Performance"]
    readonly property var words: ["Saver", "Balanced", "Performance"]
    readonly property var glyphs: [0xf032a, 0xf05d1, 0xf14de]
    readonly property int index: profile === PowerProfile.PowerSaver ? 0
                               : profile === PowerProfile.Performance ? 2 : 1

    // Kept in place while it looks, so finding the service moves nothing.
    visible: shown && (!searched || found)
    text: Config.glyphs ? String.fromCodePoint(glyphs[index]) : words[index]
    minText: Config.glyphs ? "" : "Performance"
    tooltip: {
        let s = names[index] + "\nClick for the next power profile.";
        if (found && PowerProfiles.degradationReason !== PerformanceDegradationReason.None)
            s += "\nPerformance is held back: "
                 + PerformanceDegradationReason.toString(PowerProfiles.degradationReason);
        return s;
    }

    buttons: found ? Qt.LeftButton : Qt.NoButton
    onClicked: {
        const order = [PowerProfile.PowerSaver, PowerProfile.Balanced];
        if (PowerProfiles.hasPerformanceProfile)
            order.push(PowerProfile.Performance);
        const at = order.indexOf(prof.profile);
        PowerProfiles.profile = order[(at + 1) % order.length];
    }

    function search() {
        if (prof.shown && !prof.searched && !finder.running)
            finder.running = true;
    }
    onShownChanged: search()
    Component.onCompleted: search()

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
