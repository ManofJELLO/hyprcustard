import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Dialogs
import dev.hyprcustard.gui

// Hyprland's own look: gaps, borders, rounding, opacity, shadow and blur.
//
// Every value shown is what Hyprland is running with. Anything changed here
// goes into its own block at the end of hyprland.lua on Save, which holds only
// the options changed here — the rest keeps coming from the user's own config.
// With live edits on, a change is on the desktop the moment it is made.
Item {
    id: page

    // Which page this is: "look", what Hyprland draws, "behavior", how
    // windows and input act, or "titlebars", the CustardBars plugin's. All of
    // them edit the same look block.
    property string section: "look"
    readonly property bool behavior: page.section === "behavior"
    readonly property bool titlebars: page.section === "titlebars"
    readonly property bool input: page.section === "input"

    // Cards a page adds under the first one, and a pane that stays in view
    // beside the settings (below them when the window is narrow) instead of
    // scrolling away: the title bars' preview.
    property Component topExtras: null
    // Below the option cards, as topExtras is above them.
    property Component bottomExtras: null
    property Component sidePane: null
    readonly property bool sideBySide: page.width > 980
    // In a narrow window the pane stays put above the settings while there is
    // height for both, and scrolls along with them when there is not.
    readonly property bool paneAbove: page.sidePane !== null && !page.sideBySide && page.height >= 640
    readonly property bool paneInline: page.sidePane !== null && !page.sideBySide && !page.paneAbove

    // Title bar settings reach the desktop only while CustardBars is loaded.
    readonly property bool pluginAbsent: page.titlebars && !App.barsLoaded

    readonly property var look: App.look
    readonly property bool running: page.look.running === true
    readonly property bool liveEdits: App.settings.live_look_edits !== false
    readonly property bool live: page.running && page.liveEdits
    property string lastError: ""

    // Every option by key, rebuilt with each state push. Rows look their
    // option up here rather than being handed it by a model, so a push
    // updates them in place instead of rebuilding them in the middle of a drag.
    readonly property var byKey: {
        var m = ({})
        var opts = page.look.options || []
        for (var i = 0; i < opts.length; ++i)
            m[opts[i].key] = opts[i]
        return m
    }

    // The sections and the keys in each. Built once: the option list is fixed,
    // and a model that changed on every push would recreate every row.
    property var groups: []

    function buildGroups() {
        var opts = page.look.options || []
        if (page.groups.length > 0 || opts.length === 0)
            return
        var out = []
        var gs = (page.look.groups || []).filter(g => (g.page || "look") === page.section)
        for (var g = 0; g < gs.length; ++g) {
            var keys = []
            for (var i = 0; i < opts.length; ++i)
                if (opts[i].group === gs[g].id)
                    keys.push(opts[i].key)
            out.push({ id: gs[g].id, label: gs[g].label, keys: keys })
        }
        page.groups = out
        page.buildCards()
    }

    // How many of the sections' cards are built, from the top. All at once
    // they hold the window up for a fifth of a second, so the page shows with
    // the ones that fill it, and the rest follow a card a frame. Those come
    // in below what is there, so nothing in view moves.
    property int cardsBuilt: 0
    // The tab bar's thirty settings start folded under its switch; only the
    // user's click opens them.
    function startsFolded(group) {
        return group.id === "group_bar"
    }
    function buildCards() {
        // No row is shorter than this with its spacing, so it is never too
        // few.
        var room = Math.max(page.height, 600) / 40
        var n = 0
        while (n < page.groups.length && room > 0) {
            room -= page.startsFolded(page.groups[n]) ? 1
                  : page.groups[n].keys.filter(k => (page.byKey[k] || {}).shown !== false).length
            n += 1
        }
        page.cardsBuilt = Math.max(page.cardsBuilt, n)
    }
    Timer {
        interval: 16
        repeat: true
        running: page.cardsBuilt < page.groups.length
        onTriggered: page.cardsBuilt += 1
    }

    Component.onCompleted: page.buildGroups()
    Connections {
        target: App
        function onLookChanged() {
            page.buildGroups()
        }
    }

    // The switch a row depends on: a shadow's size means nothing with
    // shadows off.
    function parentOf(key) {
        if (key.indexOf("plugin.custardbars.") === 0) {
            if (key === "plugin.custardbars.col.text" || key.indexOf("plugin.custardbars.bar_text_") === 0)
                return "plugin.custardbars.bar_title_enabled"
            if (key !== "plugin.custardbars.enabled")
                return "plugin.custardbars.enabled"
            return ""
        }
        if (key === "decoration.dim_strength")
            return "decoration.dim_inactive"
        if (key.indexOf("decoration.wobble.") === 0 && key !== "decoration.wobble.enabled")
            return "decoration.wobble.enabled"
        if (key.indexOf("group.groupbar.") === 0 && key !== "group.groupbar.enabled")
            return "group.groupbar.enabled"
        if (key === "misc.session_lock_blur")
            return "misc.session_lock_xray"
        if (key.indexOf("general.snap.") === 0 && key !== "general.snap.enabled")
            return "general.snap.enabled"
        if (key === "general.extend_border_grab_area" || key === "general.hover_icon_on_border")
            return "general.resize_on_border"
        if (key === "misc.swallow_regex" || key === "misc.swallow_exception_regex")
            return "misc.enable_swallow"
        if (key === "misc.anr_missed_pings")
            return "misc.enable_anr_dialog"
        if (key === "gestures.workspace_swipe_direction_lock_threshold")
            return "gestures.workspace_swipe_direction_lock"
        if (key === "decoration.motion_blur.samples")
            return "decoration.motion_blur.enabled"
        if (key === "decoration.blur.popups_ignorealpha")
            return "decoration.blur.popups"
        if (key === "decoration.blur.input_methods_ignorealpha")
            return "decoration.blur.input_methods"
        if (key.indexOf("decoration.shadow.") === 0 && key !== "decoration.shadow.enabled")
            return "decoration.shadow.enabled"
        if (key.indexOf("decoration.blur.") === 0 && key !== "decoration.blur.enabled")
            return "decoration.blur.enabled"
        if (key.indexOf("decoration.glow.") === 0 && key !== "decoration.glow.enabled")
            return "decoration.glow.enabled"
        return ""
    }

    // Whether an option is on this page.
    function inSection(o) {
        var gs = page.look.groups || []
        for (var g = 0; g < gs.length; ++g)
            if (gs[g].id === o.group)
                return (gs[g].page || "look") === page.section
        return false
    }

    // The settings set on this page, of the block's.
    readonly property int setHere: (page.look.options || []).filter(o => o.overridden && page.inSection(o)).length
    // And on the Look and Behavior pages together, which clear together.
    readonly property int setOnLookPages: {
        var pageOf = ({})
        var gs = page.look.groups || []
        for (var g = 0; g < gs.length; ++g)
            pageOf[gs[g].id] = gs[g].page || "look"
        var opts = page.look.options || []
        // A value for a key this version does not offer clears with them too.
        var unknown = (page.look.count || 0) - opts.filter(o => o.overridden).length
        return unknown + opts.filter(o => o.overridden
                                     && (pageOf[o.group] === "look" || pageOf[o.group] === "behavior")).length
    }

    // --- changing things ---------------------------------------------------

    // A drag sends a value per step; only the latest one in each frame is
    // worth sending on.
    property var pending: null

    Timer {
        id: tryTimer
        interval: 16
        onTriggered: {
            if (page.pending === null)
                return
            var p = page.pending
            page.pending = null
            page.lastError = App.lookTry(p.key, p.value)
        }
    }

    // Zoom magnifies the screen around the pointer, and the aspect ratio
    // reshapes a lone tiled window, this one included: tried at every step
    // of a drag, either would move the slider out from under the pointer.
    // They go on the desktop when the drag ends. The layouts' sizes and
    // split rules on the Behavior page re-tile this window the same way.
    readonly property var notWhileDragging: ["cursor.zoom_factor",
                                             "layout.single_window_aspect_ratio",
                                             "dwindle.default_split_ratio",
                                             "dwindle.split_width_multiplier",
                                             "dwindle.special_scale_factor",
                                             "master.mfact",
                                             "master.slave_count_for_center_master",
                                             "master.special_scale_factor",
                                             "scrolling.column_width",
                                             "scrolling.follow_min_visible"]

    function tryLive(key, value) {
        // One that could lock someone out, such as the mouse's speed, goes
        // on the desktop only once let go, where it asks to be kept.
        if (!page.live || page.notWhileDragging.indexOf(key) >= 0 || (page.byKey[key] || {}).guarded === true)
            return
        page.pending = { key: key, value: value }
        if (!tryTimer.running)
            tryTimer.start()
    }

    function set(key, value) {
        tryTimer.stop()
        page.pending = null
        page.lastError = ""
        // A click that moved nothing must not start overriding the option.
        var o = page.byKey[key]
        if (o && !o.overridden && JSON.stringify(o.value) === JSON.stringify(value))
            return
        App.lookSet(key, value)
    }

    function updateSettings(changes) {
        var copy = JSON.parse(JSON.stringify(App.settings))
        for (var k in changes)
            copy[k] = changes[k]
        App.run("settings.update", { settings: copy })
    }

    // --- colors -------------------------------------------------------------

    // A QML color as `#aarrggbb`, the form the backend deals in.
    function argb(c) {
        return App.argb(c)
    }

    // `#aarrggbb` the way Hyprland writes it, `rrggbbaa` — which is what the
    // text fields show, so a value can be copied in from a config.
    function hyprHex(value) {
        return App.hyprHex(value)
    }

    ColorDialog {
        id: colorDialog

        property var pickFn: null
        property bool picking: false

        title: "Pick a color"
        options: ColorDialog.ShowAlphaChannel
        onSelectedColorChanged: {
            if (colorDialog.picking && colorDialog.pickFn)
                colorDialog.pickFn(page.argb(colorDialog.selectedColor), false)
        }
        onAccepted: {
            colorDialog.picking = false
            if (colorDialog.pickFn)
                colorDialog.pickFn(page.argb(colorDialog.selectedColor), true)
        }
        onRejected: {
            colorDialog.picking = false
            // Whatever was tried while the dialog was open is still on the
            // desktop; put it back to what the app holds.
            if (page.live)
                App.run("look.resync", {})
        }
    }

    // `pick(color, done)` is called with each color tried, then once with
    // `done` set when the dialog is accepted.
    function pickColor(initial, pick) {
        colorDialog.picking = false
        colorDialog.pickFn = pick
        colorDialog.selectedColor = initial
        colorDialog.picking = true
        colorDialog.open()
    }

    // `ebdbb2ff 595959aa 45deg`, as a border gradient is written in a
    // hyprland.conf, into what the backend takes.
    function parseGradient(text) {
        return App.parseGradient(text)
    }

    function gradientText(value) {
        return App.gradientText(value)
    }

    // Their own hl.config entries Save will comment out, for options set
    // here too: "dim strength (line 125)".
    readonly property var takeOvers: {
        var groupLabel = ({})
        var gs = page.look.groups || []
        for (var g = 0; g < gs.length; ++g)
            groupLabel[gs[g].id] = gs[g].label
        var out = []
        var opts = (page.look.options || []).filter(o => page.inSection(o))
        for (var i = 0; i < opts.length; ++i) {
            var t = opts[i].theirs || []
            for (var j = 0; j < t.length; ++j)
                if (t[j].commentOut)
                    out.push(opts[i].label.toLowerCase() + " (" + (groupLabel[opts[i].group] || "")
                             + ", " + App.lineIn(t[j]) + ")")
        }
        return out
    }

    // --- the page ------------------------------------------------------------

    GridLayout {
        anchors.fill: parent
        columns: page.sideBySide ? 2 : 1
        columnSpacing: Theme.paneGap
        rowSpacing: Theme.paneGap

        // Under a pane it clips, so the settings end below the pane's shadow
        // rather than scroll behind it. Its box then reaches out past the
        // cards on the other sides, for their own shadows to fade out in.
        PageScroll {
            id: scroll
            readonly property int room: page.paneAbove ? Theme.pageMargin : 0
            readonly property int roomAbove: page.paneAbove ? Theme.shadowReach(Theme.depth) : 0
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.row: page.paneAbove ? 1 : 0
            Layout.column: 0
            Layout.leftMargin: -scroll.room
            Layout.rightMargin: -scroll.room
            Layout.bottomMargin: -scroll.room
            Layout.topMargin: -scroll.roomAbove
            clip: page.paneAbove
            contentHeight: cards.implicitHeight + scroll.room + scroll.roomAbove

            ColumnLayout {
                id: cards
                width: Math.min(scroll.availableWidth - scroll.room * 2, Theme.contentMax)
                x: Math.round((scroll.availableWidth - width) / 2)
                y: scroll.roomAbove
                spacing: Theme.pad

                Card {
                    Layout.fillWidth: true
                    title: page.titlebars ? "Title bars"
                           : page.input ? "Input"
                           : (page.behavior ? "Behavior" : "Look")
                    subtitle: page.titlebars
                              ? "A bar across the top of each window, with its title and buttons, "
                                + "drawn by CustardBars, the app's own plugin. Only what you change is written, into "
                                + "the look block at the end of hyprland.lua, behind a check that the "
                                + "plugin is loaded, so your config stays quiet without it."
                              : page.input
                              ? "Keyboards, mice, touchpads, touchscreens and tablets. A change that "
                                + "could leave you unable to undo it, such as swapped buttons or a "
                                + "layout you cannot type in, asks to be kept, and goes back by itself "
                                + "if you cannot answer; those go on the desktop at once even with the "
                                + "switch below off. Only what you change is written, into the same "
                                + "block at the end of hyprland.lua."
                              : page.behavior
                              ? "How Hyprland lays out, focuses and moves windows, and answers keys, "
                                + "the cursor and gestures; keyboards and mice are on the Input page. "
                                + "As on the Look page, only what you change is "
                                + "written, into the same block at the end of hyprland.lua."
                              : "What Hyprland draws around your windows. Only what you change "
                                + "here is written, into its own block at the end of hyprland.lua; "
                                + "everything else stays as your config has it."

                    Toggle {
                        width: Math.min(implicitWidth, parent.width)
                        text: "Show changes on the desktop as you make them"
                        checked: page.liveEdits
                        enabled: page.running && !page.pluginAbsent
                        onToggled: page.updateSettings({ live_look_edits: checked })
                    }

                    Text {
                        width: parent.width
                        wrapMode: Text.WordWrap
                        color: page.running ? Theme.fgDim : Theme.warn
                        font.pixelSize: Theme.fontSizeSmall
                        text: {
                            if (!page.running)
                                return "Hyprland is not running, so these are Hyprland's defaults "
                                       + "rather than your values."
                                       + ((App.state.setup || {}).state === "ready"
                                          ? " Changes are still saved." : "")
                            if (page.pluginAbsent)
                                return "CustardBars is not loaded in your session, so these are its "
                                       + "defaults, or what your own config sets, and changes show in "
                                       + "the preview only. Saved, they take effect once it loads."
                                       + (page.look.dirty ? " Unsaved changes: Save writes them." : "")
                            var n = page.setHere
                            var s = n === 0 ? "Nothing is set here yet — every value is your own config's."
                                            : App.plural(n, "setting") + " set here."
                            if (page.look.dirty)
                                s += " Unsaved: Save writes them to hyprland.lua"
                                     + (page.liveEdits ? ", Discard puts the desktop back." : ".")
                            return s
                        }
                    }

                    Text {
                        width: parent.width
                        visible: page.takeOvers.length > 0
                        wrapMode: Text.WordWrap
                        color: Theme.fgDim
                        font.pixelSize: Theme.fontSizeSmall
                        text: "Your own hl.config also sets " + page.takeOvers.join(", ")
                              + ". Save comments " + (page.takeOvers.length === 1 ? "that line" : "those lines")
                              + " out, so each is set once; the note under each setting can keep "
                              + "yours instead."
                    }

                    Text {
                        width: parent.width
                        visible: page.lastError !== ""
                        wrapMode: Text.WordWrap
                        color: Theme.error
                        font.pixelSize: Theme.fontSizeSmall
                        text: "Hyprland said: " + page.lastError
                    }

                    ButtonRow {

                        PillButton {
                            text: "Discard changes"
                            enabled: page.look.dirty === true
                            tooltip: "Go back to what hyprland.lua says, on the desktop too."
                            onClicked: App.run("look.discard", {})
                        }
                        PillButton {
                            text: "Clear all"
                            danger: true
                            enabled: page.titlebars || page.input ? page.setHere > 0 : page.setOnLookPages > 0
                            tooltip: "Stop setting anything here. Once saved, the look block "
                                     + "is taken out of hyprland.lua."
                            onClicked: page.input
                                ? App.confirm(
                                    "Clear every input setting?",
                                    "This page's settings, the keyboard layouts included. Your own "
                                    + "config's values take over again once you save.",
                                    "Clear", true,
                                    function () { App.run("look.resetAll", { pages: ["input"] }) })
                                : page.titlebars
                                ? App.confirm(
                                    "Clear every title bar setting?",
                                    "The bar's settings on this page; the buttons stay. Your own "
                                    + "config's values take over again once you save.",
                                    "Clear", true,
                                    function () { App.run("look.resetAll", { pages: ["titlebars"] }) })
                                : App.confirm(
                                    "Clear every look and behavior setting?",
                                    "Both pages' settings, kept in the same block. Your own config's "
                                    + "values take over again once you save. Title bars keep theirs.",
                                    "Clear", true,
                                    function () { App.run("look.resetAll", { pages: ["look", "behavior"] }) })
                        }
                    }
                }

                Item {
                    id: inlineSlot
                    Layout.fillWidth: true
                    Layout.preferredHeight: paneLoader.implicitHeight
                    Layout.topMargin: Math.max(0, (Theme.cardGap - Theme.pad) / 2)
                    Layout.bottomMargin: Layout.topMargin
                    visible: page.paneInline
                }

                Loader {
                    Layout.fillWidth: true
                    active: page.topExtras !== null
                    visible: active
                    sourceComponent: page.topExtras
                }

                Repeater {
                    model: page.groups

                    Loader {
                        id: section
                        required property var modelData
                        required property int index
                        Layout.fillWidth: true
                        // A Card's own room around it, which it only has
                        // straight in the column.
                        Layout.topMargin: Math.max(0, (Theme.cardGap - Theme.pad) / 2)
                        Layout.bottomMargin: Layout.topMargin
                        active: section.index < page.cardsBuilt
                        // Not a layout's card, while another layout is in use.
                        visible: section.active
                                 && section.modelData.keys.some(k => (page.byKey[k] || {}).shown !== false)
                        sourceComponent: Card {
                            id: groupCard
                            title: section.modelData.label
                            spacing: Theme.pad

                            readonly property bool foldable: page.startsFolded(section.modelData)
                            property bool folded: foldable

                            Repeater {
                                model: section.modelData.keys

                                LookOptionRow {
                                    required property var modelData
                                    required property int index
                                    host: page
                                    key: modelData
                                    folded: groupCard.folded && index > 0
                                }
                            }

                            PillButton {
                                visible: groupCard.foldable
                                text: groupCard.folded
                                      ? "Show its " + (section.modelData.keys.length - 1) + " settings"
                                      : "Fold them away"
                                onClicked: groupCard.folded = !groupCard.folded
                            }
                        }
                    }
                }

                Loader {
                    Layout.fillWidth: true
                    Layout.topMargin: Math.max(0, (Theme.cardGap - Theme.pad) / 2)
                    active: page.bottomExtras !== null
                    visible: active
                    sourceComponent: page.bottomExtras
                }

                Item {
                    Layout.preferredHeight: Theme.pad
                }
            }
        }

        Item {
            id: pinnedSlot
            Layout.row: 0
            Layout.column: page.sideBySide ? 1 : 0
            Layout.alignment: Qt.AlignTop
            Layout.fillWidth: !page.sideBySide
            Layout.preferredWidth: page.sideBySide ? 420 : -1
            Layout.preferredHeight: Math.min(paneLoader.implicitHeight, page.height - Layout.topMargin)
            // Level with the first card.
            Layout.topMargin: Math.max(0, (Theme.cardGap - Theme.pad) / 2)
            visible: page.sidePane !== null && !page.paneInline
        }
    }

    // One pane, moved between the two places, so a resize does not stop what
    // it is running.
    Loader {
        id: paneLoader
        parent: page.paneInline ? inlineSlot : pinnedSlot
        anchors.fill: parent
        active: page.sidePane !== null
        sourceComponent: page.sidePane
    }
}
