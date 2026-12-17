pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// The machine's readings: CPU load, memory in use, and the CPU's and GPU's
// temperatures. One reader for every bar and the notification panel, and each
// reads only while something shows it (Need).
Singleton {
    id: root

    // How many things show each reading, by its id.
    property var wanted: ({})
    function take(id) { root.count(id, 1); }
    function drop(id) { root.count(id, -1); }
    function count(id, by) {
        const next = Object.assign({}, root.wanted);
        next[id] = Math.max(0, (next[id] ?? 0) + by);
        root.wanted = next;
    }
    function wants(id) { return (root.wanted[id] ?? 0) > 0; }

    // 0 to 100.
    property real cpu: 0
    property var lastCpu: null
    property int threads: 0
    property int memory: 0
    property real memoryUsed: 0
    property real memoryTotal: 0
    readonly property TempReader cpuTemp: cpuReader
    readonly property TempReader gpuTemp: gpuReader

    TempReader { id: cpuReader; kind: "cpu"; on: root.wants("cpu_temp") }
    TempReader { id: gpuReader; kind: "gpu"; on: root.wants("gpu_temp") }

    function temp(id) { return id === "gpu_temp" ? root.gpuTemp : root.cpuTemp; }

    // A reading by its id: its name, what it says, how full its meter is
    // (0 to 1), whether it is high, and more about it.
    function name(id) {
        return { cpu: "CPU load", memory: "Memory", cpu_temp: "CPU temperature",
                 gpu_temp: "GPU temperature" }[id] ?? "";
    }
    function reading(id) {
        return id === "cpu" ? Math.round(root.cpu) + "%"
             : id === "memory" ? root.memory + "%"
             : id === "cpu_temp" || id === "gpu_temp" ? root.temp(id).reading : "";
    }
    function level(id) {
        return id === "cpu" ? root.cpu / 100
             : id === "memory" ? root.memory / 100
             : id === "cpu_temp" || id === "gpu_temp" ? Math.max(0, root.temp(id).celsius) / 100 : 0;
    }
    // A busy processor is doing its work; a hot one or full memory is not.
    function high(id) {
        return id === "memory" ? root.memory >= 90
             : id === "cpu_temp" || id === "gpu_temp" ? root.temp(id).celsius >= 90 : false;
    }
    function detail(id) {
        return id === "cpu" ? (root.threads > 0 ? root.threads + (root.threads === 1 ? " thread" : " threads") : "")
             : id === "memory" ? root.memoryUsed.toFixed(1) + " of " + root.memoryTotal.toFixed(1) + " GiB"
             : id === "cpu_temp" || id === "gpu_temp"
               ? (root.temp(id).asleep ? "asleep, and left so" : root.temp(id).sensor) : "";
    }
    // Whether this machine has it; yes until that is known.
    function there(id) {
        return id === "cpu_temp" || id === "gpu_temp" ? root.temp(id).there : true;
    }

    FileView {
        id: stat
        path: "/proc/stat"
        onLoaded: {
            const all = text().split("\n");
            root.threads = all.filter(l => /^cpu\d/.test(l)).length;
            const f = all[0].trim().split(/\s+/).slice(1, 9).map(Number);
            const idle = f[3] + f[4];
            const total = f.reduce((a, b) => a + b, 0);
            if (root.lastCpu) {
                const dt = total - root.lastCpu.total;
                root.cpu = dt > 0 ? Math.max(0, 100 * (dt - (idle - root.lastCpu.idle)) / dt) : 0;
            }
            root.lastCpu = { total: total, idle: idle };
        }
    }
    FileView {
        id: meminfo
        path: "/proc/meminfo"
        onLoaded: {
            const t = text();
            const kb = key => Number((t.match(new RegExp("^" + key + ":\\s+(\\d+)", "m")) ?? [0, 0])[1]);
            const total = kb("MemTotal"), avail = kb("MemAvailable");
            if (total > 0) {
                root.memory = Math.round((total - avail) / total * 100);
                root.memoryUsed = (total - avail) / 1048576;
                root.memoryTotal = total / 1048576;
            }
        }
    }

    Timer {
        interval: 1000
        running: root.wants("cpu")
        repeat: true
        triggeredOnStart: true
        onTriggered: stat.reload()
    }
    Timer {
        interval: 1000
        running: root.wants("memory")
        repeat: true
        triggeredOnStart: true
        onTriggered: meminfo.reload()
    }
}
