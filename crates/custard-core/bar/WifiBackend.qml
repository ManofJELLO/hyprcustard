import QtQuick
import Quickshell
import Quickshell.Io

// Wi-Fi for the wireless panel, through whichever service runs it:
// NetworkManager, the most common, through Quickshell's own Networking; or
// iwd on its own, through its D-Bus interface (busctl, which comes with
// systemd) and custard-watch for a new network's password, which it reads
// from its standard input: on a command line, anyone could read it. With
// neither, `kind` is empty and the panel offers the Wi-Fi app the Bar page
// found.
//
// Both give the same list: [{ key, name, secure, enterprise, signal (0 to
// 1), known, connected, busy }], connected first, then saved, then by
// signal.
Scope {
    id: wifi

    // While the wireless panel is open: scan, and keep the list fresh.
    // Closed, nothing here runs but for the one read that finds out what
    // runs the Wi-Fi and whether it is on, and that again when the network
    // goes.
    property bool active: false
    // The list was read, or could not be.
    signal listed()

    readonly property bool nmHere: !!wifi.nm && wifi.nm.here
    readonly property string kind: nmHere ? "networkmanager" : iwd.found ? "iwd" : ""
    readonly property bool enabled: nmHere ? wifi.nm.enabled : iwd.powered
    // Off by a hardware switch or rfkill, which no click here can undo.
    readonly property bool blocked: nmHere && wifi.nm.blocked
    readonly property bool scanning: nmHere ? wifi.nm.scanning : iwd.scanning
    readonly property var networks: nmHere ? wifi.order(wifi.nm.list) : iwd.list
    // What went wrong with the last thing asked for, for the panel to say.
    property string error: ""
    // The network being connected to, until it is or it fails.
    property string pending: ""

    function setEnabled(on) {
        wifi.error = "";
        if (wifi.nmHere)
            wifi.nm.setEnabled(on);
        else
            iwd.run(["busctl", "set-property", "net.connman.iwd", iwd.device, "net.connman.iwd.Device",
                     "Powered", "b", on ? "true" : "false"]);
    }
    // Read the list now; `listed` says when it is in. NetworkManager's is
    // kept up to date by Quickshell.
    function read() {
        if (wifi.nmHere)
            wifi.listed();
        else
            iwd.refresh();
    }
    function scan() {
        if (!wifi.nmHere && iwd.device !== "")
            iwd.run(["busctl", "call", "net.connman.iwd", iwd.device, "net.connman.iwd.Station", "Scan"], { quiet: true });
    }
    // Connect to the network `key` names; `psk` is its password, for one
    // that is secured and not saved yet.
    function connect(key, psk) {
        wifi.error = "";
        wifi.pending = key;
        if (wifi.nmHere) {
            wifi.nm.connect(key, psk);
            return;
        }
        if (!iwd.list.some(x => x.key === key)) {
            wifi.error = "Could not connect: the network is gone";
            wifi.pending = "";
            return;
        }
        if (psk !== "")
            iwd.run(["sh", "-c", '[ -x "$1" ] || set -- custard-watch "$2"; exec "$1" --wifi-join "$2"',
                     "sh", Config.watcher, key], { joins: key, secret: psk });
        else
            iwd.run(["busctl", "--timeout=60", "call", "net.connman.iwd", key, "net.connman.iwd.Network", "Connect"],
                    { joins: key });
    }
    function disconnect(key) {
        wifi.error = "";
        if (wifi.nmHere) {
            wifi.nm.disconnect(key);
        } else {
            iwd.run(["busctl", "call", "net.connman.iwd", iwd.device, "net.connman.iwd.Station", "Disconnect"]);
        }
    }
    // Forget a saved network: its password goes, and it is not joined again
    // by itself.
    function forget(key) {
        wifi.error = "";
        if (wifi.nmHere) {
            wifi.nm.forget(key);
        } else {
            const k = iwd.knownPath[key];
            if (k)
                iwd.run(["busctl", "call", "net.connman.iwd", k, "net.connman.iwd.KnownNetwork", "Forget"]);
        }
    }

    function order(list) {
        return list.slice().sort((a, b) => (b.connected - a.connected) || (b.known - a.known)
                                           || (b.signal - a.signal) || a.name.localeCompare(b.name));
    }

    // --- NetworkManager -----------------------------------------------------
    // Loaded only when it runs (WifiNm.qml says why).
    property bool nmRunning: false
    LazyLoader {
        id: nmLoader
        active: wifi.nmRunning
        source: "WifiNm.qml"
    }
    readonly property var nm: nmLoader.item
    Binding {
        when: !!wifi.nm
        target: wifi.nm
        property: "active"
        value: wifi.active
    }
    Connections {
        target: wifi.nm
        ignoreUnknownSignals: true
        function onFailed(why) {
            wifi.error = "Could not connect to " + wifi.pending + ": " + why;
            wifi.pending = "";
        }
        function onJoined() { wifi.pending = ""; }
    }
    Process {
        id: nmProbe
        command: ["busctl", "call", "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                  "NameHasOwner", "s", "org.freedesktop.NetworkManager"]
        stdout: StdioCollector { onStreamFinished: wifi.nmRunning = text.trim() === "b true" }
    }
    Component.onCompleted: {
        nmProbe.running = true;
        iwd.refresh();
    }
    // Off the network: because its radio was turned off, or not.
    Connections {
        target: Link
        function onChecked() {
            if (Link.kind === "none")
                iwd.refresh();
        }
    }

    // --- iwd ------------------------------------------------------------------
    QtObject {
        id: iwd
        property bool found: false
        property bool powered: false
        property bool scanning: false
        property string device: ""
        property string ifname: ""
        property var list: []
        // Saved networks' own objects, by network, for Forget.
        property var knownPath: ({})
        // Networks as last read, before their signal is known.
        property var read: []

        // The network last joined, until the list is read after it.
        property string joined: ""

        // What is asked for while something else is still being done, in
        // order: a click is never lost to a scan or a slow connection.
        property var queue: []

        // `how`: `quiet` for what nobody asked for, which says nothing when
        // it fails and is skipped when something is running; `joins`, the
        // network it connects to; `secret`, a line for its standard input.
        function run(command, how) {
            const job = Object.assign({ command: command, quiet: false, joins: "", secret: "" }, how || {});
            if (!act.running && iwd.queue.length === 0)
                iwd.start(job);
            else if (!job.quiet)
                iwd.queue = iwd.queue.concat([job]);
        }
        function next() {
            if (act.running || iwd.queue.length === 0)
                return;
            const job = iwd.queue[0];
            iwd.queue = iwd.queue.slice(1);
            iwd.start(job);
        }
        function start(job) {
            act.quiet = job.quiet;
            act.joins = job.joins;
            act.secret = job.secret;
            act.command = job.command;
            act.running = true;
        }

        function readObjects(text) {
            let all = {};
            try {
                all = JSON.parse(text).data[0];
            } catch (e) {
                iwd.found = false;
                wifi.listed();
                return;
            }
            const v = (o, k) => o && o[k] ? o[k].data : undefined;
            let dev = "";
            for (const path in all) {
                const d = all[path]["net.connman.iwd.Device"];
                if (d && v(d, "Mode") === "station" && (dev === "" || v(d, "Powered"))) {
                    dev = path;
                    iwd.ifname = v(d, "Name") || "";
                    iwd.powered = !!v(d, "Powered");
                }
            }
            iwd.found = dev !== "";
            iwd.device = dev;
            const st = dev !== "" ? all[dev]["net.connman.iwd.Station"] : null;
            iwd.scanning = !!v(st, "Scanning");
            const known = {};
            const nets = [];
            for (const path in all) {
                const n = all[path]["net.connman.iwd.Network"];
                if (!n || v(n, "Device") !== dev)
                    continue;
                const type = v(n, "Type") || "open";
                const kn = v(n, "KnownNetwork");
                if (kn)
                    known[path] = kn;
                nets.push({
                    key: path,
                    name: v(n, "Name") || "",
                    secure: type !== "open",
                    enterprise: type === "8021x",
                    signal: 0,
                    known: !!kn,
                    connected: !!v(n, "Connected"),
                    busy: false
                });
            }
            iwd.knownPath = known;
            iwd.read = nets;
            if (dev !== "" && st) {
                signals.command = ["busctl", "--json=short", "call", "net.connman.iwd", dev,
                                   "net.connman.iwd.Station", "GetOrderedNetworks"];
                signals.running = true;
            } else {
                iwd.list = [];
                wifi.listed();
            }
        }

        function readSignals(text) {
            const by = {};
            try {
                for (const [path, dbm] of JSON.parse(text).data[0])
                    by[path] = dbm / 100;
            } catch (e) {}
            // Joined, or it was and is not any more: the wait is over.
            if (wifi.pending !== "" && (iwd.joined === wifi.pending
                                        || iwd.read.some(n => n.key === wifi.pending && n.connected)))
                wifi.pending = "";
            iwd.joined = "";
            // -90 dBm is nothing, -45 dBm full.
            iwd.list = wifi.order(iwd.read.filter(n => n.name !== "").map(n => Object.assign({}, n, {
                signal: by[n.key] === undefined ? 0 : Math.max(0, Math.min(1, (by[n.key] + 90) / 45)),
                busy: n.key === wifi.pending && !n.connected
            })));
            wifi.listed();
        }

        function refresh() {
            if (!objects.running && !wifi.nmHere)
                objects.running = true;
        }
    }

    Process {
        id: objects
        command: ["busctl", "--json=short", "call", "net.connman.iwd", "/",
                  "org.freedesktop.DBus.ObjectManager", "GetManagedObjects"]
        stdout: StdioCollector { onStreamFinished: iwd.readObjects(text) }
        // Not there at all: busctl fails and prints nothing.
        onExited: code => { if (code !== 0) iwd.found = false; }
    }
    Process {
        id: signals
        stdout: StdioCollector { onStreamFinished: iwd.readSignals(text) }
    }
    Process {
        id: act
        property bool quiet: false
        property string joins: ""
        property string secret: ""
        stdinEnabled: true
        onStarted: {
            if (act.secret !== "")
                act.write(act.secret + "\n");
            act.secret = "";
        }
        stderr: StdioCollector { id: actErr }
        onExited: code => {
            if (code !== 0 && !act.quiet) {
                const why = actErr.text.trim().split("\n").pop() || "it failed";
                wifi.error = (act.joins !== "" ? "Could not connect: " : "") + why;
                // Another may have been asked for since.
                if (wifi.pending === act.joins)
                    wifi.pending = "";
            }
            if (code === 0 && act.joins !== "")
                iwd.joined = act.joins;
            iwd.refresh();
            // Not from inside its own end.
            Qt.callLater(iwd.next);
        }
    }
    // Fresh every few seconds, while the panel is open.
    Timer {
        interval: 3000
        running: !wifi.nmHere && wifi.active
        repeat: true
        onTriggered: iwd.refresh()
    }
    onActiveChanged: {
        if (wifi.active) {
            wifi.error = "";
            nmProbe.running = true;
            iwd.refresh();
            wifi.scan();
        }
    }
}
