import QtQuick
import Quickshell
import Quickshell.Bluetooth
import Quickshell.Io

// Wi-Fi (or the wired network) and Bluetooth in one mark (WirelessMark):
// the arcs are the network's signal, the corner star Bluetooth, blue while
// a device is connected. Click opens the wireless panel under it.
//
// The network is read from the default
// route, so it works whatever runs the network: NetworkManager, iwd,
// systemd-networkd.
Module {
    id: wl

    // The wireless panel, and where the bar sits, to open the panel under this.
    property var panel: null
    property real barLeft: 0
    property var barScreen: null

    property string kind: "none"
    property string ifname: ""
    property string ssid: ""
    property int strength: 0
    property string address: ""

    readonly property var adapter: Bluetooth.defaultAdapter
    readonly property bool btOn: adapter !== null && adapter.enabled
    readonly property var btConnected: adapter ? adapter.devices.values.filter(d => d.connected) : []

    // A Wi-Fi radio turned off, as the panel's backend knows it.
    readonly property bool wifiOff: !!wl.panel && wl.panel.wifi.kind !== "" && !wl.panel.wifi.enabled

    text: Config.glyphs ? "" : (kind === "wifi" ? "Wi-Fi" : kind === "ethernet" ? "Wired" : "Offline")
          + (btConnected.length > 0 ? " · BT " + btConnected.length : "")
    minText: Config.glyphs ? "" : "Offline · BT 9"
    icon: Config.glyphs ? dust : null
    iconGap: 0
    // As far from the next mark as the volume is from this one.
    padRight: Theme.modulePad - (wl.iconItem?.overhang ?? 0)

    Component {
        id: dust
        WirelessMark {
            mode: wl.kind === "wifi" ? "wifi" : wl.kind === "ethernet" ? "wired" : wl.wifiOff ? "off" : "offline"
            // Three bands: under a third, under two thirds, and above.
            level: wl.strength >= 67 ? 3 : wl.strength >= 34 ? 2 : wl.strength > 0 ? 1 : 0
            bluetooth: !wl.btOn ? "none" : wl.btConnected.length > 0 ? "connected" : "on"
            size: Math.min(Math.round(Theme.fontSize * 1.45), Config.height - 8)
        }
    }

    tooltip: (kind === "wifi" ? "Wi-Fi: " + (ssid !== "" ? ssid + ", " : "") + strength + "%"
              : kind === "ethernet" ? "Wired: " + ifname + "  " + address
              : wl.wifiOff ? "Wi-Fi is off" : "Not connected")
             + "\n" + (adapter === null ? "No Bluetooth adapter"
                       : !btOn ? "Bluetooth is off"
                       : btConnected.length > 0 ? "Bluetooth: " + btConnected.map(d => d.name).join(", ")
                       : "Bluetooth is on")
             + (wl.panel ? "\nClick for Wi-Fi and Bluetooth" : "")

    buttons: Qt.LeftButton
    onClicked: {
        if (!wl.panel)
            return;
        wl.dismissTooltip();
        wl.panel.toggleAt(wl.barScreen, wl.barLeft + wl.mapToItem(null, wl.width / 2, 0).x);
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
                    ssid=$(nmcli -t -f active,ssid dev wifi 2>/dev/null | sed -n 's/^yes://p' | head -n1)
                fi
                if [ -z "$ssid" ] && command -v iwctl >/dev/null 2>&1; then
                    ssid=$(iwctl station "$dev" show 2>/dev/null | sed 's/\\x1b\\[[0-9;]*m//g' \\
                        | sed -n 's/^ *Connected network  *//p' | sed 's/ *$//')
                fi
                if [ -z "$ssid" ] && command -v iw >/dev/null 2>&1; then
                    ssid=$(iw dev "$dev" link 2>/dev/null | sed -n 's/^[[:space:]]*SSID: //p')
                fi
                level=$(awk -v d="$dev:" '$1 == d { gsub(/\\./, "", $4); print $4 }' /proc/net/wireless)
                printf 'wifi\\t%s\\t%s\\t%s\\t%s\\n' "$dev" "$addr" "$ssid" "$level"
            else
                printf 'ethernet\\t%s\\t%s\\n' "$dev" "$addr"
            fi
        `]
        stdout: StdioCollector {
            onStreamFinished: {
                const f = text.trim().split("\t");
                wl.kind = f[0] || "none";
                wl.ifname = f[1] ?? "";
                wl.address = f[2] ?? "";
                wl.ssid = f[3] ?? "";
                // -90 dBm is 0%, -45 dBm is 100%.
                const dbm = Number(f[4]);
                wl.strength = isNaN(dbm) || f[4] === undefined || f[4] === "" ? 0
                    : Math.max(0, Math.min(100, Math.round((dbm + 90) / 45 * 100)));
            }
        }
    }

    Timer {
        // Sooner while the panel is open, so a new connection shows.
        interval: wl.panel && wl.panel.open ? 2000 : 5000
        running: wl.shown
        repeat: true
        triggeredOnStart: true
        onTriggered: probe.running = true
    }
}
