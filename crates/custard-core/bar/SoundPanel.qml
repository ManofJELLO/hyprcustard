import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Services.Pipewire
import Quickshell.Wayland
import Quickshell.Widgets

// The bar's sound panel, in the bar's style: the output and the input, each
// with its volume and a choice of device when there is more than one, a
// Bluetooth headset's headphones or headset switch, and the apps playing or
// recording, each with its own volume and, when there is more than one
// device, where it plays or what it records from. Right-click on
// the volume opens it under the volume (unless the Bar page has it run a
// mixer instead), and so does `qs ipc -p <this folder> call sound toggle`.
//
// Nothing moves under the pointer. The rows are what was there when it
// opened: a device or an app that turns up after is counted in the row at
// the bottom, which is always there, and shows when that row is clicked;
// one that goes stays in its place, dimmed, until the panel opens again.
// The window keeps the height it opened with, and the list scrolls only by
// wheel or drag.
PanelWindow {
    id: root

    property bool open: false
    property double clearedAt: 0
    // The middle of the volume module on its screen, or -1: the right side.
    property real atX: -1

    // The rows, as they were when the panel opened: [{ node }], and for an
    // app { node, sink, routed }: whether it plays to an output (or records
    // from one) rather than from an input, and whether there was more than
    // one device for it, so its row has the line that says which.
    property var outputs: []
    property var inputs: []
    property var apps: []
    // The Bluetooth audio devices' ids, as they were when it opened.
    property var btRows: []

    // Bluetooth audio devices and the two ways they can work, read with
    // pw-dump (Quickshell's PipeWire service has no card profiles):
    // [{ id, name, mode, phones, headset }], where `phones` and `headset`
    // are the best available profile of each kind ({ index, description })
    // or null. A profile with a microphone is the headset kind (HFP/HSP,
    // phone-call sound); one with only an output the headphones kind (A2DP,
    // full sound). Kept fresh while the panel is closed too, so it opens
    // with them already known.
    property var bluetooth: []

    Process {
        id: dump
        command: ["pw-dump"]
        stdout: StdioCollector {
            onStreamFinished: root.readDump(text)
        }
    }
    // PipeWire's devices change in bursts; read once they settle.
    Timer {
        id: dumpSoon
        interval: 400
        onTriggered: {
            if (!Config.soundPanel || !(Config.profileTools || Config.routeTools))
                return;
            // One already under way may have missed what changed.
            if (dump.running)
                dumpSoon.restart();
            else
                dump.running = true;
        }
    }
    onAudioChanged: dumpSoon.restart()
    Component.onCompleted: dumpSoon.restart()

    function readDump(text) {
        let all = [];
        try {
            all = JSON.parse(text);
        } catch (e) {
            return;
        }
        if (Config.routeTools)
            root.sendBack(all);
        const out = [];
        for (const o of all) {
            if (o.type !== "PipeWire:Interface:Device" || !o.info)
                continue;
            const p = o.info.props || {};
            if (p["device.api"] !== "bluez5" || p["media.class"] !== "Audio/Device")
                continue;
            const params = o.info.params || {};
            const best = { phones: null, headset: null };
            for (const prof of params.EnumProfile || []) {
                if (prof.available === "no")
                    continue;
                const kind = root.kindOf(prof);
                if (kind !== "" && (!best[kind] || prof.priority > best[kind].priority))
                    best[kind] = { index: prof.index, priority: prof.priority, description: prof.description || prof.name };
            }
            const active = (params.Profile || [])[0];
            out.push({
                id: o.id,
                // Never given to another device, as an id is.
                key: String(p["object.serial"] ?? o.id),
                name: p["device.description"] || p["device.alias"] || p["device.name"] || "Bluetooth headset",
                // Which kind is in use: "phones", "headset", or "" (off).
                mode: active ? root.kindOf(active) : "",
                phones: best.phones,
                headset: best.headset
            });
        }
        root.bluetooth = out;
    }

    // The names of the devices seen, by serial.
    property var serials: ({})
    // An app is sent to a device by its serial, and one that comes back (a
    // headset turned on again, or switched to its microphone and back) has a
    // new one, which WirePlumber matches with the app only the next time the
    // app plays. So send the apps still asking for the old one to the new.
    function sendBack(all) {
        const now = {}, devices = {};
        for (const o of all) {
            const p = o.type === "PipeWire:Interface:Node" && o.info ? o.info.props || {} : {};
            if (!/^Audio\/(Sink|Source|Duplex)/.test(p["media.class"] || "") || !p["node.name"])
                continue;
            now[p["object.serial"]] = p["node.name"];
            devices[p["node.name"]] = p["object.serial"];
        }
        const seen = Object.assign({}, root.serials, now);
        root.serials = seen;
        for (const o of all) {
            if (o.type !== "PipeWire:Interface:Metadata" || (o.props || {})["metadata.name"] !== "default")
                continue;
            for (const m of o.metadata || []) {
                const old = String(m.value);
                if (m.key !== "target.object" || now[old] !== undefined || seen[old] === undefined)
                    continue;
                const back = devices[seen[old]];
                if (back !== undefined)
                    root.ask(m.subject, back);
            }
        }
    }

    // A profile's kind, by the names PipeWire's Bluetooth support gives
    // them: a2dp-sink… and bap-sink… play only (headphones);
    // headset-head-unit… and the duplex ones have the microphone too
    // (headset). Its `classes` are no help here: a Bluetooth card's often
    // list nothing until the profile is in use. Others go by them.
    function kindOf(prof) {
        const name = String(prof.name || "");
        if (name === "off" || name === "")
            return "";
        if (/^headset-head-unit|duplex/.test(name))
            return "headset";
        if (/^(a2dp|bap)-sink/.test(name))
            return "phones";
        const classes = (prof.classes || []).slice(1).map(c => c[0]);
        if (classes.indexOf("Audio/Sink") < 0)
            return "";
        return classes.indexOf("Audio/Source") >= 0 ? "headset" : "phones";
    }

    function btOf(key) { return root.bluetooth.find(b => b.key === key) ?? null; }

    // Switch a device to a profile. Shown at once; pw-dump confirms it.
    function setProfile(id, index, mode) {
        Quickshell.execDetached(["wpctl", "set-profile", String(id), String(index)]);
        root.bluetooth = root.bluetooth.map(b => b.id === id ? Object.assign({}, b, { mode: mode }) : b);
        dumpSoon.restart();
    }

    // What was asked for each app, by its node's id: { object, node }, from
    // PipeWire's "target.object" and "target.node". WirePlumber goes by them,
    // and remembers an app's for the next time it plays. Followed while the
    // panel is open, since another mixer may change them too.
    property var targets: ({})
    property bool targetsRead: false
    Process {
        running: root.open && Config.routeTools
        command: ["pw-metadata", "-m"]
        onStarted: {
            root.targets = {};
            root.targetsRead = false;
        }
        stdout: SplitParser {
            onRead: line => root.readTarget(line)
        }
    }

    function readTarget(line) {
        root.targetsRead = true;
        const m = line.match(/^(update|remove): id:(\d+) (?:all keys|key:'([^']*)'(?: value:'(.*)' type:)?)/);
        if (!m)
            return;
        const key = { "target.object": "object", "target.node": "node" }[m[3]];
        if (m[3] !== undefined && !key)
            return;
        const all = Object.assign({}, root.targets);
        const one = Object.assign({}, all[m[2]]);
        if (m[1] === "update")
            one[key] = m[4];
        else if (key)
            delete one[key];
        if (m[1] === "remove" && !key)
            delete all[m[2]];
        else
            all[m[2]] = one;
        root.targets = all;
    }

    function isTrue(v) { return v === true || v === "true" || v === "1"; }
    // Whether an app's stream goes to an output, or listens to what one
    // plays (a visualizer, a screen recorder), rather than to an input.
    function toSink(n) {
        return (n.type & PwNodeType.AudioInStream) !== PwNodeType.AudioInStream
            || root.isTrue((n.properties || {})["stream.capture.sink"]);
    }
    function defaultOf(sink) { return sink ? Pipewire.defaultAudioSink : Pipewire.defaultAudioSource; }
    // An app may say that it is not to be moved.
    function movable(n) {
        const p = n.properties || {};
        return !root.isTrue(p["node.dont-move"]) && !root.isTrue(p["node.dont-reconnect"]);
    }

    // The device chosen for an app, or null: the default, which is also
    // where it goes while the chosen one is not there. As WirePlumber works
    // it out: what was asked for, else what the app itself asks for.
    function targetOf(n) {
        const p = n.properties || {};
        const asked = root.isTrue(p["node.dont-move"]) ? {} : (root.targets[n.id] || {});
        let want = asked.object, byId = false;
        if (want === undefined && asked.node !== undefined) {
            want = asked.node;
            byId = true;
        }
        if (want === undefined)
            want = p["target.object"];
        if (want === undefined) {
            want = p["node.target"];
            byId = true;
        }
        if (want === undefined || want === null || String(want) === "" || String(want) === "-1")
            return null;
        want = String(want);
        const all = root.devices(root.toSink(n));
        if (!/^\d+$/.test(want))
            return all.find(d => d.name === want) ?? null;
        return all.find(d => String(byId ? d.id : (d.properties || {})["object.serial"]) === want) ?? null;
    }

    // Send an app to a device, or back to the default (null), now and the
    // next time it plays. By the device's serial: WirePlumber saves the
    // choice only for one given so.
    function sendTo(n, device) {
        const serial = device ? (device.properties || {})["object.serial"] : -1;
        if (root.audio.indexOf(n) < 0 || serial === undefined)
            return;
        root.ask(n.id, serial);
    }
    function ask(id, serial) {
        Quickshell.execDetached(["pw-metadata", "--", String(id), "target.object", String(serial), "Spa:Id"]);
    }

    // Every audio node PipeWire has now.
    readonly property var audio: Pipewire.nodes.values.filter(n => n && n.audio)
    function devices(sink) { return root.audio.filter(n => !n.isStream && n.isSink === sink); }
    function streams() { return root.audio.filter(n => n.isStream); }
    // What turned up since the panel opened.
    readonly property int fresh: {
        // By the nodes themselves: PipeWire gives a gone one's id to the next.
        const seen = root.outputs.concat(root.inputs, root.apps).map(r => r.node);
        return root.audio.filter(n => seen.indexOf(n) < 0).length
             + root.bluetooth.filter(b => root.btRows.indexOf(b.key) < 0).length;
    }

    // Bound while the panel is open, so their names and volumes are known.
    // The apps are bound before it opens too: whether one listens to an
    // output, which decides if its row has a second line, is only known then.
    PwObjectTracker {
        objects: root.open || root.visible ? root.audio
               : Config.soundPanel && Config.routeTools ? root.streams() : []
    }

    readonly property int pad: Theme.panelRoom
    readonly property int gap: 14
    readonly property int rowHeight: Math.round(Theme.fontSize * 2.5)
    // An app's second line: where it plays.
    readonly property int routeHeight: Math.round(Theme.fontSize * 2)
    readonly property int labelHeight: Math.round(Theme.fontSize * 2.1)
    readonly property int sectionGap: 10
    readonly property int hintHeight: Math.round(Theme.fontSize * 1.7)
    readonly property int innerWidth: Math.round(Theme.fontSize * 32)
    readonly property int nameWidth: Math.round(Theme.fontSize * 13)
    readonly property int maxHeight: screen ? Math.round(screen.height * 0.8) : 700
    // Set when it opens, from the rows it opened with.
    property int frozenHeight: 200

    function sectionHeight(n) {
        return root.labelHeight + root.rowHeight + (n > 1 ? n * root.rowHeight : 0);
    }
    function btHeight(n) {
        return root.labelHeight + n * root.rowHeight + root.hintHeight;
    }
    function listHeight() {
        return root.sectionHeight(root.outputs.length) + root.sectionGap
             + (root.btRows.length > 0 ? root.btHeight(root.btRows.length) + root.sectionGap : 0)
             + root.sectionHeight(root.inputs.length) + root.sectionGap
             + root.labelHeight + Math.max(1, root.apps.length) * root.rowHeight
             + root.apps.filter(r => r.routed).length * root.routeHeight;
    }

    function toggleAt(screen, x) {
        if (open)
            hide();
        else
            showAt(screen, x);
    }

    function showAt(screen, x) {
        if (open || Date.now() - clearedAt < 300)
            return;
        root.screen = screen ?? Config.menuScreen();
        root.atX = x;
        root.take();
        open = true;
        dumpSoon.restart();
        keys.forceActiveFocus();
    }

    function hide() {
        open = false;
    }

    function take() {
        const rows = list => list.map(n => ({ node: n }));
        chooser.open = false;
        root.outputs = rows(root.devices(true));
        root.inputs = rows(root.devices(false));
        root.apps = root.streams().map(n => {
            const sink = root.toSink(n);
            return {
                node: n,
                sink: sink,
                routed: Config.routeTools && (sink ? root.outputs : root.inputs).length > 1
            };
        });
        root.btRows = root.bluetooth.map(b => b.key);
        root.frozenHeight = Math.min(root.maxHeight,
                                     2 * root.pad + 2 * root.gap + 2 * root.rowHeight + 8 + root.listHeight());
        list.contentY = 0;
    }

    function nameOf(n) {
        if (!n)
            return "";
        const p = n.properties || {};
        return p["application.name"] || n.description || n.nickname || n.name || "";
    }
    function mediaOf(n) {
        const p = n && n.properties ? n.properties : {};
        return p["media.name"] || "";
    }
    // Whether a stream is an app recording, rather than playing.
    function recording(n) {
        const p = n && n.properties ? n.properties : {};
        return String(p["media.class"] || "").startsWith("Stream/Input");
    }
    function iconOf(n) {
        const p = n && n.properties ? n.properties : {};
        const want = p["application.icon-name"] || p["application.process.binary"] || "";
        return want !== "" ? Quickshell.iconPath(want, true) : "";
    }

    visible: closer.shown
    Closing {
        id: closer
        open: root.open
    }
    color: "transparent"
    implicitWidth: 2 * pad + 2 * gap + innerWidth
    implicitHeight: frozenHeight
    // Kept out of the bar's space, so it opens under (or over) the bar.
    exclusionMode: ExclusionMode.Normal
    anchors {
        top: !Config.bottom
        bottom: Config.bottom
        left: true
    }
    margins {
        left: {
            const w = root.implicitWidth;
            const sw = root.screen ? root.screen.width : 1920;
            const room = Config.menuMargin;
            if (root.atX < 0)
                return Math.max(0, sw - w - room);
            return Math.max(room, Math.min(sw - w - room, Math.round(root.atX - w / 2)));
        }
    }
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "quickshell"
    // Blur behind the card alone, not its shadow.
    BlurArea {
        window: root
        on: Config.menuBlur
        item: panel.cardItem
        radius: panel.cardRadius
    }
    WlrLayershell.keyboardFocus: open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

    HyprlandFocusGrab {
        windows: [root]
        active: root.visible && root.open
        onCleared: {
            root.clearedAt = Date.now();
            root.hide();
        }
    }

    Item {
        id: keys
        focus: true
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Escape) {
                if (chooser.open)
                    chooser.open = false;
                else
                    root.hide();
                event.accepted = true;
            }
        }
    }

    // Mute: a small button in the style, chosen (pressed in, or lit in
    // neubrutalism) while muted.
    component MuteButton: Item {
        id: mute
        property var panel: null
        property bool muted: false
        property bool mic: false
        property bool active: true
        signal toggled()

        readonly property string label: Config.glyphs
            ? String.fromCodePoint(mute.mic ? (mute.muted ? 0xf036d : 0xf036c) : (mute.muted ? 0xf0581 : 0xf057e))
            : (mute.muted ? "Muted" : "Mute")

        width: Config.glyphs ? Math.round(mute.panel?.rowHeight * 0.78) : muteText.implicitWidth + 16
        height: Math.round(mute.panel?.rowHeight * 0.78)
        opacity: mute.active ? 1 : 0.45

        Rectangle {
            visible: !Config.shaped
            anchors.fill: parent
            radius: 2
            color: mute.muted ? Theme.glass(Theme.selection)
                 : muteHover.hovered ? Qt.rgba(Theme.selection.r, Theme.selection.g, Theme.selection.b,
                                               Config.opacity * 0.6)
                 : Theme.glass(Theme.hardBackground)
        }
        Neu {
            visible: Config.shaped
            anchors.fill: parent
            sunk: (mute.muted || muteHover.hovered) !== Theme.raiseChosen
            depth: Theme.depthSmall
            radius: 6
            lit: mute.muted
            tint: Theme.red
        }
        Text {
            id: muteText
            anchors.centerIn: parent
            text: mute.label
            color: mute.muted && Config.brutal ? Theme.ink : mute.muted ? Theme.red : Theme.foreground
            font.family: Theme.font
            font.pixelSize: Config.glyphs ? Theme.fontSize + 3 : Theme.fontSize - 1
        }
        HoverHandler {
            id: muteHover
            enabled: mute.active
            cursorShape: Qt.PointingHandCursor
        }
        TapHandler {
            enabled: mute.active
            onTapped: mute.toggled()
        }
    }

    // A node's mute, volume and percent, on one row.
    component VolumeRow: Item {
        id: vrow
        property var panel: null
        property var node: null
        property bool mic: false
        property bool active: true
        readonly property bool ready: vrow.active && !!vrow.node && !!vrow.node.audio
        readonly property real volume: vrow.ready ? vrow.node.audio.volume : 0
        readonly property bool muted: vrow.ready && vrow.node.audio.muted

        height: vrow.panel ? vrow.panel?.rowHeight : 0

        TextMetrics {
            id: vrowMetrics
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
            text: "100%"
        }

        MuteButton {
            id: muteButton
            panel: vrow.panel
            anchors { left: parent.left; verticalCenter: parent.verticalCenter }
            muted: vrow.muted
            mic: vrow.mic
            active: vrow.ready
            onToggled: if (vrow.ready) vrow.node.audio.muted = !vrow.node.audio.muted
        }
        SoundSlider {
            anchors {
                left: muteButton.right
                leftMargin: 10
                right: percent.left
                rightMargin: 10
                verticalCenter: parent.verticalCenter
            }
            value: vrow.volume
            active: vrow.ready
            tint: vrow.muted ? Theme.dim : Theme.aqua
            onMoved: v => {
                if (vrow.ready)
                    vrow.node.audio.volume = v;
            }
        }
        Text {
            id: percent
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            width: vrowMetrics.advanceWidth
            horizontalAlignment: Text.AlignRight
            text: vrow.ready ? Math.round(vrow.volume * 100) + "%" : ""
            color: vrow.muted ? Theme.dim : Theme.foreground
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
    }

    // One way a Bluetooth headset can work, as a button: chosen while it is
    // the one in use.
    component ModeButton: Item {
        id: mode
        property var panel: null
        property string label: ""
        property int glyph: 0
        property bool chosen: false
        property bool active: true
        signal picked()

        width: modeText.implicitWidth + 28
        height: Math.round((mode.panel?.rowHeight ?? 30) * 0.8)
        opacity: mode.active ? 1 : 0.45

        Rectangle {
            visible: !Config.shaped
            anchors.fill: parent
            radius: 2
            color: mode.chosen ? Theme.glass(Theme.selection)
                 : modeHover.hovered ? Qt.rgba(Theme.selection.r, Theme.selection.g, Theme.selection.b,
                                               Config.opacity * 0.6)
                 : Theme.glass(Theme.hardBackground)
        }
        Rectangle {
            visible: mode.chosen && !Config.shaped
            anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
            height: 2
            color: Theme.aqua
        }
        Neu {
            visible: Config.shaped
            anchors.fill: parent
            sunk: (mode.chosen || modeHover.hovered) !== Theme.raiseChosen
            depth: Theme.depthSmall
            radius: 6
            lit: mode.chosen
        }
        Text {
            id: modeText
            anchors.centerIn: parent
            text: (Config.glyphs && mode.glyph ? String.fromCodePoint(mode.glyph) + "  " : "") + mode.label
            color: mode.chosen && Config.brutal ? Theme.ink
                 : mode.chosen && Config.shaped ? Theme.aqua : Theme.foreground
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
        HoverHandler {
            id: modeHover
            enabled: mode.active && !mode.chosen
            cursorShape: Qt.PointingHandCursor
        }
        TapHandler {
            enabled: mode.active && !mode.chosen
            onTapped: mode.picked()
        }
    }

    // A Bluetooth headset: its name, when there are more than one, and its
    // headphones and headset buttons.
    component BtRow: Item {
        id: bt
        property var panel: null
        required property var modelData
        readonly property var dev: bt.panel?.btOf(bt.modelData) ?? null
        readonly property bool gone: !bt.dev
        property string kept: ""
        onDevChanged: if (bt.dev) bt.kept = bt.dev.name
        Component.onCompleted: if (bt.dev) bt.kept = bt.dev.name
        property bool named: true

        width: parent ? parent.width : 0
        height: bt.panel?.rowHeight ?? 0
        opacity: bt.gone ? 0.45 : 1

        Text {
            id: btName
            visible: bt.named || bt.gone
            anchors {
                left: parent.left
                right: modes.left
                rightMargin: 10
                verticalCenter: parent.verticalCenter
            }
            text: bt.kept + (bt.gone ? " (gone)" : "")
            elide: Text.ElideRight
            color: Theme.foreground
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
        Row {
            id: modes
            anchors {
                left: btName.visible ? undefined : parent.left
                right: btName.visible ? parent.right : undefined
                verticalCenter: parent.verticalCenter
            }
            spacing: Config.shaped ? 2 * Theme.reach(Theme.depthSmall) : 8
            ModeButton {
                panel: bt.panel
                visible: bt.gone || !!bt.dev.phones
                label: "Headphones"
                glyph: 0xf02cb
                active: !bt.gone
                chosen: !bt.gone && bt.dev.mode === "phones"
                onPicked: bt.panel.setProfile(bt.dev.id, bt.dev.phones.index, "phones")
            }
            ModeButton {
                panel: bt.panel
                visible: bt.gone || !!bt.dev.headset
                label: "Headset"
                glyph: 0xf02ce
                active: !bt.gone
                chosen: !bt.gone && bt.dev.mode === "headset"
                onPicked: bt.panel.setProfile(bt.dev.id, bt.dev.headset.index, "headset")
            }
        }
    }

    // A section's title, with its one device's name when it has only one.
    component Label: Text {
        id: lab
        property var panel: null
        height: lab.panel ? lab.panel?.labelHeight : 0
        verticalAlignment: Text.AlignBottom
        bottomPadding: 4
        elide: Text.ElideRight
        color: Theme.dim
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
        font.bold: true
    }

    // One of a section's devices, chosen when it is the default.
    component DeviceRow: SoundChoice {
        id: dev
        required property var modelData
        property bool sink: true
        readonly property var node: modelData.node
        property string kept: ""
        readonly property string live: dev.gone ? "" : dev.panel?.nameOf(dev.node)
        onLiveChanged: if (dev.live !== "") dev.kept = dev.live
        Component.onCompleted: dev.kept = dev.live

        label: dev.kept
        gone: !dev.panel || dev.panel.audio.indexOf(dev.node) < 0
        chosen: !dev.gone && dev.node === dev.panel.defaultOf(dev.sink)
        onPicked: {
            if (dev.chosen)
                return;
            if (dev.sink)
                Pipewire.preferredDefaultAudioSink = dev.node;
            else
                Pipewire.preferredDefaultAudioSource = dev.node;
        }
    }

    // Where an app plays, or what it records from, as the second line of its
    // row: a click opens the list to choose from.
    component RouteLine: Item {
        id: route
        property var panel: null
        property var node: null
        property bool sink: true
        property bool gone: false
        // Its list is open.
        property bool open: false
        // An app that may not be moved: its line only says where it is, by
        // what it is linked to, since it stays there when the default changes.
        readonly property bool plain: !route.gone && !route.panel?.movable(route.node)
        // (Not PwNodeLinkTracker: it takes an app for a device, and finds none.)
        readonly property var linked: {
            const l = route.plain ? Pipewire.linkGroups.values.find(g => g && (g.source === route.node
                                                                              || g.target === route.node)) : null;
            return !l ? null : l.source === route.node ? l.target : l.source;
        }
        readonly property var target: route.gone ? null : route.panel?.targetOf(route.node)
        readonly property bool active: !route.gone && !route.plain
        readonly property string live: route.gone || !route.panel?.targetsRead ? ""
            : route.plain ? route.panel.nameOf(route.linked)
            : route.target ? route.panel.nameOf(route.target)
            : "Default · " + route.panel.nameOf(route.panel.defaultOf(route.sink))
        property string kept: ""
        onLiveChanged: if (route.live !== "") route.kept = route.live
        Component.onCompleted: route.kept = route.live
        signal pressed()

        height: route.panel?.routeHeight ?? 0

        Item {
            anchors { fill: parent; topMargin: 1; bottomMargin: 3 }
            Rectangle {
                visible: !Config.shaped && !route.plain
                anchors.fill: parent
                radius: 2
                color: routeHover.hovered || route.open ? Qt.rgba(Theme.selection.r, Theme.selection.g, Theme.selection.b,
                                                    Config.opacity * 0.6)
                                          : Theme.glass(Theme.hardBackground)
            }
            Neu {
                visible: Config.shaped && !route.plain
                anchors.fill: parent
                sunk: (routeHover.hovered || route.open) !== Theme.raiseChosen
                depth: Theme.depthSmall
                radius: 6
            }
            Text {
                anchors {
                    left: parent.left
                    leftMargin: route.plain ? 0 : 10
                    right: arrow.left
                    rightMargin: 8
                    verticalCenter: parent.verticalCenter
                }
                text: route.kept
                elide: Text.ElideRight
                color: route.target && !route.plain ? Theme.foreground : Theme.dim
                font.family: Theme.font
                font.pixelSize: Theme.fontSize - 1
            }
            Text {
                id: arrow
                visible: route.active
                anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                text: Config.glyphs ? String.fromCodePoint(0xf0140) : "▾"
                color: Theme.dim
                font.family: Theme.font
                font.pixelSize: Theme.fontSize
            }
        }
        HoverHandler {
            id: routeHover
            enabled: route.active
            cursorShape: Qt.PointingHandCursor
        }
        TapHandler {
            enabled: route.active
            onTapped: route.pressed()
        }
    }

    // A section: its title, the default device's volume, and its devices
    // when there is a choice.
    component Section: Column {
        id: section
        property var panel: null
        property string title: ""
        property var rows: []
        property bool sink: true
        readonly property var node: section.panel?.defaultOf(section.sink) ?? null

        width: parent ? parent.width : 0

        Label {
            panel: section.panel
            width: section.width
            text: section.title + (section.rows.length === 1 ? " · " + section.panel?.nameOf(section.node) : "")
        }
        Item {
            width: section.width
            height: section.panel?.rowHeight
            VolumeRow {
                panel: section.panel
                anchors.fill: parent
                visible: !!section.node
                node: section.node
                mic: !section.sink
            }
            Text {
                visible: !section.node
                anchors.verticalCenter: parent.verticalCenter
                text: section.sink ? "No output device" : "No input device"
                color: Theme.dim
                font.family: Theme.font
                font.pixelSize: Theme.fontSize
            }
        }
        Repeater {
            model: section.rows.length > 1 ? section.rows : []
            delegate: DeviceRow { panel: section.panel; sink: section.sink }
        }
    }

    Panel {
        id: panel
        anchors.fill: parent
        closing: closer

        Item {
            anchors { fill: parent; margins: root.gap }

            Item {
                id: head
                width: parent.width
                height: root.rowHeight
                Text {
                    anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                    text: "Sound"
                    color: Theme.foreground
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize + 2
                    font.bold: true
                }
                PanelButton {
                    panel: root
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    visible: Config.mixer !== ""
                    label: "Open " + Config.mixer.split(" ")[0]
                    onPressed: {
                        root.hide();
                        Config.run(Config.mixer);
                    }
                }
            }

            Rectangle {
                id: rule
                anchors.top: head.bottom
                width: parent.width
                height: 1
                color: Theme.wash(Theme.dim, 0.3)
            }

            Flickable {
                id: list
                anchors {
                    top: rule.bottom
                    topMargin: 4
                    left: parent.left
                    right: parent.right
                    bottom: foot.top
                }
                contentHeight: body.implicitHeight
                // Only when there is more than fits, so the shapes' shadows
                // are not cut off at its edges otherwise.
                clip: contentHeight > height
                boundsBehavior: Flickable.StopAtBounds
                // Under the open list of devices, nothing lights up.
                enabled: !chooser.open

                Column {
                    id: body
                    width: list.width

                    Section {
                        panel: root
                        title: "Output"
                        rows: root.outputs
                        sink: true
                    }
                    Item { width: 1; height: root.sectionGap }
                    Column {
                        visible: root.btRows.length > 0
                        width: body.width
                        Label {
                            panel: root
                            width: body.width
                            text: "Bluetooth" + (root.btRows.length === 1 && root.btOf(root.btRows[0])
                                                 ? " · " + root.btOf(root.btRows[0]).name : "")
                        }
                        Repeater {
                            model: root.btRows
                            delegate: BtRow {
                                panel: root
                                named: root.btRows.length > 1
                            }
                        }
                        Text {
                            width: body.width
                            height: root.hintHeight
                            verticalAlignment: Text.AlignVCenter
                            text: "Headphones: full sound. Headset: mic on, call quality."
                            elide: Text.ElideRight
                            color: Theme.dim
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize - 1
                        }
                        Item { width: 1; height: root.sectionGap }
                    }
                    Section {
                        panel: root
                        title: "Input"
                        rows: root.inputs
                        sink: false
                    }
                    Item { width: 1; height: root.sectionGap }
                    Label {
                        panel: root
                        width: body.width
                        text: "Apps"
                    }
                    Text {
                        visible: root.apps.length === 0
                        height: root.rowHeight
                        verticalAlignment: Text.AlignVCenter
                        text: "Nothing is playing or recording"
                        color: Theme.dim
                        font.family: Theme.font
                        font.pixelSize: Theme.fontSize
                    }
                    Repeater {
                        model: root.apps
                        delegate: Item {
                            id: app
                            required property var modelData
                            readonly property var node: modelData.node
                            readonly property bool gone: root.audio.indexOf(modelData.node) < 0
                            property string kept: ""
                            readonly property string live: app.gone ? ""
                                : root.nameOf(app.node) + (root.mediaOf(app.node) !== ""
                                                           ? " · " + root.mediaOf(app.node) : "")
                            onLiveChanged: if (app.live !== "") app.kept = app.live
                            Component.onCompleted: app.kept = app.live
                            property string icon: ""
                            readonly property string liveIcon: app.gone ? "" : root.iconOf(app.node)
                            onLiveIconChanged: if (app.liveIcon !== "") app.icon = app.liveIcon

                            width: body.width
                            height: root.rowHeight + (app.modelData.routed ? root.routeHeight : 0)
                            opacity: app.gone ? 0.45 : 1

                            Item {
                                id: top
                                width: parent.width
                                height: root.rowHeight
                                IconImage {
                                    id: appIcon
                                    anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                                    implicitSize: Math.round(Theme.fontSize * 1.4)
                                    source: app.icon
                                    visible: app.icon !== ""
                                    asynchronous: true
                                }
                                Text {
                                    id: appName
                                    anchors {
                                        left: parent.left
                                        leftMargin: Math.round(Theme.fontSize * 1.4) + 8
                                        verticalCenter: parent.verticalCenter
                                    }
                                    width: root.nameWidth
                                    text: (Config.glyphs && !app.gone && root.recording(app.node)
                                           ? String.fromCodePoint(0xf036c) + " " : "")
                                          + (app.kept !== "" ? app.kept : "An app")
                                          + (app.gone ? " (gone)" : "")
                                    elide: Text.ElideRight
                                    color: Theme.foreground
                                    font.family: Theme.font
                                    font.pixelSize: Theme.fontSize
                                }
                                VolumeRow {
                                    panel: root
                                    anchors {
                                        left: appName.right
                                        leftMargin: 10
                                        right: parent.right
                                        verticalCenter: parent.verticalCenter
                                    }
                                    node: app.node
                                    mic: !app.gone && root.recording(app.node)
                                    active: !app.gone
                                }
                            }
                            RouteLine {
                                id: line
                                visible: app.modelData.routed
                                panel: root
                                anchors { top: top.bottom; left: parent.left; right: parent.right }
                                anchors.leftMargin: Math.round(Theme.fontSize * 1.4) + 8
                                node: app.node
                                sink: app.gone ? app.modelData.sink : root.toSink(app.node)
                                gone: app.gone
                                open: chooser.open && chooser.node === app.node
                                onPressed: chooser.show(app.node, line.sink, app, line)
                            }
                        }
                    }
                }
            }

            // Always here, so nothing above it ever moves.
            Item {
                id: foot
                anchors.bottom: parent.bottom
                width: parent.width
                height: root.rowHeight
                Text {
                    anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                    visible: root.fresh > 0
                    text: (root.fresh === 1 ? "Something new" : root.fresh + " new") + " since this opened"
                    color: Theme.dim
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize
                }
                PanelButton {
                    panel: root
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    visible: root.fresh > 0
                    label: "Show"
                    onPressed: root.take()
                }
            }

            SoundChooser {
                id: chooser
                anchors.fill: parent
                panel: root
            }
        }
    }
}
