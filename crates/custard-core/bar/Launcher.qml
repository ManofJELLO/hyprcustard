import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io
import Quickshell.Wayland
import Quickshell.Widgets

// The app launcher: type to search the installed apps; Enter or a click
// starts one. The bar's launcher button opens it, and so does
// `qs ipc -p <this folder> call launcher toggle`, which hyprcustard's Bar
// page can put on the key that opened another launcher.
//
// It is the clipboard history too, from cliphist, on `... call clipboard
// toggle` (the Keys page puts it on Super+V): type to search what was
// copied; Enter or a click copies it again; Shift+Delete removes one, and
// Ctrl+Shift+Delete twice removes them all. It only reads the history and
// puts an entry back: what is kept, and for how long, is cliphist's.
//
// Nothing in it moves unless typing moves it: the apps are read once each
// time it opens, the window keeps one size, and the pointer never scrolls
// the list or moves the selection. Up and Down (also Tab, Ctrl+N/P,
// Ctrl+J/K) move the selection; the list scrolls only to keep it in view.
// As a grid, Left and Right (and Tab, Ctrl+N/P) move along a row, Up and
// Down (and Ctrl+J/K) a column.
PanelWindow {
    id: root

    property bool open: false
    // "apps", or "clips": the clipboard history.
    property string mode: "apps"
    readonly property bool clips: root.mode === "clips"
    // The history as it was when it was shown: { id, text, ltext, ext },
    // newest first. `ext` is a picture's file type, empty for text.
    property var clipEntries: []
    // "" while it is read, "missing" without cliphist, "off" when nothing
    // is keeping copies, "on" when something is.
    property string clipState: ""
    // Where pictures are written for their thumbnails: in the runtime
    // folder, so they live in memory and go at logout.
    property string clipDir: ""
    property bool hasCliphist: false
    // When Ctrl+Shift+Delete was pressed once, to clear the history.
    property double wipeAskedAt: 0
    // The apps as they were when it opened, and those that match.
    property var apps: []
    property var results: []
    property int selected: 0
    // How many times each app has been started from here, by desktop id.
    property var usage: ({})
    // When a click outside closed it: that click may have been on the bar's
    // button, which must not open it again straight away.
    property double clearedAt: 0

    readonly property int rows: Config.launcherRows
    readonly property int rowHeight: Math.round(Theme.fontSize * 2.8)
    readonly property int gap: 8

    // The grid: icons with their names under them, in up to two lines.
    readonly property bool grid: Config.launcherGrid
    // The clipboard is always a list, in the same space.
    readonly property bool gridShown: root.grid && !root.clips
    readonly property int iconSize: Config.launcherIconSize
    readonly property int cellPad: 8
    readonly property int cellMinWidth: Math.max(root.iconSize + 32, Theme.fontSize * 9)
    readonly property int cellHeight: root.cellPad * 2 + root.iconSize + 6 + Math.ceil(nameMetrics.height * 2)
    // What a page of apps is, for Page Up and Page Down.
    readonly property int pageStep: root.gridShown ? gridView.columns * Config.launcherGridRows : root.rows

    // `which` is "clips" for the clipboard history, otherwise the apps.
    function toggle(which) {
        const m = which === "clips" ? "clips" : "apps";
        if (open && root.mode === m)
            hide();
        else
            show(m);
    }

    function show(which) {
        const m = which === "clips" ? "clips" : "apps";
        if (Date.now() - clearedAt < 300)
            return;
        if (open) {
            if (root.mode !== m)
                setMode(m);
            return;
        }
        root.screen = Config.menuScreen();
        setMode(m);
        open = true;
        search.forceActiveFocus();
    }

    function setMode(m) {
        root.mode = m;
        root.wipeAskedAt = 0;
        if (root.clips)
            readClips();
        else
            readApps();
        if (search.text === "")
            refilter();
        else
            search.text = "";
    }

    // The history is read each time it is shown, and the list fills once
    // the answer comes.
    function readClips() {
        root.clipEntries = [];
        root.clipState = "";
        clipReader.running = false;
        clipReader.running = true;
    }

    // `cliphist list` gives `<id>\t<preview>`; a picture's preview is
    // `[[ binary data 93 B png 40x20 ]]`.
    function takeClips(text) {
        const list = [];
        let state = "off";
        for (const line of text.split("\n")) {
            if (line === "#missing" || line === "#on" || line === "#off") {
                state = line.substring(1);
                continue;
            }
            if (line.startsWith("#dir ")) {
                root.clipDir = line.substring(5);
                continue;
            }
            const tab = line.indexOf("\t");
            if (tab <= 0)
                continue;
            const id = line.substring(0, tab);
            let shown = line.substring(tab + 1);
            let ext = "";
            const bin = /^\[\[ binary data (.+?) (\S+?)(?: (\d+)x(\d+))? \]\]$/.exec(shown);
            if (bin) {
                const kind = bin[2].toLowerCase();
                if (["png", "jpeg", "jpg", "gif", "bmp", "webp"].indexOf(kind) >= 0 && bin[3]) {
                    ext = kind;
                    shown = "Picture, " + bin[3] + " \u00d7 " + bin[4];
                } else {
                    shown = "Data, " + bin[1] + " " + kind;
                }
            }
            list.push({ id: id, text: shown, ltext: shown.toLowerCase(), ext: ext });
        }
        root.hasCliphist = state !== "missing";
        root.clipState = state;
        root.clipEntries = list;
        if (root.open && root.clips)
            refilter();
    }

    function pickClip(c) {
        if (!c || !root.open)
            return;
        Quickshell.execDetached(["sh", "-c", 'cliphist decode "$1" | wl-copy', "sh", c.id]);
        hide();
    }

    // Shift+Delete: the chosen entry goes; the rest stay where they are.
    function deleteClip(c) {
        if (!c)
            return;
        Quickshell.execDetached(["sh", "-c", 'printf "%s\\n" "$1" | cliphist delete', "sh", c.id]);
        root.clipEntries = root.clipEntries.filter(e => e.id !== c.id);
        refilter(true);
    }

    // Ctrl+Shift+Delete twice, within three seconds.
    function askWipe() {
        if (Date.now() - root.wipeAskedAt < 3000) {
            root.wipeAskedAt = 0;
            Quickshell.execDetached(["cliphist", "wipe"]);
            root.clipEntries = [];
            refilter();
        } else {
            root.wipeAskedAt = Date.now();
            wipeTimer.restart();
        }
    }

    function clipMessage() {
        if (root.clipState === "")
            return "";
        if (root.clipState === "missing")
            return "The clipboard history needs cliphist and wl-clipboard. Once they are installed, "
                   + "turn it on in hyprcustard, on the Overview page.";
        if (root.clipEntries.length === 0)
            return root.clipState === "off"
                   ? "Nothing is keeping what you copy. Turn the clipboard history on in hyprcustard, "
                     + "on the Overview page."
                   : "Nothing copied yet";
        return "Nothing copied matches";
    }

    Process {
        id: clipReader
        command: ["sh", "-c", `
            command -v cliphist >/dev/null 2>&1 || { echo '#missing'; exit 0; }
            dir="\${XDG_RUNTIME_DIR:-/tmp}/hyprcustard-clips"
            mkdir -p "$dir" && chmod 700 "$dir"
            echo "#dir $dir"
            if pgrep -f 'cliphist[ ]store' >/dev/null 2>&1; then echo '#on'; else echo '#off'; fi
            list=$(cliphist list 2>/dev/null)
            printf '%s\n' "$list"
            ids=$(printf '%s\n' "$list" | cut -f1)
            # Pictures gone from the history go from here too.
            for f in "$dir"/*; do
                [ -e "$f" ] || continue
                id=\${f##*/}
                printf '%s\n' "$ids" | grep -qx "\${id%%.*}" || rm -f "$f"
            done
        `]
        stdout: StdioCollector {
            onStreamFinished: root.takeClips(text)
        }
    }
    // Whether to offer the clipboard beside the apps.
    Process {
        running: true
        command: ["sh", "-c", "command -v cliphist"]
        onExited: code => root.hasCliphist = code === 0
    }
    Timer {
        id: wipeTimer
        interval: 3000
        onTriggered: root.wipeAskedAt = 0
    }

    // Quickshell reads the installed apps in the background, from the
    // binding below, which starts it with the bar. They are copied when the
    // launcher opens, and again only if they arrive while it is open with
    // none listed, so nothing in the list moves while it is open.
    readonly property var installed: DesktopEntries.applications.values
    onInstalledChanged: {
        if (root.open && root.apps.length === 0) {
            readApps();
            refilter();
        }
    }

    function readApps() {
        root.apps = root.installed.filter(a => !a.noDisplay).map(a => ({
            entry: a,
            id: a.id,
            name: a.name,
            detail: a.genericName || a.comment || "",
            icon: a.icon,
            lname: (a.name || "").toLowerCase(),
            lgeneric: (a.genericName || "").toLowerCase(),
            lkeywords: (a.keywords || []).join(" ").toLowerCase(),
            lcomment: (a.comment || "").toLowerCase(),
            lid: (a.id || "").toLowerCase()
        }));
    }

    function hide() {
        open = false;
    }

    // Open with the search already typed.
    function showWith(query) {
        show();
        if (open)
            search.text = query;
    }

    function uses(a) {
        return root.usage[a.id] ?? 0;
    }

    // How well one search word matches a field: whole, start, start of a
    // word, anywhere, or (for the name) its letters in order.
    function fieldScore(text, w, weight, letters) {
        if (!text)
            return -1;
        if (text === w)
            return weight * 4;
        if (text.startsWith(w))
            return weight * 3;
        const i = text.indexOf(w);
        if (i > 0)
            return /[\s\-_.]/.test(text[i - 1]) ? weight * 2 : weight;
        if (letters) {
            let j = 0;
            for (let k = 0; k < text.length && j < w.length; k++)
                if (text[k] === w[j])
                    j++;
            if (j === w.length)
                return weight * 0.3;
        }
        return -1;
    }

    // Every word must match somewhere; -1 when one does not.
    function score(a, words) {
        let total = 0;
        for (const w of words) {
            const best = Math.max(fieldScore(a.lname, w, 10, true), fieldScore(a.lgeneric, w, 6, false),
                                  fieldScore(a.lkeywords, w, 5, false), fieldScore(a.lid, w, 4, false),
                                  fieldScore(a.lcomment, w, 2, false));
            if (best < 0)
                return -1;
            total += best;
        }
        return total;
    }

    // `keepPlace` leaves the selection and the scroll where they are, for
    // an entry removed from under them.
    function refilter(keepPlace) {
        const words = search.text.toLowerCase().split(/\s+/).filter(w => w !== "");
        let list;
        if (root.clips) {
            list = root.clipEntries.filter(c => words.every(w => c.ltext.indexOf(w) >= 0));
            if (keepPlace) {
                const y = view.contentY;
                root.results = list;
                root.selected = Math.max(0, Math.min(root.selected, list.length - 1));
                view.contentY = Math.max(0, Math.min(y, view.contentHeight - view.height));
                return;
            }
        } else if (words.length === 0) {
            list = root.apps.slice().sort((a, b) => (uses(b) - uses(a)) || a.name.localeCompare(b.name));
        } else {
            list = [];
            for (const a of root.apps) {
                const s = score(a, words);
                if (s >= 0)
                    list.push({ app: a, s: s + Math.log2(1 + uses(a)) * 8 });
            }
            list.sort((x, y) => (y.s - x.s) || x.app.name.localeCompare(y.app.name));
            list = list.map(x => x.app);
        }
        root.results = list;
        root.selected = 0;
        if (root.gridShown)
            gridView.positionViewAtBeginning();
        else
            view.positionViewAtBeginning();
    }

    function move(by) {
        if (root.results.length === 0)
            return;
        root.selected = Math.max(0, Math.min(root.results.length - 1, root.selected + by));
        if (root.gridShown)
            gridView.positionViewAtIndex(root.selected, GridView.Contain);
        else
            view.positionViewAtIndex(root.selected, ListView.Contain);
    }

    // Up and Down: a row in the list, a column in the grid.
    function moveDown(by) {
        root.move(root.gridShown ? by * gridView.columns : by);
    }

    function shellQuote(s) {
        return "'" + String(s).replace(/'/g, "'\\''") + "'";
    }

    function launch(a) {
        // Not twice, from a second key as it closes.
        if (!a || !root.open)
            return;
        const counts = Object.assign({}, root.usage);
        counts[a.id] = (counts[a.id] ?? 0) + 1;
        root.usage = counts;
        usageFile.setText(JSON.stringify(counts));
        const e = a.entry;
        // Field codes (%f, %U...) stand for files to open; there are none.
        const command = Array.from(e.command).filter(x => !/^%[a-zA-Z]$/.test(x));
        if (e.runInTerminal && Config.terminal !== "") {
            const args = command.map(shellQuote).join(" ");
            const cd = e.workingDirectory ? "cd " + shellQuote(e.workingDirectory) + " && " : "";
            Quickshell.execDetached(Config.inUnit(["sh", "-c", cd + "exec " + Config.terminal + " " + args]));
        } else if (Config.uwsm && e.runInTerminal) {
            // By its entry: uwsm finds a terminal for it.
            Quickshell.execDetached(Config.inUnit([a.id + ".desktop"]));
        } else if (Config.uwsm && command.length > 0) {
            // Its command, as execute() runs it, in a unit named for it. Not
            // by its entry: uwsm turns down an id with a space in it, as
            // Wine's have, and an entry with any small mistake.
            const there = e.workingDirectory
                ? ["sh", "-c", 'cd "$1"; shift; exec "$@"', "sh", e.workingDirectory] : [];
            Quickshell.execDetached(Config.inUnit(there.concat(command), a.id));
        } else {
            e.execute();
        }
        hide();
    }

    function iconFor(icon) {
        if (!icon)
            return Quickshell.iconPath("application-x-executable", true);
        if (icon.startsWith("/"))
            return "file://" + icon;
        return Quickshell.iconPath(icon, "application-x-executable");
    }

    FontMetrics {
        id: nameMetrics
        font.family: Theme.font
        font.pixelSize: Theme.fontSize
    }

    FileView {
        id: usageFile
        path: Quickshell.statePath("launcher-usage.json")
        printErrors: false
        onLoaded: {
            try {
                root.usage = JSON.parse(text()) || {};
            } catch (e) {
                root.usage = {};
            }
        }
    }

    visible: closer.shown
    Closing {
        id: closer
        open: root.open
    }
    color: "transparent"
    implicitWidth: Config.launcherWidth + 2 * panel.pad
    implicitHeight: panel.pad * 2 + 2 * root.gap + root.rowHeight + root.gap
                    + (root.grid ? Config.launcherGridRows * root.cellHeight : root.rows * root.rowHeight)
    // Kept out of the bar's space, so a menu at the top opens under it.
    exclusionMode: ExclusionMode.Normal
    anchors {
        top: Config.menuTop
        bottom: Config.menuBottom
        left: Config.menuLeft
        right: Config.menuRight
    }
    margins {
        top: Config.menuMargin
        bottom: Config.menuMargin
        left: Config.menuMargin
        right: Config.menuMargin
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

    onVisibleChanged: if (visible) search.forceActiveFocus()

    HyprlandFocusGrab {
        windows: [root]
        active: root.visible && root.open
        // Hyprland ends the grab on a click outside the launcher.
        onCleared: {
            root.clearedAt = Date.now();
            root.hide();
        }
    }

    Panel {
        id: panel
        anchors.fill: parent
        closing: closer

        ColumnLayout {
            anchors { fill: parent; margins: root.gap }
            spacing: root.gap

            Item {
                Layout.fillWidth: true
                implicitHeight: root.rowHeight

                // See-through like the card, flat or pressed in.
                Rectangle {
                    visible: !Config.shaped
                    anchors.fill: parent
                    radius: 2
                    color: Theme.glass(Theme.hardBackground)
                }
                Neu {
                    visible: Config.shaped
                    anchors.fill: parent
                    sunk: true
                    radius: 6
                }
                Text {
                    id: prompt
                    x: 12
                    anchors.verticalCenter: parent.verticalCenter
                    text: Config.glyphs ? String.fromCodePoint(0xf0349) : "\u203a"
                    color: Theme.aqua
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize + 2
                }
                TextInput {
                    id: search
                    anchors {
                        left: prompt.right
                        leftMargin: 10
                        right: modes.visible ? modes.left : parent.right
                        rightMargin: 12
                        verticalCenter: parent.verticalCenter
                    }
                    // Cut only text too long to fit, so the caret's glow
                    // can spill past the field's edges otherwise.
                    clip: search.contentWidth > search.width
                    color: Theme.foreground
                    selectionColor: Theme.aqua
                    selectedTextColor: Theme.hardBackground
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize + 2
                    // In the style, when hyprcustard's Settings asks for it.
                    cursorDelegate: Config.caret ? styledCaret : null
                    onTextChanged: root.refilter()

                    Component {
                        id: styledCaret
                        Caret {}
                    }

                    Keys.onPressed: event => {
                        const k = event.key;
                        const ctrl = (event.modifiers & Qt.ControlModifier) !== 0;
                        const shift = (event.modifiers & Qt.ShiftModifier) !== 0;
                        if (k === Qt.Key_Escape)
                            root.hide();
                        else if ((k === Qt.Key_Return || k === Qt.Key_Enter) && root.clips)
                            root.pickClip(root.results[root.selected]);
                        else if (k === Qt.Key_Return || k === Qt.Key_Enter)
                            root.launch(root.results[root.selected]);
                        else if (k === Qt.Key_Delete && shift && ctrl && root.clips)
                            root.askWipe();
                        else if (k === Qt.Key_Delete && shift && root.clips)
                            root.deleteClip(root.results[root.selected]);
                        else if (k === Qt.Key_Down || (ctrl && k === Qt.Key_J))
                            root.moveDown(1);
                        else if (k === Qt.Key_Up || (ctrl && k === Qt.Key_K))
                            root.moveDown(-1);
                        else if (k === Qt.Key_Tab || (ctrl && k === Qt.Key_N) || (root.gridShown && k === Qt.Key_Right))
                            root.move(1);
                        else if (k === Qt.Key_Backtab || (ctrl && k === Qt.Key_P) || (root.gridShown && k === Qt.Key_Left))
                            root.move(-1);
                        else if (k === Qt.Key_PageDown)
                            root.move(root.pageStep);
                        else if (k === Qt.Key_PageUp)
                            root.move(-root.pageStep);
                        else
                            return;
                        event.accepted = true;
                    }

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: search.width
                        elide: Text.ElideRight
                        visible: search.text === ""
                        text: !root.clips ? "Search apps"
                              : root.wipeAskedAt > 0 ? "Press Ctrl+Shift+Delete again to clear the history"
                              : root.clipState === "off" && root.clipEntries.length > 0
                                ? "Search the clipboard (nothing is keeping new copies)"
                              : "Search the clipboard"
                        color: root.wipeAskedAt > 0 ? Theme.yellow : Theme.dim
                        font: search.font
                    }
                }

                // Apps or the clipboard. Always the same two words in the
                // same place, so nothing moves when it switches.
                Row {
                    id: modes
                    visible: root.hasCliphist || root.clips
                    anchors {
                        right: parent.right
                        rightMargin: 12
                        verticalCenter: parent.verticalCenter
                    }
                    spacing: 14
                    Repeater {
                        model: [{ id: "apps", label: "Apps" }, { id: "clips", label: "Clipboard" }]
                        Text {
                            required property var modelData
                            readonly property bool on: root.mode === modelData.id
                            text: modelData.label
                            color: on ? Theme.aqua : Theme.dim
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize
                            font.underline: on
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                            TapHandler {
                                onTapped: {
                                    if (root.mode !== parent.modelData.id)
                                        root.setMode(parent.modelData.id);
                                    search.forceActiveFocus();
                                }
                            }
                        }
                    }
                }
            }

            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: root.grid ? Config.launcherGridRows * root.cellHeight
                                                  : root.rows * root.rowHeight

                ListView {
                    id: view
                    visible: !root.gridShown
                    anchors.fill: parent
                    clip: true
                    model: root.gridShown ? [] : root.results
                    boundsBehavior: Flickable.StopAtBounds
                    // The selection is drawn by each row, so the view never
                    // scrolls on its own to follow it.
                    highlightFollowsCurrentItem: false

                    delegate: Item {
                        id: row
                        required property var modelData
                        required property int index
                        readonly property bool chosen: index === root.selected

                        width: view.width
                        height: root.rowHeight

                        // The chosen row is lit (flat), pressed in, or raised (acrylic).
                        Rectangle {
                            anchors.fill: parent
                            radius: 2
                            color: row.chosen && !Config.shaped ? Theme.glass(Theme.selection)
                                 : hover.hovered ? Qt.rgba(Theme.selection.r, Theme.selection.g, Theme.selection.b,
                                                           Config.opacity * 0.5)
                                 : "transparent"
                        }
                        Rectangle {
                            visible: row.chosen && !Config.shaped
                            anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
                            width: 3
                            color: Theme.aqua
                        }
                        Neu {
                            visible: row.chosen && Config.shaped
                            anchors.fill: parent
                            sunk: !Theme.raiseChosen
                            depth: Theme.raiseChosen ? Theme.depthSmall : Theme.depth
                            radius: 6
                            lit: true
                        }
                        IconImage {
                            id: icon
                            visible: Config.launcherIcons && !root.clips
                            x: 12
                            anchors.verticalCenter: parent.verticalCenter
                            implicitSize: Math.round(root.rowHeight * 0.62)
                            source: root.clips ? "" : root.iconFor(row.modelData.icon)
                            asynchronous: true
                        }
                        Text {
                            id: name
                            visible: !root.clips
                            anchors {
                                left: Config.launcherIcons ? icon.right : parent.left
                                leftMargin: Config.launcherIcons ? 10 : 14
                                verticalCenter: parent.verticalCenter
                            }
                            width: Math.min(implicitWidth, row.width * 0.5)
                            elide: Text.ElideRight
                            text: row.modelData.name ?? ""
                            color: row.chosen && Config.brutal ? Theme.ink : Theme.foreground
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize + 1
                        }
                        Text {
                            anchors {
                                left: name.right
                                leftMargin: 12
                                right: parent.right
                                rightMargin: 12
                                verticalCenter: parent.verticalCenter
                            }
                            elide: Text.ElideRight
                            visible: !root.clips
                            text: row.modelData.detail ?? ""
                            color: row.chosen && Config.brutal ? Theme.wash(Theme.ink, 0.72) : Theme.dim
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize
                        }

                        // A copied picture, decoded once into the runtime
                        // folder for its thumbnail.
                        readonly property string picture: root.clips && (row.modelData.ext ?? "") !== ""
                                                          && root.clipDir !== ""
                                                          ? root.clipDir + "/" + row.modelData.id + "." + row.modelData.ext
                                                          : ""
                        Image {
                            id: thumb
                            visible: row.picture !== ""
                            x: 12
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.round(root.rowHeight * 1.4)
                            height: Math.round(root.rowHeight * 0.78)
                            fillMode: Image.PreserveAspectFit
                            horizontalAlignment: Image.AlignLeft
                            sourceSize.height: height * 2
                            asynchronous: true
                            cache: false
                        }
                        Process {
                            running: row.picture !== ""
                            command: ["sh", "-c", '[ -s "$2" ] || cliphist decode "$1" > "$2"', "sh",
                                      row.modelData.id ?? "", row.picture]
                            onExited: thumb.source = "file://" + row.picture
                        }
                        Text {
                            visible: root.clips
                            anchors {
                                left: thumb.visible ? thumb.right : parent.left
                                leftMargin: thumb.visible ? 10 : 14
                                right: parent.right
                                rightMargin: 12
                                verticalCenter: parent.verticalCenter
                            }
                            elide: Text.ElideRight
                            maximumLineCount: 1
                            text: root.clips ? row.modelData.text ?? "" : ""
                            color: row.chosen && Config.brutal ? Theme.ink
                                 : (row.modelData.ext ?? "") !== "" || (row.modelData.text ?? "").startsWith("Data, ")
                                   ? Theme.dim : Theme.foreground
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize + 1
                        }

                        HoverHandler {
                            id: hover
                            cursorShape: Qt.PointingHandCursor
                        }
                        TapHandler {
                            onTapped: root.clips ? root.pickClip(row.modelData) : root.launch(row.modelData)
                        }
                    }

                }

                GridView {
                    id: gridView
                    visible: root.gridShown
                    anchors.fill: parent
                    clip: true
                    model: root.gridShown ? root.results : []
                    boundsBehavior: Flickable.StopAtBounds
                    highlightFollowsCurrentItem: false
                    // As many columns as fit the width, sharing it evenly.
                    readonly property int columns: Math.max(1, Math.floor(width / root.cellMinWidth))
                    cellWidth: Math.floor(width / columns)
                    cellHeight: root.cellHeight

                    delegate: Item {
                        id: cell
                        required property var modelData
                        required property int index
                        readonly property bool chosen: index === root.selected

                        width: gridView.cellWidth
                        height: gridView.cellHeight

                        Item {
                            id: face
                            anchors { fill: parent; margins: 2 }

                            // The chosen app is lit (flat), pressed in, or raised (acrylic).
                            Rectangle {
                                anchors.fill: parent
                                radius: 2
                                color: cell.chosen && !Config.shaped ? Theme.glass(Theme.selection)
                                     : cellHover.hovered ? Qt.rgba(Theme.selection.r, Theme.selection.g,
                                                                   Theme.selection.b, Config.opacity * 0.5)
                                     : "transparent"
                            }
                            Rectangle {
                                visible: cell.chosen && !Config.shaped
                                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                                height: 3
                                color: Theme.aqua
                            }
                            Neu {
                                visible: cell.chosen && Config.shaped
                                anchors.fill: parent
                                sunk: !Theme.raiseChosen
                                depth: Theme.raiseChosen ? Theme.depthSmall : Theme.depth
                                radius: 6
                                lit: true
                            }
                        }
                        IconImage {
                            id: cellIcon
                            y: root.cellPad
                            anchors.horizontalCenter: parent.horizontalCenter
                            implicitSize: root.iconSize
                            source: root.iconFor(cell.modelData.icon)
                            asynchronous: true
                        }
                        Text {
                            anchors {
                                top: cellIcon.bottom
                                topMargin: 6
                                left: parent.left
                                right: parent.right
                                leftMargin: 6
                                rightMargin: 6
                            }
                            horizontalAlignment: Text.AlignHCenter
                            wrapMode: Text.Wrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                            text: cell.modelData.name
                            color: cell.chosen && Config.brutal ? Theme.ink : Theme.foreground
                            font.family: Theme.font
                            font.pixelSize: Theme.fontSize
                        }

                        HoverHandler {
                            id: cellHover
                            cursorShape: Qt.PointingHandCursor
                        }
                        TapHandler {
                            onTapped: root.launch(cell.modelData)
                        }
                    }
                }

                Text {
                    anchors.centerIn: parent
                    width: parent.width - 48
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                    visible: root.results.length === 0
                    text: root.clips ? root.clipMessage()
                          : root.apps.length === 0 ? "No apps found" : "No app matches"
                    color: Theme.dim
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize + 1
                }
            }
        }
    }
}
