pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// The network this machine is on, for the wireless mark of every bar: read
// from the default route, so it works whatever runs the network:
// NetworkManager, iwd, systemd-networkd.
//
// It is read when the kernel says a link or a route changed, not on a timer:
// between changes nothing is started. Only the signal's strength drifts by
// itself, and that is a file to read.
Singleton {
    id: root

    readonly property bool on: Config.has("wireless")

    // "wifi", "ethernet" or "none".
    property string kind: "none"
    property string ifname: ""
    property string ssid: ""
    property string address: ""
    // 0 to 100.
    property int strength: 0

    // Read again, after something changed.
    signal checked()

    function check() {
        // One already running may have read too early: again after it.
        if (probe.running)
            settle.start();
        else
            probe.running = true;
    }

    Process {
        id: probe
        command: ["sh", "-c", `
            dev=$(ip route show default 2>/dev/null | awk '{print $5; exit}')
            [ -z "$dev" ] && { echo none; exit; }
            addr=$(ip -4 -o addr show "$dev" 2>/dev/null | awk '{print $4; exit}')
            if [ -d "/sys/class/net/$dev/wireless" ]; then
                ssid=""
                if command -v nmcli >/dev/null 2>&1; then
                    ssid=$(nmcli -t -f active,ssid dev wifi list --rescan no 2>/dev/null \\
                        | sed -n 's/^yes://p' | head -n1)
                fi
                if [ -z "$ssid" ] && command -v iwctl >/dev/null 2>&1; then
                    ssid=$(iwctl station "$dev" show 2>/dev/null | sed 's/\\x1b\\[[0-9;]*m//g' \\
                        | sed -n 's/^ *Connected network  *//p' | sed 's/ *$//')
                fi
                if [ -z "$ssid" ] && command -v iw >/dev/null 2>&1; then
                    ssid=$(iw dev "$dev" link 2>/dev/null | sed -n 's/^[[:space:]]*SSID: //p')
                fi
                printf 'wifi\\t%s\\t%s\\t%s\\n' "$dev" "$addr" "$ssid"
            else
                printf 'ethernet\\t%s\\t%s\\n' "$dev" "$addr"
            fi
        `]
        stdout: StdioCollector {
            onStreamFinished: {
                const f = text.replace(/\n$/, "").split("\t");
                root.kind = f[0] || "none";
                root.ifname = f[1] ?? "";
                root.address = f[2] ?? "";
                root.ssid = f[3] ?? "";
                root.checked();
            }
        }
    }

    // Says a line for each change of a link or a route, for as long as the
    // mark is on the bar.
    Process {
        id: changes
        command: ["ip", "monitor", "link", "route"]
        property bool ended: false
        running: root.on && !changes.ended
        // What changed before it was listening, it never says: once more when
        // it is.
        onStarted: settle.restart()
        stdout: SplitParser { onRead: if (!settle.running) settle.start() }
        // It only ends when something goes wrong.
        onExited: if (root.on) { changes.ended = true; again.start(); }
    }
    Timer {
        id: again
        interval: 30000
        onTriggered: {
            changes.ended = false;
            if (root.on)
                root.check();
        }
    }
    // One change is several lines, over a moment.
    Timer {
        id: settle
        interval: 400
        onTriggered: root.check()
    }
    onOnChanged: if (root.on) root.check()
    Component.onCompleted: if (root.on) root.check()

    FileView {
        id: levels
        path: "/proc/net/wireless"
        printErrors: false
        onLoaded: {
            const line = text().split("\n").find(l => l.trim().startsWith(root.ifname + ":"));
            const dbm = line ? parseFloat(line.trim().split(/\s+/)[3]) : NaN;
            // -90 dBm is 0%, -45 dBm is 100%.
            root.strength = isNaN(dbm) ? 0 : Math.max(0, Math.min(100, Math.round((dbm + 90) / 45 * 100)));
        }
        onLoadFailed: root.strength = 0
    }
    onKindChanged: if (root.kind !== "wifi") root.strength = 0
    Timer {
        interval: 5000
        running: root.on && root.kind === "wifi"
        repeat: true
        triggeredOnStart: true
        onTriggered: levels.reload()
    }
}
