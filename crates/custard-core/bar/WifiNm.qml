import QtQuick
import Quickshell
import Quickshell.Networking

// WifiBackend's NetworkManager half, through Quickshell's own Networking.
// Kept in a file of its own and loaded only when NetworkManager is running:
// Quickshell's Networking logs an error on any machine without it.
Scope {
    id: nm

    // While the wireless panel is open: scan.
    property bool active: false

    readonly property bool here: Networking.backend === NetworkBackendType.NetworkManager
    readonly property var device: nm.here
        ? Networking.devices.values.find(d => d.type === DeviceType.Wifi) ?? null : null
    readonly property var nets: nm.device ? nm.device.networks.values : []
    readonly property bool enabled: Networking.wifiEnabled
    readonly property bool blocked: !Networking.wifiHardwareEnabled
    readonly property bool scanning: !!nm.device && nm.device.scannerEnabled
    readonly property var list: nm.nets.filter(n => n && n.name !== "").map(n => ({
        key: n.name,
        name: n.name,
        secure: n.security !== WifiSecurityType.Open && n.security !== WifiSecurityType.Owe,
        enterprise: [WifiSecurityType.Wpa2Eap, WifiSecurityType.WpaEap, WifiSecurityType.Wpa3SuiteB192,
                     WifiSecurityType.DynamicWep, WifiSecurityType.Leap].indexOf(n.security) >= 0,
        signal: Math.max(0, Math.min(1, n.signalStrength)),
        known: n.known,
        connected: n.connected,
        busy: n.stateChanging || n.state === ConnectionState.Connecting
    }))

    // What went wrong, and that the network asked for is joined.
    signal failed(string why)
    signal joined()

    property var watching: null
    function find(key) { return nm.nets.find(n => n && n.name === key) ?? null; }

    function setEnabled(on) { Networking.wifiEnabled = on; }
    function connect(key, psk) {
        const n = nm.find(key);
        if (!n)
            return;
        nm.watching = n;
        if (psk !== "")
            n.connectWithPsk(psk);
        else
            n.connect();
    }
    function disconnect(key) {
        const n = nm.find(key);
        if (n)
            n.disconnect();
    }
    function forget(key) {
        const n = nm.find(key);
        if (n)
            n.forget();
    }

    Binding {
        when: !!nm.device
        target: nm.device
        property: "scannerEnabled"
        value: nm.active
    }
    Connections {
        target: nm.watching
        ignoreUnknownSignals: true
        function onConnectionFailed(reason) {
            nm.failed(ConnectionFailReason.toString(reason).toLowerCase());
        }
        function onConnectedChanged() {
            if (nm.watching && nm.watching.connected)
                nm.joined();
        }
    }
}
