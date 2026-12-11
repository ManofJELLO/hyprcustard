import QtQuick
import Quickshell.Services.UPower

// The laptop's battery: its charge, and whether it is charging. The text
// turns yellow at 20% and red at 10% while on battery. A machine without
// a laptop battery hides it, once UPower has had a moment to answer.
Module {
    id: bat

    readonly property var device: UPower.displayDevice
    readonly property bool present: device !== null && device.ready && device.isLaptopBattery
    // UPower answers over D-Bus after the bar starts; until then the module
    // keeps its place, so finding a battery moves nothing.
    property bool settled: false
    Timer {
        interval: 3000
        running: true
        onTriggered: bat.settled = true
    }

    readonly property real level: {
        if (!present)
            return 0;
        const v = device.energyCapacity > 0 ? device.energy / device.energyCapacity : device.percentage;
        return Math.max(0, Math.min(1, v));
    }
    readonly property int percent: Math.round(level * 100)
    readonly property int state: present ? device.state : UPowerDeviceState.Unknown
    readonly property bool charging: state === UPowerDeviceState.Charging
                                     || state === UPowerDeviceState.PendingCharge
    readonly property bool full: state === UPowerDeviceState.FullyCharged
    readonly property bool draining: present && !charging && !full && UPower.onBattery

    // battery-10 … battery-90 are one codepoint apart; battery is full.
    readonly property int glyph: charging ? 0xf0084
                               : percent <= 5 && draining ? 0xf0083
                               : percent >= 95 ? 0xf0079
                               : 0xf007a + Math.max(0, Math.min(8, Math.round(percent / 10) - 1))

    visible: shown && (present || !settled)
    text: !present ? (Config.glyphs ? "– " + String.fromCodePoint(0xf0091) : "Bat –")
          : Config.glyphs ? percent + "% " + String.fromCodePoint(glyph)
          : "Bat " + percent + "%" + (charging ? "+" : "")
    textAlign: "right"
    minText: Config.glyphs ? "100% " + String.fromCodePoint(0xf0079) : "Bat 100%+"
    textColor: draining && percent <= 10 ? Theme.red
             : draining && percent <= 20 ? Theme.yellow
             : Theme.foreground

    function duration(seconds) {
        const m = Math.round(seconds / 60);
        if (m < 60)
            return m + " min";
        return Math.floor(m / 60) + " h " + (m % 60) + " min";
    }
    tooltip: {
        if (!present)
            return "No battery found";
        let s = full ? "Fully charged"
              : charging ? "Charging" + (device.timeToFull > 0 ? ", full in " + duration(device.timeToFull) : "")
              : draining ? "On battery" + (device.timeToEmpty > 0 ? ", " + duration(device.timeToEmpty) + " left" : "")
              : "Plugged in, not charging";
        if (Math.abs(device.changeRate) > 0.05)
            s += "\n" + Math.abs(device.changeRate).toFixed(1) + " W";
        if (device.healthSupported && device.healthPercentage > 0)
            s += "\nHealth " + Math.round(device.healthPercentage) + "%";
        return s;
    }
}
