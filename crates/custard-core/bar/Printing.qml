pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// The user's print jobs, from CUPS, through the app's own small program
// (custard-watch --print-jobs): it prints a line each time they change, and
// sleeps while nothing prints. It also sends the notifications about a
// printer that needs something. Only while the bar shows notifications, and
// not where there is no CUPS.
Singleton {
    id: root

    readonly property bool on: Config.notifications && Config.printStatus && Config.watcher !== ""
    // [{ id, name, printer, status, trouble, printing, over }], oldest
    // first. One that is over stays a while, for a list that is open.
    property var jobs: []
    readonly property var going: root.jobs.filter(j => !j.over)
    readonly property bool printing: root.going.some(j => j.printing)

    signal started()

    function job(id) {
        return root.jobs.find(j => j.id === id) ?? null;
    }
    function cancel(id) {
        if (watcher.running)
            watcher.write("cancel " + id + "\n");
    }

    readonly property var command: root.on
        ? [Config.watcher, "--print-jobs"].concat(Config.printDone ? ["--print-done"] : []) : []
    // Once the settings have settled: they are read a piece at a time.
    onCommandChanged: {
        watcher.running = false;
        again.restart();
    }
    Component.onCompleted: again.restart()
    Timer {
        id: again
        interval: 300
        onTriggered: {
            if (!root.on) {
                root.jobs = [];
                return;
            }
            watcher.command = root.command;
            watcher.running = true;
        }
    }

    Process {
        id: watcher
        stdinEnabled: true
        stdout: SplitParser {
            onRead: line => {
                let next;
                try {
                    next = JSON.parse(line).jobs ?? [];
                } catch (e) {
                    return;
                }
                const fresh = next.some(j => !j.over && !root.job(j.id));
                root.jobs = next;
                if (fresh)
                    root.started();
            }
        }
    }
}
