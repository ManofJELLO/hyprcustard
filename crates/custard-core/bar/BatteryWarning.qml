pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.UPower

// The low battery warning: a notification when the laptop's battery is low,
// and an urgent one that stays when it is nearly empty, which says what the
// machine does at the end. Both go by UPower's own levels (read from its
// config by hyprcustard), so the warning agrees with what UPower does. The
// notification is taken back once the laptop is plugged in.
//
// It is sent over D-Bus with busctl, to whatever shows notifications: the
// bar's own, or mako, dunst and the like. It runs whether or not the bar
// shows a Battery module.
Singleton {
    id: root

    readonly property var device: UPower.displayDevice
    readonly property bool present: device !== null && device.ready && device.isLaptopBattery
    readonly property bool on: Config.batteryWarning && root.present
    readonly property var policy: Config.batteryPolicy

    readonly property real percent: {
        if (!root.present)
            return 100;
        const v = root.device.energyCapacity > 0 ? root.device.energy / root.device.energyCapacity
                                                 : root.device.percentage;
        return Math.max(0, Math.min(1, v)) * 100;
    }
    readonly property bool draining: root.present && UPower.onBattery
                                     && root.device.state !== UPowerDeviceState.Charging
                                     && root.device.state !== UPowerDeviceState.PendingCharge
                                     && root.device.state !== UPowerDeviceState.FullyCharged

    // 0 fine, 1 low, 2 nearly empty.
    readonly property int stage: {
        if (!root.on || !root.draining)
            return 0;
        const p = root.policy;
        if (p.by_percent === false) {
            const t = root.device.timeToEmpty;
            if (!(t > 0))
                return 0;
            return t <= (p.time_critical ?? 300) ? 2 : t <= (p.time_low ?? 1200) ? 1 : 0;
        }
        return root.percent <= (p.critical ?? 5) ? 2 : root.percent <= (p.low ?? 20) ? 1 : 0;
    }
    // The most it has warned since the laptop was last plugged in: the
    // charge wobbling back over a level says nothing new.
    property int warned: 0
    // The notification up, to replace or take back. Not kept past a
    // restart: the bar's own notifications start counting again then, and
    // an old number could close someone else's.
    property int shownId: 0

    onStageChanged: root.check()
    onDrainingChanged: root.check()
    onOnChanged: root.check()
    Component.onCompleted: root.check()

    function check() {
        if (!root.on || !root.draining) {
            root.warned = 0;
            root.close();
        } else if (root.stage > root.warned) {
            root.warned = root.stage;
            root.send(root.stage);
        }
    }

    function duration(seconds) {
        const m = Math.round(seconds / 60);
        if (m < 60)
            return m + " min";
        return Math.floor(m / 60) + " h " + (m % 60) + " min";
    }

    // What UPower does when the battery runs out, in words.
    function end() {
        const a = root.policy.critical_action ?? "HybridSleep";
        const what = a === "PowerOff" ? "shuts down"
                   : a === "Suspend" ? "suspends"
                   : a === "Hibernate" || a === "HybridSleep" ? "hibernates, or shuts down if it cannot"
                   : "";
        if (what === "")
            return "";
        const at = root.policy.by_percent === false
            ? "with " + root.duration(root.policy.time_action ?? 120) + " left"
            : "at " + Math.round(root.policy.action ?? 2) + "%";
        return " " + at.charAt(0).toUpperCase() + at.slice(1) + " the laptop " + what + ".";
    }

    function send(stage) {
        root.closeWanted = false;
        // One at a time, so the second replaces the first by its number.
        if (sender.running) {
            root.pending = stage;
            return;
        }
        const t = root.device.timeToEmpty;
        const left = Math.round(root.percent) + "% left" + (t > 0 ? ", about " + root.duration(t) : "");
        const critical = stage >= 2;
        // `--` first: the timeout of -1 would be taken for an option.
        const argv = ["busctl", "--user", "call", "--", "org.freedesktop.Notifications",
                      "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify",
                      "susssasa{sv}i", "Battery", String(root.shownId),
                      critical ? "battery-caution" : "battery-low",
                      critical ? "Battery nearly empty" : "Battery low",
                      critical ? left + ". Plug it in now." + root.end() : left + ". Plug it in soon.",
                      "0", "1", "urgency", "y", critical ? "2" : "1",
                      // A nearly empty battery stays up until it is plugged in.
                      critical ? "0" : "-1"];
        sender.command = argv;
        sender.running = true;
    }
    property int pending: 0

    // Plugged in while the notification was still on its way: it is taken
    // back as soon as its number comes.
    property bool closeWanted: false
    function close() {
        root.pending = 0;
        if (root.shownId === 0) {
            root.closeWanted = sender.running;
            return;
        }
        Quickshell.execDetached(["busctl", "--user", "call", "org.freedesktop.Notifications",
                                 "/org/freedesktop/Notifications", "org.freedesktop.Notifications",
                                 "CloseNotification", "u", String(root.shownId)]);
        root.shownId = 0;
    }

    Process {
        id: sender
        // busctl answers `u 12`: the notification's number.
        stdout: StdioCollector {
            onStreamFinished: {
                const m = /^u (\d+)/.exec(text.trim());
                if (m)
                    root.shownId = parseInt(m[1]);
                if (root.closeWanted) {
                    root.closeWanted = false;
                    root.close();
                }
            }
        }
        onExited: {
            const stage = root.pending;
            root.pending = 0;
            if (stage > 0)
                Qt.callLater(() => root.send(stage));
        }
    }
}
