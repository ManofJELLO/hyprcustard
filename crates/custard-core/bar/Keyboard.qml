pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io

// The keyboard layout in use, from Hyprland: the main keyboard's layouts
// (input.kb_layout, or its own from the Input page's per-keyboard settings)
// and which of them is active. Read again whenever Hyprland says the layout
// or the config changed.
Singleton {
    id: root

    readonly property bool on: Config.has("keyboard")
    // Short names, as kb_layout lists them: us, de, fr.
    property var codes: []
    property int index: 0
    // What xkb calls the active one: English (US).
    property string name: ""
    readonly property bool several: root.codes.length > 1
    readonly property string code: String(root.codes[root.index] || "").toUpperCase()

    property bool again: false
    function read() {
        if (!root.on)
            return;
        if (reader.running)
            root.again = true;
        else
            reader.running = true;
    }

    function take(text) {
        let d;
        try { d = JSON.parse(text); } catch (e) { return; }
        const kbs = d.keyboards || [];
        const kb = kbs.find(k => k.main) || kbs[0];
        if (!kb)
            return;
        root.codes = String(kb.layout || "").split(",").map(s => s.trim()).filter(s => s !== "");
        root.index = kb.active_layout_index || 0;
        root.name = kb.active_keymap || "";
    }

    // The main keyboard, the one typed on last; back for a right-click.
    function next(back) {
        switcher.command = ["hyprctl", "switchxkblayout", "current", back ? "prev" : "next"];
        switcher.running = true;
    }

    Process {
        id: reader
        command: ["hyprctl", "devices", "-j"]
        stdout: StdioCollector {
            onStreamFinished: root.take(this.text)
        }
        onExited: {
            if (root.again) {
                root.again = false;
                Qt.callLater(root.read);
            }
        }
    }
    Process { id: switcher }

    Connections {
        target: Hyprland
        function onRawEvent(event) {
            if (event.name === "activelayout" || event.name === "configreloaded")
                root.read();
        }
    }

    onOnChanged: root.read()
    Component.onCompleted: root.read()
}
