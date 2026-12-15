import QtQuick
import Quickshell
import Quickshell.Bluetooth
import Quickshell.Hyprland
import Quickshell.Wayland

// The bar's wireless panel, in the bar's style: Wi-Fi and Bluetooth, each
// with its on/off switch. Wi-Fi lists the networks in reach: click one to
// join it (a new secured one asks for its password in its own row), or
// disconnect from or forget a saved one. Bluetooth lists the paired devices
// to connect or disconnect, and looks for new ones to pair. The wireless
// mark opens it under the mark, and so does `qs ipc -p <this folder> call
// wireless toggle`.
//
// Wi-Fi goes through NetworkManager or iwd, whichever runs it (WifiBackend);
// with neither, the panel offers the Wi-Fi app the Bar page found.
//
// Nothing moves under the pointer. The networks and devices are the ones
// there when it opened, in that order: one that turns up after is counted
// in the row at the bottom, which is always there, and shows when that row
// is clicked; one that goes stays in its place, dimmed. Devices found by
// looking for new ones fill a space kept for them at the end, in the order
// they are found. The window keeps the height it opened with, and the lists
// scroll only by wheel or drag.
PanelWindow {
    id: root

    property bool open: false
    property double clearedAt: 0
    // The middle of the wireless mark on its screen, or -1: the right side.
    property real atX: -1

    readonly property alias wifi: wifiBackend
    WifiBackend {
        id: wifiBackend
        active: root.open || root.visible
        wanted: Config.has("wireless")
    }

    readonly property var adapter: Bluetooth.defaultAdapter
    readonly property bool btOn: root.adapter !== null && root.adapter.enabled
    readonly property var btAll: root.adapter ? root.adapter.devices.values : []

    // The rows, as they were when the panel opened: networks' keys and
    // devices' addresses.
    property var netRows: []
    property var btRows: []
    // Devices found by looking, in the order found.
    property var nearby: []
    // Whether there was an adapter to keep room for found devices.
    property bool nearbyRoom: false
    // Whether this panel started looking for devices, so closing it stops
    // only its own search, not one another app started.
    property bool looking: false
    // The network whose password is being typed, or "".
    property string asking: ""

    function netOf(key) { return root.wifi.networks.find(n => n.key === key) ?? null; }
    function devOf(address) { return root.btAll.find(d => d.address === address) ?? null; }
    function shownDevices() {
        return root.btAll.filter(d => d.paired || d.connected)
            .sort((a, b) => (b.connected - a.connected) || a.name.localeCompare(b.name));
    }

    // Found while looking: kept in the order found, never re-sorted.
    onBtAllChanged: root.noteNearby()
    function noteNearby() {
        if (!root.open || !root.adapter || !root.adapter.discovering)
            return;
        const add = root.btAll
            .filter(d => !d.paired && !d.connected && d.name !== "" && d.name !== d.address.replace(/:/g, "-"))
            .map(d => d.address)
            .filter(a => root.btRows.indexOf(a) < 0 && root.nearby.indexOf(a) < 0);
        if (add.length > 0)
            root.nearby = root.nearby.concat(add);
    }
    Connections {
        target: root.adapter
        ignoreUnknownSignals: true
        function onDiscoveringChanged() { root.noteNearby(); }
    }
    // A found device's name often comes a moment after the device does.
    Timer {
        interval: 1000
        running: root.open && root.btOn && !!root.adapter && root.adapter.discovering
        repeat: true
        onTriggered: root.noteNearby()
    }

    // What turned up since the panel opened.
    readonly property int fresh: root.wifi.networks.filter(n => root.netRows.indexOf(n.key) < 0).length
        + root.shownDevices().filter(d => root.btRows.indexOf(d.address) < 0
                                          && root.nearby.indexOf(d.address) < 0).length

    readonly property int pad: Theme.panelRoom
    readonly property int gap: 14
    readonly property int rowHeight: Math.round(Theme.fontSize * 2.5)
    readonly property int labelHeight: Math.round(Theme.fontSize * 2.4)
    readonly property int sectionGap: 10
    readonly property int nearbyRows: 3
    readonly property int innerWidth: Math.round(Theme.fontSize * 30)
    readonly property int maxHeight: screen ? Math.round(screen.height * 0.8) : 700
    // Set when it opens, from the rows it opened with.
    property int frozenHeight: 200

    function listHeight() {
        return root.labelHeight + Math.max(1, root.netRows.length) * root.rowHeight + root.sectionGap
             + root.labelHeight + Math.max(1, root.btRows.length) * root.rowHeight
             + (root.nearbyRoom ? root.labelHeight + root.nearbyRows * root.rowHeight : 0);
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
        keys.forceActiveFocus();
    }

    // The program a command runs: the last word, past a terminal's own.
    function appName(command) {
        const words = command.split(" ").filter(w => w !== "" && !w.startsWith("-"));
        return words.length > 0 ? words[words.length - 1].split("/").pop() : "";
    }

    function focusKeys() { keys.forceActiveFocus(); }

    // Buttons keep the room of their longest word, so one never shifts
    // another when its word changes or it goes blank.
    TextMetrics {
        id: wideWord
        font.family: Theme.font
        font.pixelSize: Theme.fontSize - 1
        text: "Disconnect"
    }
    readonly property int slotWidth: Math.ceil(wideWord.advanceWidth) + 24

    function hide() {
        open = false;
    }

    function take() {
        root.netRows = root.wifi.networks.map(n => n.key);
        root.btRows = root.shownDevices().map(d => d.address);
        root.nearby = [];
        root.nearbyRoom = root.adapter !== null;
        root.asking = "";
        root.frozenHeight = Math.min(root.maxHeight,
                                     2 * root.pad + 2 * root.gap + 2 * root.rowHeight + 8 + root.listHeight());
        list.contentY = 0;
    }

    // A device's kind, as a glyph, from the icon name BlueZ gives it.
    function glyphOf(d) {
        const icon = d ? String(d.icon || "") : "";
        return icon.indexOf("headset") >= 0 || icon.indexOf("headphone") >= 0 ? 0xf02cb
             : icon.indexOf("audio") >= 0 ? 0xf04c3
             : icon.indexOf("keyboard") >= 0 ? 0xf030c
             : icon.indexOf("mouse") >= 0 ? 0xf037d
             : icon.indexOf("gaming") >= 0 || icon.indexOf("joystick") >= 0 ? 0xf0297
             : icon.indexOf("phone") >= 0 ? 0xf011c
             : icon.indexOf("computer") >= 0 ? 0xf0322
             : 0xf00af;
    }

    visible: closer.shown
    Closing {
        id: closer
        open: root.open
        onGone: {
            root.asking = "";
            // Looking for devices costs power and slows Wi-Fi; stop when closed.
            if (root.looking && root.adapter && root.adapter.discovering)
                root.adapter.discovering = false;
            root.looking = false;
        }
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
        on: Config.blur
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
                if (root.asking !== "")
                    root.asking = "";
                else
                    root.hide();
                event.accepted = true;
            }
        }
    }

    // A word that does something when clicked.
    component Link: Text {
        id: link
        property var panel: null
        property bool active: true
        signal activated()
        color: !link.active ? Theme.wash(Theme.dim, 0.5) : linkHover.hovered ? Theme.foreground : Theme.dim
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
        HoverHandler { id: linkHover; enabled: link.active }
        MouseArea {
            anchors.fill: parent
            enabled: link.active
            cursorShape: Qt.PointingHandCursor
            onClicked: link.activated()
        }
    }

    // On or off: a knob in a track, in the style. The knob moves only when
    // clicked.
    component Toggle: Item {
        id: tog
        property var panel: null
        property bool on: false
        property bool active: true
        signal flipped()

        width: Math.round(Theme.fontSize * 2.6)
        height: Math.round(Theme.fontSize * 1.4)
        opacity: tog.active ? 1 : 0.45

        Rectangle {
            visible: !Config.shaped
            anchors.fill: parent
            radius: height / 2
            color: tog.on ? Theme.wash(Theme.aqua, 0.55) : Theme.glass(Theme.hardBackground)
            border.width: 1
            border.color: Theme.wash(Theme.dim, 0.4)
        }
        Neu {
            visible: Config.shaped
            anchors.fill: parent
            sunk: true
            depth: Theme.depthSmall
            radius: Config.brutal ? 0 : height / 2
            lit: tog.on
            tint: Theme.aqua
        }
        // On, plainly: the track filled in the accent.
        Rectangle {
            visible: Config.shaped && tog.on
            anchors { fill: parent; margins: Config.brutal ? 2 : 3 }
            radius: Config.brutal ? 0 : height / 2
            color: Config.brutal ? Theme.pop(Theme.aqua) : Theme.wash(Theme.aqua, 0.5)
        }
        Item {
            id: knob
            width: tog.height - 6
            height: width
            anchors.verticalCenter: parent.verticalCenter
            x: tog.on ? tog.width - width - 3 : 3
            Rectangle {
                visible: !Config.shaped
                anchors.fill: parent
                radius: width / 2
                color: tog.on ? Theme.aqua : Theme.dim
            }
            Neu {
                visible: Config.shaped
                anchors.fill: parent
                depth: Theme.depthSmall
                radius: Config.brutal ? 0 : width / 2
                lit: Config.brutal && tog.on
            }
        }
        HoverHandler { enabled: tog.active; cursorShape: Qt.PointingHandCursor }
        TapHandler {
            enabled: tog.active
            onTapped: tog.flipped()
        }
    }

    // A small button in the style: a word, chosen (pressed in, or lit in
    // neubrutalism) while `chosen`.
    component Button: Item {
        id: btn
        property var panel: null
        property string label: ""
        property bool chosen: false
        property bool active: true
        // Blank but still taking its room, so nothing beside it moves.
        property bool present: true
        property int slot: 0
        signal pressed()

        width: Math.max(btnText.implicitWidth + 24, btn.slot)
        height: Math.round((btn.panel?.rowHeight ?? 30) * 0.76)
        opacity: !btn.present ? 0 : btn.active ? 1 : 0.45

        Rectangle {
            visible: !Config.shaped
            anchors.fill: parent
            radius: 2
            color: btn.chosen ? Theme.glass(Theme.selection)
                 : btnHover.hovered ? Qt.rgba(Theme.selection.r, Theme.selection.g, Theme.selection.b,
                                              Config.opacity * 0.6)
                 : Theme.glass(Theme.hardBackground)
        }
        Neu {
            visible: Config.shaped
            anchors.fill: parent
            sunk: (btn.chosen || btnHover.hovered) !== Theme.raiseChosen
            depth: Theme.depthSmall
            radius: 6
            lit: btn.chosen
        }
        Text {
            id: btnText
            anchors.centerIn: parent
            text: btn.label
            color: btn.chosen && Config.brutal ? Theme.ink
                 : btn.chosen && Config.shaped ? Theme.aqua : Theme.foreground
            font.family: Theme.font
            font.pixelSize: Theme.fontSize - 1
        }
        HoverHandler {
            id: btnHover
            enabled: btn.present && btn.active
            cursorShape: Qt.PointingHandCursor
        }
        TapHandler {
            enabled: btn.present && btn.active
            // Takes the click for itself: by default the row under the
            // button is clicked too, and Forget would join the network.
            gesturePolicy: TapHandler.ReleaseWithinBounds
            onTapped: btn.pressed()
        }
    }

    // A section's title, with what it can do on the right.
    component Head: Item {
        id: head
        property var panel: null
        property string title: ""
        default property alias tools: toolRow.data

        width: parent ? parent.width : 0
        height: head.panel?.labelHeight ?? 0

        Text {
            anchors { left: parent.left; bottom: parent.bottom; bottomMargin: 8 }
            text: head.title
            color: Theme.dim
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
            font.bold: true
        }
        Row {
            id: toolRow
            anchors { right: parent.right; bottom: parent.bottom; bottomMargin: 4 }
            spacing: 14
        }
    }

    // A line of text where a list would be.
    component Note: Text {
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
        color: Theme.dim
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
    }

    // A Wi-Fi network: its signal as arcs, its name, a lock when it
    // has a password, and what can be done with it. Clicking a network not
    // joined joins it; a new secured one first asks for its password here,
    // in its own row.
    component NetRow: Item {
        id: net
        property var panel: null
        required property var modelData
        readonly property var n: net.panel?.netOf(net.modelData) ?? null
        readonly property bool gone: !net.n
        property var kept: ({ name: "", secure: false })
        onNChanged: if (net.n) net.kept = net.n
        Component.onCompleted: if (net.n) net.kept = net.n
        readonly property bool asking: !!net.panel && net.panel.asking === net.modelData
        readonly property bool busy: !net.gone && (net.n.busy || net.panel?.wifi.pending === net.modelData)
        // Enterprise networks want more than a password: the Wi-Fi app's.
        readonly property bool needsApp: !net.gone && net.n.enterprise && !net.n.known

        width: parent ? parent.width : 0
        height: net.panel?.rowHeight ?? 0
        opacity: net.gone ? 0.45 : 1

        Item {
            anchors { fill: parent; topMargin: 3; bottomMargin: 3 }

            Rectangle {
                visible: !Config.shaped && !net.asking && (net.kept.connected || rowHover.hovered) && !net.gone
                anchors.fill: parent
                radius: 2
                color: net.kept.connected ? Theme.glass(Theme.selection)
                     : Qt.rgba(Theme.selection.r, Theme.selection.g, Theme.selection.b, Config.opacity * 0.6)
            }
            Rectangle {
                visible: !Config.shaped && net.kept.connected && !net.gone
                anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
                width: 3
                color: Theme.aqua
            }
            Neu {
                visible: Config.shaped && !net.gone && (net.asking || net.kept.connected || rowHover.hovered)
                anchors.fill: parent
                sunk: net.asking || ((net.kept.connected || rowHover.hovered) !== Theme.raiseChosen)
                depth: Theme.depthSmall
                radius: 6
                lit: net.kept.connected && !net.asking
            }

            HoverHandler {
                id: rowHover
                enabled: !net.gone && !net.asking && !net.kept.connected && !net.busy
                cursorShape: Qt.PointingHandCursor
            }
            TapHandler {
                enabled: !net.gone && !net.asking && !net.kept.connected && !net.busy
                onTapped: {
                    if (net.needsApp) {
                        net.panel.hide();
                        Config.run(Config.wifiApp);
                    } else if (net.n.secure && !net.n.known) {
                        net.panel.asking = net.modelData;
                    } else {
                        net.panel.wifi.connect(net.modelData, "");
                    }
                }
            }

            WirelessMark {
                id: sig
                anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
                size: Math.round(Theme.fontSize * 1.15)
                mode: "wifi"
                level: net.gone ? 0 : net.n.signal >= 0.67 ? 3 : net.n.signal >= 0.34 ? 2 : net.n.signal > 0 ? 1 : 0
                bluetooth: "none"
            }

            // The name, or, while asking, the password field in its place.
            Text {
                id: netName
                visible: !net.asking
                anchors {
                    left: sig.right
                    leftMargin: 10
                    right: netTools.left
                    rightMargin: 10
                    verticalCenter: parent.verticalCenter
                }
                text: (net.kept.secure && Config.glyphs ? String.fromCodePoint(0xf033e) + " " : "")
                      + net.kept.name + (net.gone ? " (gone)" : "")
                elide: Text.ElideRight
                color: net.kept.connected && Config.brutal && !net.gone ? Theme.ink
                     : net.kept.connected && Config.shaped && !net.gone ? Theme.aqua : Theme.foreground
                font.family: Theme.font
                font.pixelSize: Theme.fontSize
            }
            TextInput {
                id: psk
                visible: net.asking
                anchors {
                    left: sig.right
                    leftMargin: 10
                    right: netTools.left
                    rightMargin: 10
                    verticalCenter: parent.verticalCenter
                }
                echoMode: TextInput.Password
                passwordCharacter: "•"
                clip: true
                color: Theme.foreground
                selectionColor: Theme.wash(Theme.aqua, 0.5)
                font.family: Theme.font
                font.pixelSize: Theme.fontSize
                onVisibleChanged: {
                    psk.text = "";
                    if (visible)
                        psk.forceActiveFocus();
                    else
                        net.panel.focusKeys();
                }
                Keys.onReturnPressed: net.join()
                Keys.onEnterPressed: net.join()
                Keys.onEscapePressed: net.panel.asking = ""
                Text {
                    visible: psk.text === ""
                    anchors.verticalCenter: parent.verticalCenter
                    text: "Password"
                    elide: Text.ElideRight
                    width: parent.width
                    color: Theme.dim
                    font: psk.font
                }
            }

            // What can be done, on the right: the same place for every row.
            Row {
                id: netTools
                anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
                spacing: 8
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !net.asking && (net.busy || (!net.gone && net.kept.known && !net.kept.connected)
                                             || net.needsApp)
                    text: net.busy ? "Joining…" : net.needsApp ? (Config.wifiApp !== "" ? "In " + net.panel.appName(Config.wifiApp) : "Needs an app")
                        : "Saved"
                    color: Theme.dim
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize - 1
                }
                Button {
                    panel: net.panel
                    slot: net.panel?.slotWidth ?? 0
                    present: net.asking || (!net.gone && net.kept.connected)
                    label: net.asking ? "Join" : "Disconnect"
                    // WPA wants 8 or more; WEP 5 or 13.
                    active: !net.asking || psk.text.length >= 8 || psk.text.length === 5
                    onPressed: {
                        if (net.asking)
                            net.join();
                        else
                            net.panel.wifi.disconnect(net.modelData);
                    }
                }
                Button {
                    panel: net.panel
                    present: !net.asking && !net.gone && net.kept.known
                    label: "Forget"
                    onPressed: net.panel.wifi.forget(net.modelData)
                }
            }
        }

        function join() {
            if (psk.text === "")
                return;
            net.panel.wifi.connect(net.modelData, psk.text);
            net.panel.asking = "";
        }
    }

    // A Bluetooth device: its kind, its name and battery, and a button to
    // connect it, disconnect it or pair it.
    component DevRow: Item {
        id: dev
        property var panel: null
        required property var modelData
        readonly property var d: dev.panel?.devOf(dev.modelData) ?? null
        readonly property bool gone: !dev.d
        property string kept: ""
        onDChanged: if (dev.d) dev.kept = dev.d.name
        Component.onCompleted: if (dev.d) dev.kept = dev.d.name
        readonly property bool on: !!dev.panel && dev.panel.btOn
        readonly property bool busy: !dev.gone && (dev.d.pairing || dev.d.state === BluetoothDeviceState.Connecting
                                                  || dev.d.state === BluetoothDeviceState.Disconnecting)

        width: parent ? parent.width : 0
        height: dev.panel?.rowHeight ?? 0
        opacity: dev.gone || !dev.on ? 0.45 : 1

        Text {
            id: devGlyph
            visible: Config.glyphs
            anchors { left: parent.left; leftMargin: 10; verticalCenter: parent.verticalCenter }
            width: Math.round(Theme.fontSize * 1.6)
            text: String.fromCodePoint(dev.panel ? dev.panel.glyphOf(dev.d) : 0xf00af)
            color: !dev.gone && dev.d.connected ? Theme.blue : Theme.dim
            font.family: Theme.font
            font.pixelSize: Theme.fontSize + 2
        }
        Text {
            anchors {
                left: Config.glyphs ? devGlyph.right : parent.left
                leftMargin: Config.glyphs ? 4 : 10
                right: devTools.left
                rightMargin: 10
                verticalCenter: parent.verticalCenter
            }
            text: (dev.kept !== "" ? dev.kept : dev.modelData) + (dev.gone ? " (gone)" : "")
                  + (!dev.gone && dev.d.batteryAvailable ? "  " + Math.round(dev.d.battery * 100) + "%" : "")
            elide: Text.ElideRight
            color: Theme.foreground
            font.family: Theme.font
            font.pixelSize: Theme.fontSize
        }
        Row {
            id: devTools
            anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
            spacing: 8
            Text {
                anchors.verticalCenter: parent.verticalCenter
                visible: dev.busy
                text: !dev.gone && dev.d.pairing ? "Pairing…"
                    : !dev.gone && dev.d.state === BluetoothDeviceState.Disconnecting ? "Disconnecting…"
                    : "Connecting…"
                color: Theme.dim
                font.family: Theme.font
                font.pixelSize: Theme.fontSize - 1
            }
            Button {
                panel: dev.panel
                slot: dev.panel?.slotWidth ?? 0
                // The same word in the same place: connected or not, one
                // button that says what it will do.
                label: dev.gone || !dev.d.paired && !dev.d.connected ? "Pair"
                     : dev.d.connected ? "Disconnect" : "Connect"
                active: !dev.gone && dev.on && !dev.busy
                onPressed: {
                    if (!dev.d.paired && !dev.d.connected) {
                        // Trusted, so it connects again by itself later.
                        dev.d.trusted = true;
                        dev.d.pair();
                    } else if (dev.d.connected) {
                        dev.d.disconnect();
                    } else {
                        dev.d.connect();
                    }
                }
            }
            Button {
                panel: dev.panel
                present: dev.gone || dev.d.paired
                label: "Forget"
                active: !dev.gone && dev.on && !dev.busy
                onPressed: dev.d.forget()
            }
        }
        // Once paired, connect.
        Connections {
            target: dev.d
            ignoreUnknownSignals: true
            function onPairedChanged() {
                if (dev.d && dev.d.paired && !dev.d.connected)
                    dev.d.connect();
            }
        }
    }

    Panel {
        id: panel
        anchors.fill: parent
        closing: closer

        Item {
            anchors { fill: parent; margins: root.gap }

            Item {
                id: top
                width: parent.width
                height: root.rowHeight
                Text {
                    anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                    text: "Wireless"
                    color: Theme.foreground
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize + 2
                    font.bold: true
                }
            }

            Rectangle {
                id: rule
                anchors.top: top.bottom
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

                Column {
                    id: body
                    width: list.width

                    Head {
                        panel: root
                        title: "Wi-Fi"
                        Link {
                            panel: root
                            anchors.verticalCenter: parent.verticalCenter
                            visible: Config.wifiApp !== ""
                            text: "Open " + root.appName(Config.wifiApp)
                            onActivated: {
                                root.hide();
                                Config.run(Config.wifiApp);
                            }
                        }
                        Toggle {
                            panel: root
                            visible: root.wifi.kind !== ""
                            on: root.wifi.enabled
                            active: !root.wifi.blocked
                            onFlipped: root.wifi.setEnabled(!root.wifi.enabled)
                        }
                    }
                    Note {
                        visible: root.netRows.length === 0
                        width: body.width
                        height: root.rowHeight
                        text: root.wifi.kind === "" ? "Joining networks needs NetworkManager or iwd"
                            : root.wifi.blocked ? "Wi-Fi is off by its switch"
                            : !root.wifi.enabled ? "Wi-Fi is off"
                            : "No networks in reach"
                    }
                    Repeater {
                        model: root.netRows
                        delegate: NetRow { panel: root }
                    }
                    Item { width: 1; height: root.sectionGap }

                    Head {
                        panel: root
                        title: "Bluetooth"
                        Link {
                            panel: root
                            anchors.verticalCenter: parent.verticalCenter
                            visible: Config.bluetoothApp !== ""
                            text: "Open " + root.appName(Config.bluetoothApp)
                            onActivated: {
                                root.hide();
                                Config.run(Config.bluetoothApp);
                            }
                        }
                        Toggle {
                            panel: root
                            visible: root.adapter !== null
                            on: root.btOn
                            onFlipped: root.adapter.enabled = !root.adapter.enabled
                        }
                    }
                    Note {
                        visible: root.btRows.length === 0
                        width: body.width
                        height: root.rowHeight
                        text: root.adapter === null ? "No Bluetooth adapter" : "No paired devices"
                    }
                    Repeater {
                        model: root.btRows
                        delegate: DevRow { panel: root }
                    }

                    // Room kept for devices found by looking, so finding
                    // them moves nothing.
                    Column {
                        visible: root.nearbyRoom
                        width: body.width
                        Head {
                            panel: root
                            title: "Nearby"
                            Link {
                                panel: root
                                anchors.verticalCenter: parent.verticalCenter
                                width: Math.max(implicitWidth, lookWord.advanceWidth)
                                horizontalAlignment: Text.AlignRight
                                active: root.btOn
                                text: root.adapter && root.adapter.discovering ? "Stop looking" : "Look for devices"
                                onActivated: {
                                    root.looking = !root.adapter.discovering;
                                    root.adapter.discovering = !root.adapter.discovering;
                                }
                            }
                        }
                        TextMetrics {
                            id: lookWord
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize
                            text: "Look for devices"
                        }
                        ListView {
                            id: found
                            width: body.width
                            height: root.nearbyRows * root.rowHeight
                            clip: true
                            interactive: contentHeight > height
                            boundsBehavior: Flickable.StopAtBounds
                            model: root.nearby
                            delegate: DevRow { panel: root }
                            Note {
                                visible: root.nearby.length === 0
                                width: found.width
                                height: root.rowHeight
                                text: !root.btOn ? "Turn Bluetooth on to pair a device"
                                    : root.adapter && root.adapter.discovering
                                      ? "Looking… put the device in pairing mode"
                                      : "To pair a new device, look for it"
                            }
                        }
                    }
                }
            }

            // Always here, so nothing above it ever moves: what went wrong
            // on the left, what turned up on the right.
            Item {
                id: foot
                anchors.bottom: parent.bottom
                width: parent.width
                height: root.rowHeight
                Text {
                    anchors {
                        left: parent.left
                        right: freshLink.visible ? freshLink.left : parent.right
                        rightMargin: 10
                        verticalCenter: parent.verticalCenter
                    }
                    text: root.wifi.error
                    elide: Text.ElideRight
                    color: Theme.red
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize - 1
                }
                Link {
                    id: freshLink
                    panel: root
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    visible: root.fresh > 0
                    text: (root.fresh === 1 ? "1 new" : root.fresh + " new") + " · Show"
                    onActivated: root.take()
                }
            }
        }
    }
}
