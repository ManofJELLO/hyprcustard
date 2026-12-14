import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// hyprcustard's own bar: a Quickshell config the app writes and starts.
// Quickshell is the user's to install; this page only says so.
Item {
    id: page

    readonly property var bar: App.state.bar || ({})
    readonly property var choice: page.bar.settings || ({})
    readonly property var startup: page.bar.startup || ({})
    readonly property bool haveQs: !!page.bar.quickshell
    readonly property bool installed: page.bar.installed === true
    readonly property bool running: page.bar.running === true
    // Starting, stopping, restarting or removing, on a thread: the buttons
    // wait until it is done.
    readonly property string busy: page.bar.busy || ""
    readonly property var lines: page.startup.lines || []
    readonly property var moved: page.startup.moved || []
    readonly property bool stuckLines: page.lines.some(function (l) { return !l.movable })
    readonly property var families: Qt.fontFamilies()
    // The font set for the bar, kept in the list even when it is not
    // installed, so the list says what is set rather than "Follow the system".
    readonly property string savedFont: page.choice.font || ""
    readonly property bool fontMissing: page.savedFont !== "" && page.families.indexOf(page.savedFont) < 0
    readonly property var fontChoices: page.fontMissing ? [page.savedFont].concat(page.families) : page.families

    Component.onCompleted: App.run("bar.refresh")
    onVisibleChanged: if (visible) App.run("bar.refresh")

    function set(changes) {
        App.run("bar.set", changes)
    }

    function hasModule(id) {
        return (page.choice.modules || []).indexOf(id) >= 0
    }

    function setModule(id, on) {
        // Kept in the bar's own order, whatever order they were turned on in.
        var all = (page.bar.modules || []).map(function (m) { return m.id })
        var now = page.choice.modules || []
        // Wireless shows what Bluetooth and Network do, in one mark: turning
        // it on turns them off (either can be turned back on).
        var replaced = id === "wireless" && on ? ["bluetooth", "network"] : []
        page.set({ modules: all.filter(function (m) {
            return m === id ? on : now.indexOf(m) >= 0 && replaced.indexOf(m) < 0
        }) })
    }

    function onMonitor(name) {
        return (page.choice.monitors || []).indexOf(name) >= 0
    }

    function setMonitor(name, on) {
        var now = (page.choice.monitors || []).filter(function (m) { return m !== name })
        if (on)
            now.push(name)
        page.set({ monitors: now })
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
                label: "Saves at once"
                text: "Changes here are saved as you make them, and a running bar follows them at "
                      + "once. Its colors come from the Colors page."
            }

            // -----------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "hyprcustard's bar"
                subtitle: "A bar for the top or bottom of the screen with a clock, workspaces, the "
                          + "window title, media, the tray, volume, Bluetooth, network, CPU, memory, CPU "
                          + "and GPU temperatures, and on a laptop the battery, brightness and power "
                          + "profile; a night light; and notifications of its own. "
                          + "It runs in Quickshell, beside any Quickshell config of your own."

                Flow {
                    width: parent.width
                    spacing: Theme.gapSmall

                    Badge {
                        text: !page.bar.scanned ? "checking…"
                              : page.haveQs ? "Quickshell installed" : "Quickshell not installed"
                        tint: page.haveQs ? Theme.ok : Theme.warn
                    }
                    Badge {
                        visible: page.haveQs
                        text: page.installed ? "set up" : "not set up yet"
                        tint: page.installed ? Theme.ok : Theme.muted
                    }
                    Badge {
                        visible: page.installed
                        text: page.busy === "start" || page.busy === "restart" ? "starting…"
                              : page.busy === "stop" || page.busy === "remove" ? "stopping…"
                              : page.running ? "running" : "not running"
                        tint: page.busy !== "" ? Theme.warn : page.running ? Theme.ok : Theme.muted
                    }
                }

                Text {
                    visible: page.bar.scanned === true && !page.haveQs
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "The bar needs Quickshell, which hyprcustard does not install for you. "
                          + "Install the quickshell package with your package manager (on Arch: "
                          + "sudo pacman -S quickshell), then come back to this page."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSize
                }

                Text {
                    visible: page.installed
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "Its files are in " + page.bar.dir + ", and it runs as "
                          + page.bar.command + ". hyprcustard rewrites them when it updates, so to "
                          + "make the bar your own, copy the folder under another name and start that one."
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSizeSmall
                }

                ButtonRow {
                    spacing: Theme.gapSmall

                    // Every button keeps its place: one that does not apply
                    // now is disabled rather than hidden, so a second click
                    // never lands on a button that took another's spot.
                    PillButton {
                        primary: !page.installed
                        enabled: page.haveQs && !page.installed
                        text: "Set up the bar"
                        tooltip: "Writes the bar to " + (page.bar.dir || "") + " with the choices below "
                                 + "and your current colors. Nothing starts yet."
                        onClicked: App.run("bar.install", {})
                    }
                    PillButton {
                        primary: page.installed && !page.running
                        enabled: page.haveQs && page.installed && !page.running && page.busy === ""
                        text: "Start it"
                        onClicked: App.backend.barControl("start")
                    }
                    PillButton {
                        enabled: page.running && page.busy === ""
                        text: "Stop it"
                        onClicked: App.backend.barControl("stop")
                    }
                    PillButton {
                        enabled: page.running && page.busy === ""
                        text: "Restart it"
                        tooltip: "Changes on this page show without a restart; this is for a bar "
                                 + "that has stopped responding."
                        onClicked: App.backend.barControl("restart")
                    }
                    PillButton {
                        text: "Look again"
                        tooltip: "Check again for Quickshell, fonts, monitors and apps"
                        onClicked: App.run("bar.refresh")
                    }
                    // Kept apart from the others, so it is not hit by mistake.
                    Item { width: Theme.gap * 2; height: 1 }
                    PillButton {
                        enabled: page.installed && page.busy === ""
                        danger: true
                        text: "Remove the bar"
                        tooltip: "Stops it, takes its start out of your config (giving back any lines "
                                 + "it replaced) and deletes the files hyprcustard wrote. Your choices "
                                 + "here are kept."
                        onClicked: App.confirm("Remove the bar?",
                                               "It is stopped, its start is taken out of your config "
                                               + "(any lines it replaced come back), and the files "
                                               + "hyprcustard wrote are deleted. Your choices on this "
                                               + "page are kept.",
                                               "Remove", true,
                                               function () { App.backend.barControl("remove") })
                    }
                }
            }

            // -----------------------------------------------------------
            Card {
                Layout.fillWidth: true
                visible: page.installed
                title: "At login"
                subtitle: page.startup.managed
                          ? "The bar starts at login, from a block at the end of " + page.startup.config + "."
                          : page.lines.length > 0
                            ? page.startup.config + " starts another bar at login:"
                            : "Nothing in " + page.startup.config + " starts a bar at login."

                Repeater {
                    model: page.startup.managed ? page.moved.concat(page.lines) : page.lines
                    Text {
                        required property var modelData
                        readonly property bool isMoved: page.moved.indexOf(modelData) >= 0
                        width: parent ? parent.width : 0
                        text: (isMoved ? "commented out, " : "") + App.lineIn(modelData) + ":  "
                              + modelData.text
                        color: isMoved ? Theme.muted : modelData.movable === false ? Theme.warn : Theme.fg
                        font.family: Theme.monoFamily
                        font.pixelSize: Theme.fontSizeSmall
                        elide: Text.ElideRight
                    }
                }

                Text {
                    visible: page.startup.managed === true && page.lines.length > 0
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "Those lines still start another bar too, so two bars will be up after you log in."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSizeSmall
                }

                Text {
                    visible: page.stuckLines
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "The line in yellow has other code on it, so hyprcustard will not comment "
                          + "it out. Put the start command on a line of its own to hand it over."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSizeSmall
                }

                Rectangle {
                    visible: page.startup.managed === true && !!page.startup.block
                    width: parent.width
                    implicitHeight: blockText.implicitHeight + 2 * Theme.gapSmall
                    radius: Theme.radiusSmall
                    color: Theme.bgAlt
                    border.width: 1
                    border.color: Theme.border

                    TextEdit {
                        id: blockText
                        x: Theme.gapSmall
                        y: Theme.gapSmall
                        width: parent.width - 2 * Theme.gapSmall
                        readOnly: true
                        selectByMouse: true
                        wrapMode: TextEdit.WrapAnywhere
                        text: page.startup.block ? page.startup.block.text : ""
                        color: Theme.fg
                        font.family: Theme.monoFamily
                        font.pixelSize: Theme.fontSizeSmall
                    }
                }

                ButtonRow {
                    spacing: Theme.gapSmall

                    PillButton {
                        visible: page.lines.length > 0
                        enabled: !page.stuckLines
                        text: "Start it instead of " + (page.lines.length === 1 ? "that line" : "those lines")
                        tooltip: "Comment out the lines above (marked, so Give them back restores them) "
                                 + "and start hyprcustard's bar at login instead. A backup is made first."
                        onClicked: App.run("bar.handOver", {})
                    }
                    PillButton {
                        visible: !page.startup.managed
                        text: page.lines.length > 0 ? "Start both" : "Start it at login"
                        tooltip: "Add a block that starts the bar at login. A backup is made first."
                        onClicked: App.run("bar.login", { on: true })
                    }
                    PillButton {
                        visible: page.startup.managed === true
                        text: page.moved.length > 0 ? "Give them back" : "Don't start it at login"
                        tooltip: page.moved.length > 0
                                 ? "Take hyprcustard's block out and put your own lines back as they were"
                                 : "Take hyprcustard's block out of your config"
                        onClicked: App.run("bar.login", { on: false })
                    }
                }
            }

            // -----------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Where it goes"

                FieldRow {
                    width: parent.width
                    label: "Monitors"
                    hint: (page.choice.monitors || []).length === 0
                          ? "On every monitor. Pick some to show it on those only."
                          : "Only on the monitors picked."

                    Flow {
                        width: parent.width
                        spacing: Theme.gap

                        Repeater {
                            // The ones picked stay listed even while unplugged.
                            model: {
                                var all = (page.bar.monitors || []).slice()
                                ;(page.choice.monitors || []).forEach(function (m) {
                                    if (all.indexOf(m) < 0)
                                        all.push(m)
                                })
                                return all
                            }
                            Toggle {
                                required property string modelData
                                text: modelData
                                checked: page.onMonitor(modelData)
                                onToggled: page.setMonitor(modelData, checked)
                            }
                        }
                        Text {
                            visible: (page.bar.monitors || []).length === 0
                                     && (page.choice.monitors || []).length === 0
                            text: page.bar.scanned ? "No monitors found; Hyprland may not be running."
                                                   : "Looking…"
                            color: Theme.muted
                            font.pixelSize: Theme.fontSizeSmall
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Edge"
                    Dropdown {
                        width: 200
                        model: ["Top", "Bottom"]
                        currentIndex: page.choice.position === "bottom" ? 1 : 0
                        onActivated: function (index) { page.set({ position: index === 1 ? "bottom" : "top" }) }
                    }
                }

                LabeledSlider {
                    width: parent.width
                    label: "Height (px)"
                    from: 20
                    to: 80
                    stepSize: 1
                    integer: true
                    value: page.choice.height || 36
                    markValue: 36
                    onSettled: function (v) { page.set({ height: Math.round(v) }) }
                }
                LabeledSlider {
                    width: parent.width
                    label: "Space from the screen's edge (px)"
                    from: 0
                    to: 40
                    stepSize: 1
                    integer: true
                    value: page.choice.edge_margin === undefined ? 4 : page.choice.edge_margin
                    markValue: 4
                    onSettled: function (v) { page.set({ edge_margin: Math.round(v) }) }
                }
                LabeledSlider {
                    width: parent.width
                    label: "Space from the screen's sides (px)"
                    from: 0
                    to: 600
                    stepSize: 2
                    integer: true
                    value: page.choice.side_margin || 0
                    markValue: 0
                    onSettled: function (v) { page.set({ side_margin: Math.round(v) }) }
                }
                LabeledSlider {
                    width: parent.width
                    label: "Space between the bar and windows (px)"
                    from: 0
                    to: 40
                    stepSize: 1
                    integer: true
                    value: page.choice.window_gap || 0
                    markValue: 0
                    onSettled: function (v) { page.set({ window_gap: Math.round(v) }) }
                }
                LabeledSlider {
                    width: parent.width
                    label: "Background opacity"
                    from: 0
                    to: 1
                    stepSize: 0.05
                    value: page.choice.opacity === undefined ? 0.8 : page.choice.opacity
                    markValue: 0.8
                    onSettled: function (v) { page.set({ opacity: Math.round(v * 100) / 100 }) }
                }
                OpacityNote {
                    width: parent.width
                    member: "bar"
                }

                // A blur rule skips what is less opaque than its
                // ignore_alpha; set above the bar's opacity it skips the bar
                // too, and nothing shows blurred. The rule is on another
                // page, so this one says so where the opacity is set.
                Repeater {
                    model: [
                        { layer: "quickshell", what: "the bar and its menus" },
                        { layer: "notifications", what: "notifications" }
                    ]
                    FieldRow {
                        id: hideRow
                        required property var modelData
                        readonly property var blur: (page.bar.blur || {})[hideRow.modelData.layer] || ({})
                        readonly property int rulePct: Math.round((hideRow.blur.ignore || 0) * 100)
                        readonly property int barPct: Math.round((page.choice.opacity === undefined
                                                                  ? 0.8 : page.choice.opacity) * 100)
                        visible: hideRow.blur.hidden === true
                                 && (hideRow.modelData.layer !== "notifications" || page.choice.notifications === true)
                        width: parent.width
                        label: "Blur hidden"
                        hint: "The blur rule for " + hideRow.modelData.what + " skips anything under "
                              + hideRow.rulePct + "% opaque, and the bar is " + hideRow.barPct
                              + "%, so nothing behind it shows blurred."
                              + (hideRow.blur.theirs
                                 ? " The rule is your own, in hyprland.lua: set its ignore_alpha below "
                                   + (hideRow.barPct / 100) + "."
                                 : " Matching sets the rule on the Look rules page just under the bar.")
                        PillButton {
                            visible: !hideRow.blur.theirs
                            text: "Match the bar"
                            tooltip: "Sets the rule's ignore_alpha a little under the bar's opacity. A "
                                     + "backup of your config is made first."
                            onClicked: App.run("bar.matchBlur", { namespace: hideRow.modelData.layer })
                        }
                    }
                }
            }

            // -----------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Look"

                FieldRow {
                    id: styleRow
                    width: parent.width
                    // What the bar is drawn in, "app" resolved to this
                    // window's own style.
                    readonly property string drawn: page.bar.drawnStyle || page.choice.style || "flat"
                    readonly property var names: ({ neumorphic: "neumorphic", neubrutalism: "neubrutalism",
                                                    acrylic: "acrylic", flat: "flat" })
                    label: "Style"
                    hint: (page.choice.style === "app"
                           ? "The same as this window, " + styleRow.names[styleRow.drawn]
                             + " now, and it follows when you change it in Settings. " : "")
                          + (styleRow.drawn === "neumorphic"
                          ? "Raised and pressed-in shapes with soft shadows. It looks best with the "
                            + "background opacity near 1; the bar grows a little to make room for its shadow."
                          : styleRow.drawn === "neubrutalism"
                          ? "Thick outlines and hard shadows offset to the bottom right, with colored "
                            + "edges between modules. The bar grows a little to make room for its shadow."
                          : styleRow.drawn === "acrylic"
                          ? "Frosted sheets over the blurred desktop, with a soft shadow cast straight "
                            + "down and a lit rim. The background opacity is how frosted they are."
                          : "Flat, with a thin shadow and colored edges between modules.")
                          + " The launcher, power menu, tray menus, tooltips and notifications are drawn "
                          + "in it too."
                    Dropdown {
                        // Kept on the dropdown: FieldRow puts its control in an
                        // inner holder, so `parent` here is not the row.
                        readonly property var styles: ["app", "flat", "neumorphic", "neubrutalism", "acrylic"]
                        width: 260
                        model: ["Same as hyprcustard", "Flat", "Neumorphic", "Neubrutalism", "Acrylic"]
                        currentIndex: Math.max(0, styles.indexOf(page.choice.style))
                        onActivated: function (index) { page.set({ style: styles[index] }) }
                    }
                }

                FieldRow {
                    id: barBlurRow
                    width: parent.width
                    readonly property var blur: (page.bar.blur || {}).quickshell || ({})
                    readonly property bool done: barBlurRow.blur.blurred === true && barBlurRow.blur.popups === true
                    // Acrylic is frosted only where Hyprland blurs what is
                    // under it; in the other styles this is the user's own
                    // business, so it is not offered.
                    visible: styleRow.drawn === "acrylic"
                    label: "Blur behind it"
                    hint: barBlurRow.done
                          ? "A layer rule for \"quickshell\" blurs behind the bar, its menus and its "
                            + "tooltips. It is on the Look rules page."
                          : barBlurRow.blur.blurred
                          ? "A rule blurs behind the bar but not its menus and tooltips, which then show "
                            + "whatever is under them unblurred."
                          : "Nothing blurs behind the bar yet, so acrylic shows the desktop sharp. This "
                            + "adds a layer rule on the Look rules page for the bar and its menus."
                    PillButton {
                        visible: !barBlurRow.done
                        text: barBlurRow.blur.blurred ? "Blur its menus too" : "Add a blur rule"
                        tooltip: "Blurs behind the bar, its launcher and power menu, and its tray menus "
                                 + "and tooltips, leaving the clear room around them alone. A backup of "
                                 + "your config is made first."
                        onClicked: App.run("bar.blurLayer", { namespace: "quickshell" })
                    }
                    Text {
                        visible: barBlurRow.done
                        y: 7
                        text: "On"
                        color: Theme.fg
                        font.pixelSize: Theme.fontSize
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Light or dark"
                    hint: page.choice.mode === "light" || page.choice.mode === "dark"
                          ? "When the color scheme is the other kind, the bar gets a " + page.choice.mode
                            + " one built from the scheme's main color."
                          : "The same as the color scheme from the Colors page."
                    Dropdown {
                        width: 260
                        model: ["Follow the colors", "Light", "Dark"]
                        currentIndex: page.choice.mode === "light" ? 1 : page.choice.mode === "dark" ? 2 : 0
                        onActivated: function (index) { page.set({ mode: ["auto", "light", "dark"][index] }) }
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Font"
                    hint: "Following the system uses the font Qt is given by qt6ct or your desktop."
                    Dropdown {
                        width: parent.width
                        model: ["Follow the system"].concat(page.fontChoices.map(function (f, i) {
                            return page.fontMissing && i === 0 ? f + " (not installed)" : f
                        }))
                        currentIndex: page.savedFont === "" ? 0 : page.fontChoices.indexOf(page.savedFont) + 1
                        onActivated: function (index) {
                            page.set({ font: index === 0 ? "" : page.fontChoices[index - 1] })
                        }
                    }
                }
                LabeledSlider {
                    width: parent.width
                    label: "Text size (px)"
                    from: 6
                    to: 24
                    stepSize: 1
                    integer: true
                    value: page.choice.font_size || 11
                    markValue: 11
                    onSettled: function (v) { page.set({ font_size: Math.round(v) }) }
                }
                FieldRow {
                    width: parent.width
                    label: "Icons"
                    hint: page.bar.scanned
                          ? (page.bar.nerdFont ? "A Nerd Font is installed, so Automatic shows icons."
                                               : "No Nerd Font is installed, so Automatic shows words. "
                                                 + "Install one (any font with \"Nerd Font\" in its name) for icons.")
                          : ""
                    Dropdown {
                        width: 260
                        readonly property var ids: ["auto", "glyphs", "text"]
                        model: ["Automatic", "Nerd Font icons", "Words"]
                        currentIndex: Math.max(0, ids.indexOf(page.choice.icons || "auto"))
                        onActivated: function (index) { page.set({ icons: ids[index] }) }
                    }
                }
            }

            // -----------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "What it shows"
                subtitle: "Left to right. A module with nothing to show, such as media while nothing "
                          + "plays or Bluetooth on a machine without it, hides itself."

                Flow {
                    width: parent.width
                    spacing: Theme.gap

                    Repeater {
                        model: page.bar.modules || []
                        Toggle {
                            required property var modelData
                            text: modelData.label
                            checked: page.hasModule(modelData.id)
                            onToggled: page.setModule(modelData.id, checked)
                        }
                    }
                }

                Text {
                    visible: page.hasModule("cpu_temp") || page.hasModule("gpu_temp")
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "Temperatures are in °C, from the kernel's sensors (k10temp, coretemp, "
                          + "amdgpu, nouveau…), or from nvidia-smi for NVIDIA's own driver. A laptop "
                          + "GPU that is asleep shows \"off\" and is not woken to be read. Hover "
                          + "over one to see which sensor it reads."
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSizeSmall
                }

                Text {
                    readonly property var laptop: page.bar.laptop || {}
                    readonly property var notes: {
                        var out = []
                        if (page.hasModule("battery") && laptop.battery === false)
                            out.push("Battery: this machine has no battery, so it stays hidden.")
                        if (page.hasModule("brightness") && laptop.backlight === false)
                            out.push("Brightness: no screen backlight was found, so it stays hidden. "
                                     + "It sets a laptop's own screen, not external monitors.")
                        if (page.hasModule("power_profile") && laptop.profiles === false)
                            out.push("Power profile: needs power-profiles-daemon (or tuned-ppd), "
                                     + "so it stays hidden until one is installed.")
                        if (page.hasModule("night_light") && laptop.sunset === false)
                            out.push("Night light: needs hyprsunset, so it stays hidden until it is installed.")
                        if (page.hasModule("wireless"))
                            out.push("Wireless: Wi-Fi and Bluetooth in one mark, the network's signal in "
                                     + "its arcs and Bluetooth in its corner star, blue while a device is connected. Click it for a panel that joins "
                                     + "Wi-Fi networks (through NetworkManager or iwd) and connects and pairs "
                                     + "Bluetooth devices."
                                     + (page.bar.wifiAppFound ? " Its Wi-Fi link opens " + page.bar.wifiAppFound + "."
                                        : ""))
                        return out
                    }
                    visible: notes.length > 0
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: notes.join("\n")
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSizeSmall
                }

                Text {
                    visible: page.hasModule("brightness") || page.hasModule("power_profile")
                             || page.hasModule("night_light")
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "Scroll over Brightness to change it, through brightnessctl when it is "
                          + "installed, else through your login session. Click Power profile for the "
                          + "next one. Click Night light to warm the screen and again to turn it off; "
                          + "hyprsunset is started if it is not running, and a schedule of your own in "
                          + "hyprsunset.conf carries on."
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSizeSmall
                }

                LabeledSlider {
                    width: parent.width
                    visible: page.hasModule("night_light")
                    label: "Night light warmth (K)"
                    from: 2500
                    to: 6000
                    stepSize: 100
                    integer: true
                    value: page.choice.night_light_temperature || 4000
                    markValue: 4000
                    onSettled: function (v) { page.set({ night_light_temperature: Math.round(v) }) }
                }

                FieldRow {
                    width: parent.width
                    visible: page.hasModule("clock")
                    label: "Clock format"
                    hint: "Qt's date format: ddd is the day's name, MM/dd the month and day, h:mm AP "
                          + "the 12-hour time, HH:mm the 24-hour time."
                    LineEdit {
                        width: parent.width
                        mono: true
                        text: page.choice.clock_format || ""
                        onCommit: function (v) { page.set({ clock_format: v }) }
                    }
                }
                FieldRow {
                    width: parent.width
                    visible: page.hasModule("workspaces")
                    label: "Workspace labels"
                    hint: "For workspaces 1, 2, 3… in order, separated by spaces. Leave empty for "
                          + "their numbers."
                    LineEdit {
                        width: parent.width
                        text: (page.choice.workspace_labels || []).join(" ")
                        placeholderText: "1 2 3 4 5"
                        onCommit: function (v) {
                            page.set({ workspace_labels: v.split(/\s+/).filter(function (s) { return s !== "" }) })
                        }
                    }
                }
                FieldRow {
                    width: parent.width
                    visible: page.hasModule("workspaces")
                    label: "Each monitor's own"
                    hint: "Each bar lists only the workspaces on its monitor."
                    Toggle {
                        checked: page.choice.workspaces_per_monitor === true
                        onToggled: page.set({ workspaces_per_monitor: checked })
                    }
                }
                FieldRow {
                    width: parent.width
                    visible: page.hasModule("media")
                    label: "Media player"
                    hint: "Part of a player's name, such as spotify, to show that one. Empty shows "
                          + "whichever is playing."
                    LineEdit {
                        width: parent.width
                        text: page.choice.player || ""
                        placeholderText: "Whichever is playing"
                        onCommit: function (v) { page.set({ player: v }) }
                    }
                }
                FieldRow {
                    width: parent.width
                    visible: page.hasModule("volume")
                    label: "Right-click on volume"
                    hint: page.choice.sound_panel !== false
                          ? "The bar's own panel, in its style: the output and the input with their "
                            + "devices, a Bluetooth headset's headphones or headset switch, and each app "
                            + "playing or recording with its own volume."
                            + (page.bar.profileTools ? ""
                               : " The headset switch needs pw-dump and wpctl (the pipewire and "
                                 + "wireplumber packages).")
                          : "Runs the mixer below."
                    Dropdown {
                        width: 260
                        model: ["The bar's sound panel", "A mixer program"]
                        currentIndex: page.choice.sound_panel === false ? 1 : 0
                        onActivated: function (index) { page.set({ sound_panel: index === 0 }) }
                    }
                }
                FieldRow {
                    width: parent.width
                    visible: page.hasModule("volume")
                    label: "Mixer"
                    hint: (page.bar.mixerFound ? "Empty runs " + page.bar.mixerFound + ", which is installed."
                                               : "No mixer was found (pwvucontrol, pavucontrol…); name a command to run.")
                          + (page.choice.sound_panel !== false ? " The sound panel links to it." : "")
                    LineEdit {
                        width: parent.width
                        mono: true
                        text: page.choice.mixer || ""
                        placeholderText: page.bar.mixerFound || "A command"
                        onCommit: function (v) { page.set({ mixer: v }) }
                    }
                }
                FieldRow {
                    width: parent.width
                    visible: page.hasModule("volume")
                    label: "Volume's tiger"
                    hint: page.choice.icons === "glyphs" || (page.choice.icons !== "text" && page.bar.nerdFont)
                          ? "" : "Shown when the bar shows icons (Icons, above); with words it shows Vol."
                    Dropdown {
                        width: 260
                        model: ["Orange", "Black and white"]
                        currentIndex: page.choice.volume_tiger === "mono" ? 1 : 0
                        onActivated: function (index) { page.set({ volume_tiger: index === 1 ? "mono" : "orange" }) }
                    }
                }
                FieldRow {
                    width: parent.width
                    visible: page.hasModule("bluetooth") || page.hasModule("wireless")
                    label: page.hasModule("bluetooth") ? "Click on Bluetooth" : "Bluetooth app"
                    hint: page.bar.bluetoothFound ? "Empty runs " + page.bar.bluetoothFound + "."
                                                  : "No Bluetooth app was found (blueman, overskride, bluetui…); name a command to run."
                    LineEdit {
                        width: parent.width
                        mono: true
                        text: page.choice.bluetooth || ""
                        placeholderText: page.bar.bluetoothFound || "A command"
                        onCommit: function (v) { page.set({ bluetooth: v }) }
                    }
                }
            }

            // -----------------------------------------------------------
            Card {
                id: notesCard
                Layout.fillWidth: true
                readonly property var info: page.bar.notify || ({})
                readonly property bool on: page.choice.notifications === true
                readonly property bool blurred: ((page.bar.blur || {}).notifications || {}).blurred === true
                readonly property var serving: notesCard.info.serving || null
                readonly property var others: notesCard.info.others || []
                readonly property var lines: notesCard.info.lines || []
                readonly property var moved: notesCard.info.moved || []
                readonly property bool stuck: notesCard.lines.some(function (l) { return !l.movable })
                readonly property string otherName: notesCard.others.length > 0 ? notesCard.others.join(" and ")
                                                    : notesCard.serving && notesCard.serving.by !== "" && !notesCard.serving.bar
                                                      ? notesCard.serving.by : "it"

                title: "Notifications"
                subtitle: "The bar can show notifications itself: popups in its colors, a list of what "
                          + "has come in, and a bell that opens it. Only one program at a time can show "
                          + "them, so another one (dunst, mako, swaync…) is handed over, not run alongside."

                FieldRow {
                    width: parent.width
                    label: "Show them with the bar"
                    hint: page.running || !notesCard.on ? "" : "The bar is not running: start it above for it to show them."
                    Toggle {
                        checked: notesCard.on
                        onToggled: page.set({ notifications: checked })
                    }
                }

                FieldRow {
                    id: exampleRow
                    // Which example goes next; they take turns.
                    property int next: 0
                    width: parent.width
                    visible: notesCard.on
                    label: "Try your settings"
                    hint: "Sends a made-up notification the way any app would, so it shows with the "
                          + "settings below: where it goes, how long it stays, and the sound. In do not "
                          + "disturb it goes straight to the list."
                    PillButton {
                        enabled: page.installed
                        text: "Send an example"
                        onClicked: {
                            App.run("bar.notifyExample", { n: exampleRow.next })
                            exampleRow.next = exampleRow.next + 1
                        }
                    }
                }

                Text {
                    visible: notesCard.serving !== null
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: {
                        var s = notesCard.serving
                        if (!s || s.by === "")
                            return "Nothing is showing notifications right now."
                        if (s.bar)
                            return notesCard.on && page.running ? "The bar is showing notifications."
                                                            : "A Quickshell is showing notifications."
                        return s.by + " is showing notifications"
                               + (notesCard.on ? ". The bar takes over as soon as " + s.by + " stops." : ".")
                    }
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                }

                Repeater {
                    model: notesCard.moved.concat(notesCard.lines)
                    Text {
                        required property var modelData
                        readonly property bool isMoved: notesCard.moved.indexOf(modelData) >= 0
                        width: parent ? parent.width : 0
                        text: (isMoved ? "commented out, " : "") + App.lineIn(modelData) + ":  "
                              + modelData.text
                        color: isMoved ? Theme.muted : modelData.movable === false ? Theme.warn : Theme.fg
                        font.family: Theme.monoFamily
                        font.pixelSize: Theme.fontSizeSmall
                        elide: Text.ElideRight
                    }
                }

                Text {
                    visible: notesCard.stuck
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "The line in yellow has other code on it, so hyprcustard will not comment it "
                          + "out. Put the start command on a line of its own to hand it over."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSizeSmall
                }

                Text {
                    visible: !notesCard.on && notesCard.moved.length > 0
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "The bar no longer shows notifications, but your daemon's start line is still "
                          + "commented out. Give it back to have it start at login again."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSizeSmall
                }

                ButtonRow {
                    spacing: Theme.gapSmall
                    PillButton {
                        visible: notesCard.on && (notesCard.lines.length > 0 || notesCard.others.length > 0)
                        enabled: !notesCard.stuck
                        text: notesCard.others.length > 0 ? "Stop " + notesCard.otherName + " and hand over"
                                                      : "Hand over at login"
                        tooltip: "Comment out the lines above, marked so Give it back restores them, so "
                                 + notesCard.otherName + " no longer starts at login, and stop it now: the bar "
                                 + "takes over at once. A backup of your config is made first."
                        onClicked: App.run("bar.notifyHandOver", {})
                    }
                    PillButton {
                        visible: notesCard.moved.length > 0
                        text: "Give it back"
                        tooltip: notesCard.on ? "Put your start line back as it was. It starts at your next login."
                                          : "Put your start line back as it was, and start it again now."
                        onClicked: App.run("bar.notifyGiveBack", {})
                    }
                }

                FieldRow {
                    width: parent.width
                    visible: notesCard.on
                    label: "Where they pop up"
                    hint: "The list opens here too, clear of the bar."
                    Dropdown {
                        width: 260
                        readonly property var ids: ["top-right", "top-left", "top", "bottom-right", "bottom-left", "bottom"]
                        model: ["Top right", "Top left", "Top", "Bottom right", "Bottom left", "Bottom"]
                        currentIndex: Math.max(0, ids.indexOf(page.choice.notify_position || "top-right"))
                        onActivated: function (index) { page.set({ notify_position: ids[index] }) }
                    }
                }
                LabeledSlider {
                    width: parent.width
                    visible: notesCard.on
                    label: "How long a popup stays (seconds)"
                    from: 2
                    to: 60
                    stepSize: 1
                    integer: true
                    value: page.choice.notify_timeout || 6
                    markValue: 6
                    onSettled: function (v) { page.set({ notify_timeout: Math.round(v) }) }
                }
                LabeledSlider {
                    width: parent.width
                    visible: notesCard.on
                    label: "Popup width (px)"
                    from: 280
                    to: 700
                    stepSize: 10
                    integer: true
                    value: page.choice.notify_width || 380
                    markValue: 380
                    onSettled: function (v) { page.set({ notify_width: Math.round(v) }) }
                }
                LabeledSlider {
                    width: parent.width
                    visible: notesCard.on
                    label: "Popups at once"
                    from: 1
                    to: 10
                    stepSize: 1
                    integer: true
                    value: page.choice.notify_max || 4
                    markValue: 4
                    onSettled: function (v) { page.set({ notify_max: Math.round(v) }) }
                }
                FieldRow {
                    width: parent.width
                    visible: notesCard.on
                    label: "Blur behind them"
                    hint: notesCard.blurred
                          ? "A layer rule for \"notifications\" blurs what is behind the popups and the "
                            + "list. It is on the Look rules page, to change or take away."
                          : "No rule blurs behind them yet. This adds one on the Look rules page for the "
                            + "layer named \"notifications\", which dunst and mako use too."
                    PillButton {
                        visible: !notesCard.blurred
                        text: "Add a blur rule"
                        tooltip: "Adds a layer rule that blurs behind the popups and the list, leaving "
                                 + "the clear room around them alone. A backup of your config is made first."
                        onClicked: App.run("bar.blurLayer", { namespace: "notifications" })
                    }
                    Text {
                        visible: notesCard.blurred === true
                        y: 7
                        text: "On"
                        color: Theme.fg
                        font.pixelSize: Theme.fontSize
                    }
                }
                FieldRow {
                    width: parent.width
                    visible: notesCard.on
                    label: "Play a sound"
                    hint: !page.bar.soundPlayer
                          ? "Nothing here can play it: it needs pw-play (from pipewire) or paplay (from libpulse)."
                          : "A short metallic click as each one comes in. It stays quiet in do not "
                            + "disturb unless the notification is critical, when an app asks for quiet, "
                            + "and when an app only updates one it already sent."
                    Row {
                        spacing: Theme.gap
                        Toggle {
                            anchors.verticalCenter: parent.verticalCenter
                            enabled: !!page.bar.soundPlayer
                            checked: page.choice.notify_sound === true
                            onToggled: page.set({ notify_sound: checked })
                        }
                        PillButton {
                            enabled: !!page.bar.soundPlayer && page.installed
                            text: "Try it"
                            tooltip: "Play the click once, through " + (page.bar.soundPlayer || "pw-play") + "."
                            onClicked: App.run("bar.notifyTrySound", {})
                        }
                    }
                }

                Text {
                    visible: notesCard.on
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "An app's own time wins when it gives one, and a critical one stays until you "
                          + "close it. While the pointer is over the popups none of them goes, and a popup "
                          + "never moves once it is up. Click the bell for the list, right-click it for do "
                          + "not disturb. A key can open the list with:"
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSizeSmall
                }
                TextEdit {
                    visible: notesCard.on
                    width: parent.width
                    readOnly: true
                    selectByMouse: true
                    wrapMode: TextEdit.WrapAnywhere
                    text: (page.bar.quickshell || "qs") + " ipc -p " + (page.bar.dir || "") + " call notifications toggle"
                    color: Theme.fg
                    font.family: Theme.monoFamily
                    font.pixelSize: Theme.fontSizeSmall
                }
            }

            // -----------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Launcher and power menu"
                subtitle: "An app launcher and a power menu that live in the bar, in its colors and "
                          + "font. The Launcher and Power menu buttons on the bar open them, and so can "
                          + "a key: hand over the one that opens another launcher or power menu."

                Repeater {
                    model: [
                        { id: "launcher", label: "Key for the launcher", what: "launcher",
                          button: "Open the launcher with this key instead" },
                        { id: "power", label: "Key for the power menu", what: "power menu",
                          button: "Open the power menu with this key instead" }
                    ]

                    FieldRow {
                        id: keyRow
                        required property var modelData
                        readonly property var keys: (page.bar.keys || {})[modelData.id] || ({})
                        readonly property var lines: keyRow.keys.lines || []
                        readonly property var moved: keyRow.keys.moved || []
                        readonly property bool stuck: keyRow.lines.some(function (l) { return !l.movable })

                        width: parent.width
                        label: modelData.label
                        hint: !page.installed
                              ? "Set the bar up first."
                              : keyRow.moved.length > 0
                                ? "This key opens the bar's " + modelData.what + ". While the bar is not "
                                  + "running it runs your old command, so the key always does something."
                                : keyRow.stuck
                                  ? "This binding is not a single hl.bind(...) on its own line at the top "
                                    + "of the file, so hyprcustard will not move it. Bind a key to the "
                                    + "command below yourself."
                                  : keyRow.lines.length > 0
                                    ? "Your line is commented out (marked, so Give it back restores it) "
                                      + "and the same key opens the bar's " + modelData.what + ". A backup "
                                      + "is made first."
                                    : "Nothing in your config opens a " + modelData.what + ". Bind a key "
                                      + "to the command below."

                        Column {
                            width: parent.width
                            spacing: Theme.gapSmall

                            Repeater {
                                model: keyRow.moved.concat(keyRow.lines)
                                Text {
                                    required property var modelData
                                    readonly property bool isMoved: keyRow.moved.indexOf(modelData) >= 0
                                    width: parent ? parent.width : 0
                                    text: (isMoved ? "handed over, " : "") + App.lineIn(modelData)
                                          + ":  " + modelData.text
                                    color: isMoved ? Theme.muted : modelData.movable === false ? Theme.warn : Theme.fg
                                    font.family: Theme.monoFamily
                                    font.pixelSize: Theme.fontSizeSmall
                                    elide: Text.ElideRight
                                }
                            }

                            TextEdit {
                                visible: keyRow.lines.length === 0 && keyRow.moved.length === 0 || keyRow.stuck
                                width: parent.width
                                readOnly: true
                                selectByMouse: true
                                wrapMode: TextEdit.WrapAnywhere
                                text: keyRow.keys.command || ""
                                color: Theme.fg
                                font.family: Theme.monoFamily
                                font.pixelSize: Theme.fontSizeSmall
                            }

                            ButtonRow {
                                visible: page.installed && (keyRow.lines.length > 0 || keyRow.moved.length > 0)
                                spacing: Theme.gapSmall
                                PillButton {
                                    visible: keyRow.moved.length === 0
                                    enabled: !keyRow.stuck
                                    text: keyRow.modelData.button
                                    onClicked: App.run("bar.keys", { kind: keyRow.modelData.id, on: true })
                                }
                                PillButton {
                                    visible: keyRow.moved.length > 0
                                    text: "Give it back"
                                    tooltip: "Put your own line back as it was"
                                    onClicked: App.run("bar.keys", { kind: keyRow.modelData.id, on: false })
                                }
                            }
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Where they open"
                    hint: "Both menus open here, clear of the bar."
                    Dropdown {
                        width: 260
                        readonly property var ids: ["center", "top-left", "top", "top-right", "left", "right",
                                                    "bottom-left", "bottom", "bottom-right"]
                        model: ["Middle of the screen", "Top left", "Top", "Top right", "Left", "Right",
                                "Bottom left", "Bottom", "Bottom right"]
                        currentIndex: Math.max(0, ids.indexOf(page.choice.menu_position || "center"))
                        onActivated: function (index) { page.set({ menu_position: ids[index] }) }
                    }
                }
                LabeledSlider {
                    width: parent.width
                    visible: (page.choice.menu_position || "center") !== "center"
                    label: "Space from the screen's edges (px)"
                    from: 0
                    to: 200
                    stepSize: 1
                    integer: true
                    value: page.choice.menu_margin === undefined ? 12 : page.choice.menu_margin
                    markValue: 12
                    onSettled: function (v) { page.set({ menu_margin: Math.round(v) }) }
                }
                FieldRow {
                    width: parent.width
                    label: "Monitor"
                    Dropdown {
                        width: 260
                        readonly property var names: {
                            var all = (page.bar.monitors || []).slice()
                            var mine = page.choice.menu_monitor || ""
                            if (mine !== "" && all.indexOf(mine) < 0)
                                all.push(mine)
                            return all
                        }
                        model: ["The focused one"].concat(names)
                        currentIndex: (page.choice.menu_monitor || "") === "" ? 0
                                      : names.indexOf(page.choice.menu_monitor) + 1
                        onActivated: function (index) {
                            page.set({ menu_monitor: index === 0 ? "" : names[index - 1] })
                        }
                    }
                }

            }

            // -----------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Launcher"
                subtitle: "Type to search your apps; the ones you start often come first. The arrow "
                          + "keys move, Enter starts, Esc closes."

                LabeledSlider {
                    width: parent.width
                    label: "Width (px)"
                    from: 320
                    to: 1600
                    stepSize: 10
                    integer: true
                    value: page.choice.launcher_width || 600
                    markValue: 600
                    onSettled: function (v) { page.set({ launcher_width: Math.round(v) }) }
                }
                FieldRow {
                    width: parent.width
                    label: "Layout"
                    hint: "A grid shows each app's icon with its name under it."
                    Dropdown {
                        width: 260
                        model: ["A list", "A grid of icons"]
                        currentIndex: page.choice.launcher_layout === "grid" ? 1 : 0
                        onActivated: function (index) { page.set({ launcher_layout: index === 1 ? "grid" : "list" }) }
                    }
                }
                LabeledSlider {
                    width: parent.width
                    visible: page.choice.launcher_layout !== "grid"
                    label: "Apps listed at once"
                    from: 3
                    to: 20
                    stepSize: 1
                    integer: true
                    value: page.choice.launcher_rows || 8
                    markValue: 8
                    onSettled: function (v) { page.set({ launcher_rows: Math.round(v) }) }
                }
                LabeledSlider {
                    width: parent.width
                    visible: page.choice.launcher_layout === "grid"
                    label: "Rows of apps shown at once"
                    from: 2
                    to: 10
                    stepSize: 1
                    integer: true
                    value: page.choice.launcher_grid_rows || 4
                    markValue: 4
                    onSettled: function (v) { page.set({ launcher_grid_rows: Math.round(v) }) }
                }
                LabeledSlider {
                    width: parent.width
                    visible: page.choice.launcher_layout === "grid"
                    label: "Icon size (px)"
                    from: 24
                    to: 128
                    stepSize: 4
                    integer: true
                    value: page.choice.launcher_icon_size || 48
                    markValue: 48
                    onSettled: function (v) { page.set({ launcher_icon_size: Math.round(v) }) }
                }
                FieldRow {
                    width: parent.width
                    visible: page.choice.launcher_layout !== "grid"
                    label: "App icons"
                    Toggle {
                        checked: page.choice.launcher_icons !== false
                        onToggled: page.set({ launcher_icons: checked })
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Terminal for terminal apps"
                    hint: page.bar.terminalFound
                          ? "Apps that run in a terminal (btop, yazi…) open in this. Empty uses "
                            + page.bar.terminalFound + "."
                          : "No terminal was found; name one, with what goes before the app's command "
                            + "(such as kitty -e)."
                    LineEdit {
                        width: parent.width
                        mono: true
                        text: page.choice.terminal || ""
                        placeholderText: page.bar.terminalFound || "kitty -e"
                        onCommit: function (v) { page.set({ terminal: v }) }
                    }
                }

            }

            // -----------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Power menu"

                FieldRow {
                    width: parent.width
                    label: "Buttons"
                    hint: "Log out, Reboot and Shut down ask first."
                    Flow {
                        width: parent.width
                        spacing: Theme.gap
                        Repeater {
                            model: [
                                { id: "lock", label: "Lock" },
                                { id: "logout", label: "Log out" },
                                { id: "suspend", label: "Suspend" },
                                { id: "reboot", label: "Reboot" },
                                { id: "shutdown", label: "Shut down" }
                            ]
                            Toggle {
                                required property var modelData
                                text: modelData.label
                                checked: (page.choice.power_items || []).indexOf(modelData.id) >= 0
                                onToggled: {
                                    var id = modelData.id
                                    var now = (page.choice.power_items || []).filter(function (i) { return i !== id })
                                    if (checked)
                                        now.push(id)
                                    page.set({ power_items: now })
                                }
                            }
                        }
                    }
                }
                FieldRow {
                    width: parent.width
                    label: "Layout"
                    Dropdown {
                        width: 260
                        model: ["In a row", "In a column"]
                        currentIndex: page.choice.power_layout === "column" ? 1 : 0
                        onActivated: function (index) { page.set({ power_layout: index === 1 ? "column" : "row" }) }
                    }
                }
                FieldRow {
                    width: parent.width
                    label: "Icons"
                    hint: page.bar.nerdFont ? "" : "Icons need a Nerd Font; without one the buttons show words."
                    Toggle {
                        checked: page.choice.power_icons !== false
                        onToggled: page.set({ power_icons: checked })
                    }
                }

                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "What each button runs. One left empty runs the command shown."
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                }

                Repeater {
                    model: [
                        { id: "lock", label: "Lock" },
                        { id: "logout", label: "Log out" },
                        { id: "suspend", label: "Suspend" },
                        { id: "reboot", label: "Reboot" },
                        { id: "shutdown", label: "Shut down" }
                    ]

                    FieldRow {
                        id: powerRow
                        required property var modelData
                        readonly property string fallback: (page.bar.power || {})[modelData.id] || ""

                        width: parent.width
                        label: modelData.label
                        LineEdit {
                            width: parent.width
                            mono: true
                            text: page.choice["power_" + powerRow.modelData.id] || ""
                            placeholderText: powerRow.fallback
                            onCommit: function (v) {
                                var change = {}
                                change["power_" + powerRow.modelData.id] = v
                                page.set(change)
                            }
                        }
                    }
                }
            }
        }
    }
}
