import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// Fishsticks & Custard, the voice assistant: install it, start it with
// Hyprland, bind its keys, and edit its config.
//
// Start and keys are written to their own block in hyprland.lua as soon as
// they change. The assistant's settings are staged here and written to its
// config.toml on Save; fscd reads that file only when it starts, so Save
// offers to restart it.
Item {
    id: page

    readonly property var fsc: App.fsc
    readonly property var facts: page.fsc.facts || null
    // The installed font families, for FSC's font: picked, not typed.
    readonly property var families: Qt.fontFamilies()
    // The agent the saved config chooses; the page's choice takes effect on Save.
    readonly property var agent: page.facts ? page.facts.agent : null
    readonly property var settings: page.fsc.settings || ({ keys: [] })
    readonly property bool installed: page.facts !== null && !!page.facts.installed
    readonly property bool busy: App.hyprpmBusy
    readonly property bool ours: App.jobOwner === "fsc"

    // Lines in the user's config that start fscd or bind its keys, which the
    // block would run a second time.
    readonly property var handLines: (page.fsc.userLines || []).filter(function (l) {
        return l.does.kind !== "other"
    })
    readonly property bool blocked: !page.fsc.managed && page.handLines.length > 0

    // Settings changed here and not yet written: name -> value, or null to
    // go back to FSC's default. Staged in the backend, so the header's
    // unsaved badge and the quit check count them too.
    readonly property var pending: page.fsc.pending || ({})
    readonly property int pendingCount: Object.keys(page.pending).length
    property bool savedSinceRestart: false

    property int logLines: 0
    property bool lastTransient: false

    // FSC's settings, a card for each part of its config. An agent's card
    // shows while that agent is the one chosen.
    readonly property var sections: [
        { section: "agent", title: "Agent" },
        { section: "claude", title: "Claude", agent: "claude" },
        { section: "codex", title: "Codex", agent: "codex" },
        { section: "antigravity", title: "Antigravity", agent: "antigravity" },
        { section: "opencode", title: "OpenCode", agent: "opencode" },
        { section: "acp", title: "Custom agent", agent: "acp" },
        { section: "ui", title: "Window" },
        { section: "voice", title: "Voice" },
        { section: "context", title: "What it can see" },
        { section: "history", title: "Saved conversations" }
    ]

    // How many of those cards have their rows, from the top, as on the Look
    // page: the ones that can be in view at once, the rest a card a frame.
    // Those grow below what is there, so nothing in view moves.
    property int sectionsBuilt: 0
    function buildSections() {
        // No row is shorter than this with its spacing, and the cards above
        // hold the keys' rows and more than eight besides, so it is never
        // too few.
        var room = Math.max(page.height, 600) / 40 - (page.fsc.actions || []).length - 8
        var n = 0
        while (n < page.sections.length && room > 0) {
            var s = page.sections[n]
            room -= s.agent && s.agent !== page.backend ? 0 : page.fieldsIn(s.section).length
            n += 1
        }
        page.sectionsBuilt = n
    }
    Timer {
        interval: 16
        repeat: true
        running: page.sectionsBuilt < page.sections.length
        onTriggered: page.sectionsBuilt += 1
    }

    Component.onCompleted: {
        App.run("fsc.refresh")
        page.buildSections()
    }
    onVisibleChanged: if (visible) App.run("fsc.refresh")

    function setKeys(change) {
        var copy = JSON.parse(JSON.stringify(page.settings))
        change(copy)
        App.run("fsc.set", { settings: copy })
    }

    function stage(name, value) {
        App.run("fsc.stage", { name: name, value: value })
    }

    // What a field shows: a staged change, else what the file says, else
    // FSC's default.
    function shown(f) {
        if (page.pending.hasOwnProperty(f.name))
            return page.pending[f.name] === null ? f["default"] : page.pending[f.name]
        return f.value === null || f.value === undefined ? f["default"] : f.value
    }

    // The agent that answers, as the page stands: the Claude card and each
    // ACP agent's card show only while theirs is the one chosen.
    readonly property string backend: {
        var fields = page.fsc.fields || []
        for (var i = 0; i < fields.length; i++) {
            if (fields[i].name === "agent.backend")
                return page.shown(fields[i])
        }
        return "claude"
    }

    // A list field as a plain array of words. From the backend it arrives as
    // a Qt sequence, which Array.isArray does not count as an array.
    function words(v) {
        if (v === null || v === undefined || typeof v === "string" || v.length === undefined)
            return null
        var out = []
        for (var i = 0; i < v.length; i++)
            out.push(String(v[i]))
        return out
    }

    // A list field as one line.
    function listText(v) {
        var w = page.words(v)
        return w === null ? "" : w.join(", ")
    }

    function sameList(a, b) {
        var x = page.words(a)
        var y = page.words(b)
        return x !== null && y !== null && x.join("\u0000") === y.join("\u0000")
    }

    function fieldsIn(section) {
        return (page.fsc.fields || []).filter(function (f) { return f.section === section })
    }

    function clashFor(action) {
        var list = page.fsc.clashes || []
        for (var i = 0; i < list.length; ++i)
            if (list[i].action === action)
                return list[i].taken.join(", ")
        return ""
    }

    function appendLine(line, isTransient) {
        // Scrolled up to read something, the reader stays there.
        var bar = logScroll.ScrollBar.vertical
        var atEnd = bar.position + bar.size >= 0.999
        // pacman and the model download redraw progress bars in place.
        if (page.lastTransient) {
            var cut = log.text.lastIndexOf("\n")
            log.text = cut >= 0 ? log.text.substring(0, cut) : ""
            page.logLines = Math.max(0, page.logLines - 1)
        }
        page.lastTransient = isTransient === true
        log.append(line)
        page.logLines += 1
        if (page.logLines > 4000) {
            var kept = log.text.split("\n").slice(-2000)
            log.text = kept.join("\n")
            page.logLines = kept.length
        }
        if (atEnd)
            bar.position = Math.max(0, 1 - bar.size)
    }

    Connections {
        target: App.backend

        function onHyprpmStarted(label) {
            if (!page.ours)
                return
            page.appendLine("── " + label + " ──", false)
        }
        function onHyprpmOutput(line, isTransient) {
            if (page.ours)
                page.appendLine(line, isTransient)
        }
        function onHyprpmFinished(ok, message) {
            if (!page.ours)
                return
            page.appendLine(message, false)
            App.run("fsc.refresh")
        }
    }

    PageScroll {
        id: scroll
        anchors.fill: parent

        ColumnLayout {
            width: Math.min(scroll.availableWidth, Theme.contentMax)
            x: Math.round((scroll.availableWidth - width) / 2)
            spacing: Theme.pad

            SaveNote {
                Layout.fillWidth: true
                label: "Two ways"
                text: "Start and keys are written to your Hyprland config as soon as you change them. Its settings below wait for their own Save."
            }

            // ---------------------------------------------------------------
            // What is installed
            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Fishsticks & Custard"
                subtitle: "A voice assistant that answers through Claude Code or another agent. Say "
                          + "“fishsticks and custard”, press its key, or click its tray icon."

                Flow {
                    width: parent.width
                    spacing: Theme.gapSmall

                    Badge {
                        text: page.facts === null ? "checking…"
                              : (page.installed ? "installed " + page.facts.installed : "not installed")
                        tint: page.installed ? Theme.ok : Theme.muted
                    }
                    Badge {
                        visible: page.installed
                        text: page.facts && page.facts.running ? "running" : "not running"
                        tint: page.facts && page.facts.running ? Theme.ok : Theme.warn
                    }
                    Badge {
                        visible: page.installed
                        text: page.facts && page.facts.missing_models.length === 0
                              ? "speech models ready"
                              : (page.facts ? page.facts.missing_models.length + " models missing" : "")
                        tint: page.facts && page.facts.missing_models.length === 0 ? Theme.ok : Theme.warn
                    }
                    Badge {
                        visible: page.facts !== null
                        text: page.agent ? page.agent.name + (page.agent.found ? " found" : " not found") : ""
                        tint: page.agent && page.agent.found ? Theme.ok : Theme.error
                    }
                }

                Text {
                    width: parent.width
                    visible: page.agent !== null && !page.agent.found
                    text: {
                        var a = page.agent
                        if (a === null)
                            return ""
                        if (a.backend === "claude")
                            return "It talks to Claude through the Claude Code command line program, which "
                                   + "is not a pacman package. Install it from claude.com/claude-code and log in "
                                   + "once in a terminal; then set its path below if it is not called claude."
                        if (a.program === "")
                            return "A custom agent has no usual program: set its program on the Custom agent card below."
                        return "FSC answers through " + a.program + ", which was not found. Install "
                               + a.install + (a.login !== "" ? ", sign in once with " + a.login : "")
                               + ", or set its program below."
                    }
                    color: Theme.warn
                    font.pixelSize: Theme.fontSize
                    wrapMode: Text.WordWrap
                }

                Text {
                    width: parent.width
                    visible: page.facts !== null && !page.facts.pacman && !page.installed
                    text: "Installing from here uses pacman, which this system does not have. "
                          + "The project page explains building it from source."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSize
                    wrapMode: Text.WordWrap
                }

                Text {
                    width: parent.width
                    visible: page.facts !== null && page.facts.pacman
                    text: page.installed
                          ? "Updates come with the rest of your system, from your package manager "
                            + "(sudo pacman -Syu, or your AUR helper)."
                          : "Install trusts the project's signing key (checked against its known "
                            + "fingerprint), adds its pacman repository, and installs it with a full "
                            + "system upgrade. It asks for your password."
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    wrapMode: Text.WordWrap
                }

                Flow {
                    width: parent.width
                    spacing: Theme.controlGap

                    PillButton {
                        visible: !page.installed
                        text: "Install"
                        primary: true
                        enabled: !page.busy && page.facts !== null && page.facts.pacman
                        onClicked: App.fscRun("install")
                    }
                    PillButton {
                        text: "Download models"
                        primary: page.installed && page.facts.missing_models.length > 0
                        enabled: !page.busy && page.installed
                        tooltip: page.facts ? "Into " + page.facts.models_dir + " (about 1 GB the first time)" : ""
                        onClicked: App.fscRun("models")
                    }
                    PillButton {
                        text: "Test speech"
                        enabled: !page.busy && page.installed && page.facts.missing_models.length === 0
                        tooltip: "Piper speaks a sentence and whisper transcribes it back"
                        onClicked: App.fscRun("selftest")
                    }
                    PillButton {
                        text: page.facts && page.facts.running ? "Restart" : "Start"
                        enabled: page.installed
                        tooltip: "fscd reads its settings when it starts"
                        onClicked: {
                            page.savedSinceRestart = false
                            App.run("fsc.restart")
                        }
                    }
                    PillButton {
                        text: "Check again"
                        onClicked: App.run("fsc.refresh")
                    }
                    PillButton {
                        text: "Project page"
                        onClicked: Qt.openUrlExternally(page.fsc.homePage)
                    }
                    PillButton {
                        text: "Remove"
                        danger: true
                        visible: page.installed && page.facts.pacman
                        enabled: !page.busy
                        onClicked: App.confirm("Remove Fishsticks & Custard?",
                                               "pacman removes the package. Its config, memory and "
                                               + "speech models in your home folder stay, and so do "
                                               + "the repository and key.",
                                               "Remove", true,
                                               function () { App.fscRun("remove") })
                    }
                }

                // What a job is doing.
                Rectangle {
                    width: parent.width
                    height: 200
                    visible: page.logLines > 0 || (page.busy && page.ours)
                    color: Theme.bgAlt
                    radius: Theme.radiusSmall

                    ScrollView {
                        id: logScroll
                        anchors.fill: parent
                        anchors.margins: 1
                        clip: true

                        TextArea {
                            id: log
                            readOnly: true
                            selectByMouse: true
                            wrapMode: Text.NoWrap
                            color: Theme.fgDim
                            selectionColor: Theme.accent
                            selectedTextColor: Theme.onAccent
                            font.family: Theme.monoFamily
                            font.pixelSize: Theme.fontSizeSmall
                            background: null
                        }
                    }

                    PillButton {
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: Theme.gapSmall
                        compact: true
                        text: page.busy && page.ours ? "Cancel" : "Clear"
                        danger: page.busy && page.ours
                        onClicked: {
                            if (page.busy && page.ours) {
                                App.hyprpmCancel()
                            } else {
                                log.text = ""
                                page.logLines = 0
                                page.lastTransient = false
                            }
                        }
                    }
                }
            }

            // ---------------------------------------------------------------
            // Start and keys
            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Start and keys"
                subtitle: page.fsc.managed && page.fsc.block
                          ? "Written to their own block in " + App.configPathDisplay
                            + ", from line " + page.fsc.block.line + ", as soon as they change."
                          : "Written to their own block at the end of " + App.configPathDisplay
                            + " as soon as they change."

                // Lines the user wrote: the block would run them twice.
                Column {
                    width: parent.width
                    visible: page.blocked
                    spacing: Theme.gapSmall

                    Text {
                        width: parent.width
                        text: "Your config already runs it. Take these lines over and they are "
                              + "commented out, with the block doing the same; Give them back "
                              + "puts them back exactly."
                        color: Theme.warn
                        font.pixelSize: Theme.fontSize
                        wrapMode: Text.WordWrap
                    }
                    Repeater {
                        model: page.handLines

                        Text {
                            required property var modelData
                            width: parent.width
                            text: App.lineIn(modelData) + ":  " + modelData.text
                                  + (modelData.movable ? "" : "   (shares its line with other code)")
                            color: modelData.movable ? Theme.fgDim : Theme.error
                            font.family: Theme.monoFamily
                            font.pixelSize: Theme.fontSizeSmall
                            elide: Text.ElideRight
                        }
                    }
                    PillButton {
                        text: "Take them over"
                        primary: true
                        onClicked: App.run("fsc.handOver")
                    }
                }

                Toggle {
                    text: "Start fscd with Hyprland"
                    enabled: !page.blocked
                    checked: page.settings.autostart === true
                    onToggled: page.setKeys(function (s) { s.autostart = checked })
                }
                Toggle {
                    width: Math.min(implicitWidth, parent.width)
                    text: "Float the window at the top center, on every workspace"
                    enabled: !page.blocked
                    checked: page.settings.window_rule === true
                    onToggled: page.setKeys(function (s) { s.window_rule = checked })
                }

                Repeater {
                    model: page.fsc.actions || []

                    FieldRow {
                        id: keyRow

                        required property var modelData
                        required property int index
                        readonly property var entry: page.settings.keys[keyRow.index] || ({})
                        readonly property string clash: page.clashFor(keyRow.modelData.action)

                        width: parent.width
                        label: keyRow.modelData.label
                        hint: keyRow.clash !== "" ? "Also bound in " + App.configPathDisplay + ", " + keyRow.clash : ""
                        enabled: !page.blocked

                        RowLayout {
                            width: parent.width
                            spacing: Theme.gap

                            Toggle {
                                checked: keyRow.entry.enabled === true
                                enabled: (keyRow.entry.key || "") !== ""
                                onToggled: page.setKeys(function (s) {
                                    s.keys[keyRow.index].enabled = checked
                                })
                            }
                            LineEdit {
                                Layout.fillWidth: true
                                mono: true
                                text: keyRow.entry.key || ""
                                placeholderText: "Not bound"
                                onCommit: function (v) {
                                    var key = v.trim()
                                    if (key === (keyRow.entry.key || ""))
                                        return
                                    page.setKeys(function (s) {
                                        s.keys[keyRow.index].key = key
                                        s.keys[keyRow.index].enabled = key !== ""
                                    })
                                }
                            }
                        }
                    }
                }

                RowLayout {
                    width: parent.width
                    visible: (page.fsc.moved || []).length > 0
                    spacing: Theme.gap

                    Text {
                        Layout.fillWidth: true
                        text: App.plural((page.fsc.moved || []).length, "line")
                              + " of your own are commented out in its place."
                        color: Theme.muted
                        font.pixelSize: Theme.fontSizeSmall
                        wrapMode: Text.WordWrap
                    }
                    PillButton {
                        text: "Give them back"
                        onClicked: App.confirm("Give your lines back?",
                                               "The block is taken out and your own lines are "
                                               + "uncommented, exactly as they were.",
                                               "Give them back", false,
                                               function () { App.run("fsc.giveBack") })
                    }
                }
            }

            // ---------------------------------------------------------------
            // The assistant's own settings
            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Its settings"
                subtitle: "From " + (page.fsc.configPath || "~/.config/fsc/config.toml")
                          + ". Only what you change is written; comments in the file stay. "
                          + "Empty a field to go back to the default."

                Text {
                    width: parent.width
                    visible: !!page.fsc.configError
                    text: page.fsc.configError || ""
                    color: Theme.error
                    font.pixelSize: Theme.fontSize
                    wrapMode: Text.WordWrap
                }

                RowLayout {
                    width: parent.width
                    spacing: Theme.controlGap

                    Text {
                        Layout.fillWidth: true
                        text: page.pendingCount > 0
                              ? App.plural(page.pendingCount, "change") + " not saved yet"
                              : (page.savedSinceRestart ? "Saved. Restart fscd to use them." : "")
                        color: page.pendingCount > 0 ? Theme.warn : Theme.muted
                        font.pixelSize: Theme.fontSize
                    }
                    PillButton {
                        text: "Revert"
                        enabled: page.pendingCount > 0
                        onClicked: App.run("fsc.revert")
                    }
                    PillButton {
                        text: "Save"
                        primary: true
                        enabled: page.pendingCount > 0 && !page.fsc.configError
                        onClicked: {
                            App.run("fsc.config")
                            // Staged changes stay when the write fails.
                            page.savedSinceRestart = page.pendingCount === 0
                            App.run("fsc.refresh")
                        }
                    }
                    PillButton {
                        text: "Restart fscd"
                        visible: page.savedSinceRestart && page.installed
                        onClicked: {
                            page.savedSinceRestart = false
                            App.run("fsc.restart")
                        }
                    }
                }
            }

            Repeater {
                model: page.sections

                Card {
                    id: sectionCard

                    required property var modelData
                    required property int index

                    Layout.fillWidth: true
                    // Another agent's settings are made when it is picked.
                    readonly property bool wanted: !sectionCard.modelData.agent
                                                   || sectionCard.modelData.agent === page.backend
                    readonly property bool due: sectionCard.wanted && sectionCard.index < page.sectionsBuilt
                    property bool seen: false
                    onDueChanged: if (sectionCard.due) sectionCard.seen = true
                    visible: sectionCard.wanted
                    title: sectionCard.modelData.title

                    Repeater {
                        model: sectionCard.seen ? page.fieldsIn(sectionCard.modelData.section) : []

                        FieldRow {
                            id: row

                            required property var modelData
                            readonly property var current: page.shown(row.modelData)
                            readonly property bool changed: page.pending.hasOwnProperty(row.modelData.name)

                            width: parent.width
                            labelWidth: 220
                            label: row.modelData.label + (row.changed ? "  •" : "")
                            hint: {
                                var h = row.modelData.hint
                                if ((row.modelData.name === "voice.whisper_model"
                                        || row.modelData.name === "voice.wake_model"
                                        || row.modelData.name === "voice.cpu_model"
                                        || row.modelData.name === "voice.slow_cpu_model") && page.facts
                                        && page.facts.whisper_models.length > 0)
                                    h += ". Downloaded: " + page.facts.whisper_models.join(", ")
                                return h
                            }

                            Item {
                                width: parent.width
                                implicitHeight: Theme.rowHeight

                                WhenNeeded {
                                    when: row.modelData.kind === "bool"
                                    anchors.verticalCenter: parent.verticalCenter

                                    Toggle {
                                        checked: row.current === true
                                        onToggled: page.stage(row.modelData.name, checked)
                                    }
                                }

                                WhenNeeded {
                                    when: row.modelData.kind === "choice"
                                    width: Math.min(parent.width, 260)

                                    Dropdown {
                                        model: row.modelData.choices || []
                                        currentIndex: (row.modelData.choices || []).indexOf(row.current)
                                        onActivated: function (index) {
                                            page.stage(row.modelData.name, row.modelData.choices[index])
                                        }
                                    }
                                }

                                // A font, picked from the installed ones. The
                                // first entry leaves FSC on its default; a font
                                // set but not installed stays listed, so the
                                // box says what is set.
                                WhenNeeded {
                                    when: row.modelData.kind === "font"
                                    width: Math.min(parent.width, 360)

                                    Dropdown {
                                        id: fontPick
                                        readonly property string fallback: String(row.modelData["default"] || "")
                                        readonly property string chosen: row.current === null
                                                                         || row.current === undefined
                                                                         || row.current === fontPick.fallback
                                                                         ? "" : String(row.current)
                                        readonly property bool missing: fontPick.chosen !== ""
                                                                        && page.families.indexOf(fontPick.chosen) < 0
                                        readonly property var values: [""].concat(fontPick.missing ? [fontPick.chosen] : [])
                                            .concat(page.families)
                                        model: fontPick.values.map(function (f) {
                                            if (f === "")
                                                return "FSC's default, " + fontPick.fallback
                                                       + (page.families.indexOf(fontPick.fallback) < 0
                                                          ? " (not installed)" : "")
                                            return f === fontPick.chosen && fontPick.missing
                                                   ? f + " (not installed)" : f
                                        })
                                        currentIndex: fontPick.values.indexOf(fontPick.chosen)
                                        onActivated: function (index) {
                                            var v = fontPick.values[index]
                                            if (v === "" ? (row.modelData.value === null && !row.changed)
                                                         : v === row.current)
                                                return
                                            page.stage(row.modelData.name, v === "" ? null : v)
                                        }
                                    }
                                }

                                WhenNeeded {
                                    when: row.modelData.kind === "list"
                                    width: parent.width

                                    LineEdit {
                                        text: page.sameList(row.current, row.modelData["default"])
                                              ? "" : page.listText(row.current)
                                        placeholderText: page.listText(row.modelData["default"])
                                        onCommit: function (v) {
                                            var t = v.trim()
                                            var value = t === "" ? null : t.split(",").map(function (w) {
                                                return w.trim()
                                            }).filter(function (w) { return w !== "" })
                                            if (value === null ? (row.modelData.value === null && !row.changed)
                                                               : page.sameList(value, row.current))
                                                return
                                            page.stage(row.modelData.name, value)
                                        }
                                    }
                                }

                                WhenNeeded {
                                    when: row.modelData.kind === "text" || row.modelData.kind === "int"
                                          || row.modelData.kind === "float"
                                    width: row.modelData.kind === "text" ? parent.width : Math.min(parent.width, 160)

                                    LineEdit {
                                        mono: row.modelData.kind !== "text"
                                        text: row.current === null || row.current === undefined
                                              || row.current === row.modelData["default"] ? "" : String(row.current)
                                        placeholderText: String(row.modelData["default"])
                                        onCommit: function (v) {
                                            var t = v.trim()
                                            var kind = row.modelData.kind
                                            var value
                                            if (t === "")
                                                value = null
                                            else if (kind === "int")
                                                value = parseInt(t, 10)
                                            else if (kind === "float")
                                                value = parseFloat(t)
                                            else
                                                value = t
                                            if ((kind === "int" || kind === "float") && value !== null && isNaN(value))
                                                return
                                            var before = row.current
                                            if (value === null ? (row.modelData.value === null && !row.changed)
                                                               : value === before)
                                                return
                                            page.stage(row.modelData.name, value)
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Whether FSC knows the user's voice, and the buttons that
                    // teach it or make it forget. Learning happens in FSC's
                    // popup, which shows a passage to read aloud.
                    RowLayout {
                        visible: sectionCard.modelData.section === "voice" && page.installed
                        width: parent.width
                        spacing: Theme.controlGap

                        readonly property bool learned: page.facts !== null && page.facts.voice_learned === true
                        readonly property bool running: page.facts !== null && page.facts.running === true

                        Text {
                            Layout.fillWidth: true
                            text: parent.learned
                                  ? "FSC knows your voice. Only my voice above says what it is used for."
                                  : "FSC can learn your voice, so a TV or someone else in the room doesn't wake "
                                    + "it or carry on a conversation for you. You read a passage aloud in its "
                                    + "popup for about 20 seconds; the first time, it downloads a 28 MB model."
                                    + (parent.running ? "" : " Start it first.")
                            wrapMode: Text.WordWrap
                            color: Theme.muted
                            font.pixelSize: Theme.fontSizeSmall
                        }
                        PillButton {
                            text: parent.learned ? "Learn it again" : "Learn my voice"
                            enabled: parent.running
                            tooltip: "From where you usually talk to it, with nothing else playing"
                            onClicked: App.run("fsc.myVoice", { action: "learn" })
                        }
                        PillButton {
                            visible: parent.learned
                            text: "Forget it"
                            enabled: parent.running
                            onClicked: App.confirm("Forget your voice?",
                                                   "FSC deletes what it learned, and anyone's voice wakes "
                                                   + "it again.",
                                                   "Forget it", true,
                                                   function () { App.run("fsc.myVoice", { action: "forget" }) })
                        }
                    }

                    // A blur rule that skips the popup: its cut-off is above how
                    // faintly the popup is drawn, so nothing behind it blurs.
                    RowLayout {
                        readonly property var blur: page.fsc.blur || null
                        visible: sectionCard.modelData.section === "ui" && blur !== null && blur.hidden === true
                        width: parent.width
                        spacing: Theme.gap

                        Text {
                            Layout.fillWidth: true
                            text: {
                                var b = parent.blur
                                if (!b)
                                    return ""
                                return "Nothing behind the popup will blur: its faintest part is drawn "
                                       + Math.round(b.faintest * 100) + "% opaque, and the blur rule for it "
                                       + "skips anything under " + Math.round(b.ignore * 100) + "%. "
                                       + (b.theirs ? "The rule is your own, in hyprland.lua: set its "
                                                     + "ignore_alpha to " + b.fix + "."
                                                   : "Lowering it to " + b.fix + ", as FSC's own fsc.lua "
                                                     + "has it, blurs everything but the clear corners.")
                            }
                            wrapMode: Text.WordWrap
                            color: Theme.warn
                            font.pixelSize: Theme.fontSizeSmall
                        }
                        PillButton {
                            visible: parent.blur !== null && parent.blur.theirs !== true
                            text: "Lower it"
                            tooltip: "Changes the rule on the Window rules page, and saves it unless other "
                                     + "edits are waiting"
                            onClicked: App.run("fsc.matchBlur", {})
                        }
                    }
                }
            }
        }
    }
}
