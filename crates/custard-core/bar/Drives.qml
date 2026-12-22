pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// USB sticks, memory cards and other drives to plug in, from udisks: each
// one's name, size and where it is mounted, to open or eject from the
// notification panel. One plugged in is mounted by itself when udisks says
// it should be (the drive's own hint), and a notification says it is ready.
//
// udisks is asked over D-Bus with busctl, its changes come from `udisksctl
// monitor`, and udisksctl mounts, unmounts and powers off, by udisks' own
// object paths. Nothing here asks for a password: udisks lets the person at
// the computer do these.
// Drives the system uses itself, and locked (encrypted) ones, are left out.
Singleton {
    id: root

    readonly property bool on: Config.drives
    // udisks answered.
    property bool found: false
    // [{ key, device, label, size, mounted, drive, canEject, auto }]: one per
    // file system on a drive to plug in.
    property var all: []
    // By key: what is being done to it ("Mounting", "Ejecting"), and the
    // last thing that went wrong.
    property var busy: ({})
    property var trouble: ({})

    function drive(key) {
        return root.all.find(d => d.key === key) ?? null;
    }

    // `ay` from busctl, a path ending in a nul, as text.
    function text(bytes) {
        if (!Array.isArray(bytes))
            return "";
        const s = String.fromCharCode(...bytes.filter(c => c !== 0));
        try {
            return decodeURIComponent(escape(s));
        } catch (e) {
            return s;
        }
    }
    function value(v) {
        return v !== undefined && v !== null && v.data !== undefined ? v.data : v;
    }
    function size(bytes) {
        const units = ["B", "KB", "MB", "GB", "TB"];
        let n = bytes, i = 0;
        while (n >= 1000 && i < units.length - 1) {
            n /= 1000;
            i++;
        }
        return (n >= 100 || i === 0 ? Math.round(n) : n.toFixed(1)) + " " + units[i];
    }

    function parse(json) {
        const objects = JSON.parse(json).data[0];
        const out = [];
        for (const path in objects) {
            const ifaces = objects[path];
            const block = ifaces["org.freedesktop.UDisks2.Block"];
            const fs = ifaces["org.freedesktop.UDisks2.Filesystem"];
            if (!block || !fs || root.value(block.HintIgnore) || root.value(block.HintSystem))
                continue;
            const drivePath = root.value(block.Drive);
            const drive = (objects[drivePath] ?? {})["org.freedesktop.UDisks2.Drive"];
            const named = drive ? (root.value(drive.Vendor) + " " + root.value(drive.Model)).trim() : "";
            const device = root.text(root.value(block.PreferredDevice)) || root.text(root.value(block.Device));
            const mounts = (root.value(fs.MountPoints) ?? []).map(root.text).filter(m => m !== "");
            out.push({
                key: path,
                device: device,
                label: root.value(block.IdLabel) || named || device,
                size: root.size(root.value(block.Size) ?? 0),
                mounted: mounts.length > 0 ? mounts[0] : "",
                drive: drivePath,
                canEject: !!drive && (root.value(drive.CanPowerOff) === true || root.value(drive.Ejectable) === true),
                auto: root.value(block.HintAuto) === true
            });
        }
        return out.sort((a, b) => a.device.localeCompare(b.device));
    }

    // The keys seen so far: a new one was just plugged in. None at the
    // first answer, so drives there at login are not mounted on their own.
    property var seen: null

    function take(list) {
        root.all = list;
        root.found = true;
        const was = root.seen;
        root.seen = list.map(d => d.key);
        if (was === null || !Config.driveAutomount)
            return;
        for (const d of list)
            if (!was.includes(d.key) && d.auto && d.mounted === "")
                root.mount(d.key, false, true);
    }

    // One at a time, in turn: a stick with two partitions mounts both.
    property var queue: []
    function run(key, doing, argv) {
        if (root.busy[key])
            return;
        root.busy = Object.assign({}, root.busy, { [key]: doing });
        root.trouble = Object.assign({}, root.trouble, { [key]: "" });
        root.queue = root.queue.concat([{ key: key, argv: argv }]);
        root.next();
    }
    function next() {
        if (doer.running || root.queue.length === 0)
            return;
        const job = root.queue[0];
        root.queue = root.queue.slice(1);
        doer.key = job.key;
        doer.command = job.argv;
        doer.running = true;
    }

    // udisksctl takes an object's path from after /org/freedesktop/UDisks2/.
    function short(path) {
        return path.replace(/^\/org\/freedesktop\/UDisks2\//, "");
    }

    // Mount it, and open it in the file manager when `open`; say so in a
    // notification when it was just plugged in (`fresh`). udisksctl answers
    // "Mounted /dev/sdb1 at /run/media/you/STICK".
    function mount(key, open, fresh) {
        const d = root.drive(key);
        if (!d)
            return;
        let script = 'p=$2; if [ -z "$p" ]; then out=$(udisksctl mount --no-user-interaction -p "$1") || exit; '
                     + 'p=${out#Mounted * at }; p=${p%.}; fi';
        if (fresh)
            script += '; busctl --user call -- org.freedesktop.Notifications /org/freedesktop/Notifications '
                      + 'org.freedesktop.Notifications Notify susssasa{sv}i Drives 0 drive-removable-media '
                      + '"$3 is ready" "$p" 0 1 urgency y 0 -1 >/dev/null';
        if (open)
            script += '; if command -v gio >/dev/null; then gio open "$p"; else xdg-open "$p"; fi';
        root.run(key, d.mounted === "" ? "Mounting" : "Opening",
                 ["sh", "-c", script, "sh", root.short(d.key), d.mounted, d.label]);
    }

    // Unmount every file system on its drive, then power it off where it
    // can be, so it can be pulled out.
    function eject(key) {
        const d = root.drive(key);
        if (!d)
            return;
        const same = d.drive !== "/" ? root.all.filter(o => o.drive === d.drive) : [d];
        const mounted = same.filter(o => o.mounted !== "").map(o => root.short(o.key));
        let script = 'for o in "$@"; do udisksctl unmount --no-user-interaction -p "$o" >/dev/null || exit; done';
        if (d.canEject)
            script += '; udisksctl power-off --no-user-interaction -p "$0" >/dev/null';
        root.run(key, d.canEject ? "Ejecting" : "Unmounting",
                 ["sh", "-c", script, root.short(d.drive)].concat(mounted));
    }

    // What went wrong, in a few words.
    function said(error) {
        if (/DeviceBusy|target is busy/.test(error))
            return "In use: close what has it open first";
        if (/NotAuthorized/.test(error))
            return "Not allowed without a password";
        const last = error.trim().split("\n").pop() ?? "";
        return last.split(": ").pop() || "That did not work";
    }

    Process {
        id: doer
        property string key: ""
        stderr: StdioCollector { id: errors }
        onExited: code => {
            root.busy = Object.assign({}, root.busy, { [doer.key]: "" });
            if (code !== 0)
                root.trouble = Object.assign({}, root.trouble, { [doer.key]: root.said(errors.text) });
            again.restart();
            Qt.callLater(root.next);
        }
    }

    Process {
        id: lister
        command: ["busctl", "--system", "--json=short", "call", "org.freedesktop.UDisks2",
                  "/org/freedesktop/UDisks2", "org.freedesktop.DBus.ObjectManager", "GetManagedObjects"]
        stdout: StdioCollector {
            onStreamFinished: {
                if (text.trim() === "")
                    return;
                try {
                    root.take(root.parse(text));
                } catch (e) {
                    console.warn("drives: " + e);
                }
            }
        }
        onExited: code => {
            if (code !== 0) {
                root.found = false;
                root.all = [];
            }
        }
    }

    // A change: asked again, once the burst of them is over.
    Timer {
        id: again
        interval: 250
        onTriggered: {
            if (root.on && !lister.running)
                lister.running = true;
        }
    }

    // Resting a while after `udisksctl monitor` ended, before it starts again.
    property bool resting: false
    Process {
        id: monitor
        command: ["udisksctl", "monitor"]
        running: root.on && !root.resting
        stdout: SplitParser {
            onRead: again.restart()
        }
        onStarted: again.restart()
        // Gone (udisks restarted, or is not there): try again in a while.
        onExited: {
            if (root.on) {
                root.resting = true;
                retry.restart();
            }
        }
    }
    Timer {
        id: retry
        interval: 15000
        onTriggered: root.resting = false
    }
    onOnChanged: {
        if (!root.on) {
            root.all = [];
            root.found = false;
            root.seen = null;
        }
    }
}
