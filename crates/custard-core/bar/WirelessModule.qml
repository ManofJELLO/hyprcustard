import QtQuick
import Quickshell
import Quickshell.Bluetooth

// Wi-Fi (or the wired network) and Bluetooth in one mark (WirelessMark):
// the arcs are the network's signal, the corner star Bluetooth, blue while
// a device is connected. Click opens the wireless panel under it.
// The network is read by Link.
Module {
    id: wl

    // The wireless panel, and where the bar sits, to open the panel under this.
    property var panel: null
    property real barLeft: 0
    property var barScreen: null

    readonly property string kind: Link.kind
    readonly property string ifname: Link.ifname
    readonly property string ssid: Link.ssid
    readonly property int strength: Link.strength
    readonly property string address: Link.address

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
}
