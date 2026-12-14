import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// Where things are, how the block is written, and what the app looks like.
Item {
    id: page

    // Close and open again, for a font chosen here. Not over unsaved work,
    // which a restart would lose: the toast says so instead.
    function restartApp() {
        if (App.anyUnsaved || App.hyprpmBusy) {
            Backend.notify("Save or discard your changes first: restarting now would lose them.", true)
            return
        }
        if (!Backend.restartAfterExit()) {
            Backend.notify("hyprcustard could not restart itself. Close it and open it again.", true)
            return
        }
        App.previewStop()
        Qt.quit()
    }

    function updateSettings(changes) {
        var copy = JSON.parse(JSON.stringify(App.settings))
        for (var k in changes)
            copy[k] = changes[k]
        App.run("settings.update", { settings: copy })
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
                text: "Settings are kept as soon as you change them."
            }

            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Files"

                FieldRow {
                    width: parent.width
                    label: "Hyprland config"
                    hint: "The file the managed block is written into."

                    LineEdit {
                        width: parent.width
                        mono: true
                        text: App.settings.config_path || ""
                        onCommit: function (v) {
                            page.updateSettings({ config_path: v.trim() })
                        }
                    }
                }

                // The files it loads with require or dofile, which the app
                // reads too: what they set, start and bind, and the lines it
                // takes over there.
                Text {
                    readonly property var cf: App.state.configFiles || ({ files: [], unfollowed: [] })
                    width: parent.width
                    visible: cf.files.length > 0 || cf.unfollowed.length > 0
                    wrapMode: Text.WordWrap
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    text: {
                        var out = ""
                        if (cf.files.length > 0)
                            out = "It loads " + cf.files.join(", ") + ", which are read too. A "
                                + "setting of yours the app takes over is commented out in the "
                                + "file it is in, backed up first; the app's own blocks only go "
                                + "into the config above."
                        if (cf.unfollowed.length > 0)
                            out += (out ? " " : "") + "Not followed, since which file it loads is "
                                + "only worked out as Hyprland runs: " + cf.unfollowed.map(function (u) {
                                    return u.call + " (" + App.lineIn(u) + ")"
                                }).join(", ") + ". What that sets, the app cannot see."
                        return out
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Shader folder"
                    hint: "Scanned for .glsl files, one level of subfolders deep."

                    LineEdit {
                        width: parent.width
                        mono: true
                        text: App.state.shaderDir || ""
                        onCommit: function (v) {
                            App.run("config.update", { shaderDir: v.trim() })
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Backups to keep"
                    hint: "Per file, in ~/.config/hyprcustard/backups."

                    LineEdit {
                        width: 100
                        mono: true
                        text: String(App.settings.backups_to_keep === undefined
                                     ? 10 : App.settings.backups_to_keep)
                        onCommit: function (v) {
                            var n = parseInt(v, 10)
                            if (!isNaN(n))
                                page.updateSettings({ backups_to_keep: Math.max(0, n) })
                        }
                    }
                }
            }

            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "What the block writes"

                FieldRow {
                    width: parent.width
                    label: "Shader paths"
                    hint: "Write the folder once as a local and build paths from it, rather than " +
                          "repeating it on every line."

                    Toggle {
                        checked: App.state.useShaderDirVariable !== false
                        onToggled: App.run("config.update", { useShaderDirVariable: checked })
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Load the plugin"
                    hint: "Loading at session start rather than at config-parse time means a bad " +
                          "build costs you shaders for one session instead of your desktop."

                    Dropdown {
                        width: parent.width
                        model: [
                            { id: "none", label: "Leave it to me" },
                            { id: "hyprpm", label: "hyprpm reload" },
                            { id: "manual", label: "hyprctl plugin load …" }
                        ]
                        textRole: "label"
                        currentIndex: {
                            var m = App.state.loadMode || "none"
                            return m === "hyprpm" ? 1 : (m === "manual" ? 2 : 0)
                        }
                        onActivated: function (index) {
                            App.run("config.update",
                                    { loadMode: ["none", "hyprpm", "manual"][index] })
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    visible: App.state.loadMode === "manual"
                    label: "Plugin .so"

                    LineEdit {
                        width: parent.width
                        mono: true
                        placeholderText: "~/.local/share/hyprland/plugins/HyprWindowShade.so"
                        text: App.state.pluginSoPath || ""
                        onCommit: function (v) {
                            App.run("config.update", { pluginSoPath: v.trim() })
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Startup delay"
                    hint: "Zero applies layer and class shaders directly in the start handler. " +
                          "Raise it only if the plugin finishes loading after that runs — the " +
                          "calls are then re-issued through a delayed hyprctl instead."

                    LabeledSlider {
                        width: parent.width
                        from: 0
                        to: 10
                        stepSize: 0.5
                        label: App.state.startupDelaySecs > 0
                               ? "delayed by " + App.state.startupDelaySecs + "s"
                               : "no delay"
                        value: App.state.startupDelaySecs || 0
                        onSettled: function (v) {
                            App.run("config.update", { startupDelaySecs: v })
                        }
                    }
                }
            }

            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Behavior"

                FieldRow {
                    width: parent.width
                    label: "Reload Hyprland after saving"
                    hint: "Runs hyprctl reload so new rules take effect without logging out."

                    Toggle {
                        checked: App.settings.reload_after_save === true
                        onToggled: page.updateSettings({ reload_after_save: checked })
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Reload shaders after editing one"
                    hint: "The plugin already reloads a shader when its mtime changes, so this is " +
                          "only worth turning on if that does not take on your setup."

                    Toggle {
                        checked: App.settings.reload_shaders_after_edit === true
                        onToggled: page.updateSettings({ reload_shaders_after_edit: checked })
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Keep it in the tray"
                    hint: "An icon in your bar's tray. Closing the window leaves hyprcustard running "
                          + "there; click the icon to open it, or right-click it to quit."

                    Toggle {
                        checked: App.settings.tray === true
                        onToggled: page.updateSettings({ tray: checked })
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Start at login"
                    hint: App.state.autostart === true
                          ? "A block at the end of " + App.state.configPathDisplay + " starts hyprcustard "
                            + "in the tray when Hyprland starts. Turning this off takes the block out."
                          : "Adds a block to the end of " + App.state.configPathDisplay + " that starts "
                            + "hyprcustard in the tray when Hyprland starts, without opening its window. "
                            + "A backup is made first."

                    Toggle {
                        checked: App.state.autostart === true
                        onToggled: App.run("app.autostart", { on: checked })
                    }
                }
            }

            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "This app's look"
                subtitle: "How hyprcustard itself looks — for your Hyprland look, see the "
                          + "Look and Themes pages. Slate, Gruvbox dark and Gruvbox light are built in. Anything "
                          + "else is a TOML file in " +
                          App.state.themeDir + ", which can override as few colors as you like."

                FieldRow {
                    width: parent.width
                    label: "Style"
                    hint: "Neumorphic shapes are raised and pressed in, with soft shadows. "
                          + "Neubrutalism draws thick outlines and hard, offset shadows. "
                          + "Frosted acrylic lets the desktop show through the window, "
                          + "blurred by Hyprland, with frosted cards floating over it."

                    Dropdown {
                        // In the order of settings::STYLES.
                        readonly property var styles: ["neumorphic", "neubrutalism", "acrylic"]
                        width: parent.width
                        model: ["Neumorphic", "Neubrutalism", "Frosted acrylic"]
                        currentIndex: Math.max(0, styles.indexOf(App.settings.style))
                        onActivated: function (index) {
                            page.updateSettings({ style: styles[index] })
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Styled text caret"
                    hint: "Draws the blinking caret in text fields, here and in the bar's launcher, "
                          + "in the style: a bright line in a blue-to-amber glow in frosted acrylic, "
                          + "a thick block with a hard shadow in neubrutalism, a softly lit accent "
                          + "line in neumorphic."

                    Toggle {
                        checked: App.settings.caret === true
                        onToggled: page.updateSettings({ caret: checked })
                    }
                }

                LabeledSlider {
                    visible: App.settings.style === "acrylic"
                    width: parent.width
                    label: "Window opacity (percent): lower shows more of the desktop"
                    from: 30
                    to: 95
                    stepSize: 1
                    integer: true
                    value: Math.round((App.settings.acrylic_opacity || 0.7) * 100)
                    markValue: 70
                    onSettled: function (v) { page.updateSettings({ acrylic_opacity: v / 100 }) }
                }
                OpacityNote {
                    width: parent.width
                    visible: App.settings.style === "acrylic" && follows
                    member: "app"
                }
                Text {
                    visible: App.settings.style === "acrylic"
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSizeSmall
                    text: "The window around the cards is a lighter tint that follows this. "
                          + "The blur is Hyprland's: with blur off on the Look page, the desktop "
                          + "shows through sharp. Popups and dialogs stay solid, as nothing "
                          + "blurs what is under them inside the window."
                }

                FieldRow {
                    width: parent.width
                    label: "App colors"
                    hint: "Slate is hyprcustard's own look. System follows your Qt colors, so the " +
                          "app matches the rest of your desktop and changes with it. Color scheme " +
                          "wears the scheme last applied on the Colors page."

                    Dropdown {
                        width: parent.width
                        model: App.themes
                        textRole: "name"
                        currentIndex: {
                            for (var i = 0; i < App.themes.length; ++i)
                                if (App.themes[i].id === (App.state.theme && App.state.theme.id))
                                    return i
                            return 0
                        }
                        onActivated: function (index) {
                            App.run("config.update", { theme: App.themes[index].id })
                        }
                    }
                }

                FieldRow {
                    id: fontRow
                    width: parent.width
                    label: "Font"
                    hint: "Following the system uses the font Qt is given by qt6ct or your desktop; the "
                          + "GTK and Qt page sets that. A monospaced font is used for code and values too. "
                          + "A change shows once hyprcustard restarts."

                    readonly property var families: Qt.fontFamilies()
                    // Chosen since the app started: it shows after a restart.
                    readonly property bool changed: (App.settings.font || "") !== Backend.startupAppFont()

                    RowLayout {
                        width: parent.width
                        spacing: Theme.gapSmall

                        Dropdown {
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            model: ["Follow the system (" + Backend.systemFontFamily() + ")"]
                                   .concat(fontRow.families)
                            currentIndex: {
                                const f = App.settings.font || ""
                                return f === "" ? 0 : fontRow.families.indexOf(f) + 1
                            }
                            onActivated: function (index) {
                                page.updateSettings({ font: index === 0 ? "" : fontRow.families[index - 1] })
                            }
                        }
                        PillButton {
                            visible: fontRow.changed
                            primary: true
                            text: "Restart now"
                            tooltip: "Close hyprcustard and open it again in the new font"
                            onClicked: page.restartApp()
                        }
                    }
                }

                ButtonRow {
                    width: parent.width
                    spacing: Theme.gapSmall

                    PillButton {
                        text: "Write an example theme"
                        tooltip: "Creates example.toml in the theme folder, with every color " +
                                 "documented"
                        onClicked: App.run("theme.writeExample", {})
                    }
                    PillButton {
                        text: "Reload themes"
                        onClicked: App.run("theme.reload", {})
                    }
                }

                Flow {
                    width: parent.width
                    spacing: Theme.gapSmall

                    Repeater {
                        model: [
                            { name: "bg", c: Theme.bg },
                            { name: "surface", c: Theme.surface },
                            { name: "border", c: Theme.border },
                            { name: "fg", c: Theme.fg },
                            { name: "muted", c: Theme.muted },
                            { name: "accent", c: Theme.accent },
                            { name: "accentAlt", c: Theme.accentAlt },
                            { name: "ok", c: Theme.ok },
                            { name: "warn", c: Theme.warn },
                            { name: "error", c: Theme.error }
                        ]

                        Column {
                            required property var modelData
                            spacing: 3

                            Rectangle {
                                width: 46
                                height: 28
                                radius: Theme.radiusSmall
                                color: parent.modelData.c
                                border.width: 1
                                border.color: Theme.border
                            }
                            Text {
                                text: parent.modelData.name
                                color: Theme.muted
                                font.pixelSize: Theme.fontSizeSmall
                            }
                        }
                    }
                }
            }

            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                visible: App.problems.length > 0 || App.missingShaders.length > 0
                title: "Problems"

                Repeater {
                    model: App.problems

                    Text {
                        required property string modelData
                        width: parent.width
                        text: "•  " + modelData
                        color: Theme.error
                        font.pixelSize: Theme.fontSize
                        wrapMode: Text.WordWrap
                    }
                }

                Repeater {
                    model: App.missingShaders

                    Text {
                        required property var modelData
                        width: parent.width
                        text: "•  " + modelData.path + " is referenced but not on disk"
                        color: Theme.warn
                        font.pixelSize: Theme.fontSize
                        wrapMode: Text.WordWrap
                    }
                }
            }

            // ---------------------------------------------------------------
            // Leaving: everything the app wrote into the config, out again.
            Card {
                id: removal
                Layout.fillWidth: true
                title: "Take hyprcustard out of your config"
                subtitle: "Removes everything it wrote into your Hyprland config, in every file "
                          + "it loads, and puts back each line of yours it commented out, exactly "
                          + "as it was. The lines that load its colors in other apps come out too. "
                          + "Each file is backed up first."

                readonly property var plan: App.state.removal || null

                Row {
                    spacing: Theme.gap

                    PillButton {
                        text: removal.plan ? "Look again" : "See what it would change"
                        onClicked: App.run("app.removePlan")
                    }
                    PillButton {
                        visible: removal.plan !== null && removal.plan.files.length > 0
                        text: "Take hyprcustard out"
                        danger: true
                        onClicked: App.confirm(
                            "Take hyprcustard out of your config?",
                            "The files listed are changed, each backed up first in "
                            + "~/.config/hyprcustard/backups. Your Hyprland settings are your "
                            + "own again once Hyprland reloads.",
                            "Take it out", true,
                            function () { App.run("app.removeAll") })
                    }
                }

                Repeater {
                    model: removal.plan ? removal.plan.files : []

                    Column {
                        id: fileRow
                        required property var modelData
                        width: parent.width
                        spacing: 2

                        Text {
                            width: parent.width
                            text: fileRow.modelData.path
                            color: Theme.fg
                            font.family: Theme.monoFamily
                            font.pixelSize: Theme.fontSizeSmall
                            elide: Text.ElideMiddle
                        }
                        Text {
                            width: parent.width
                            leftPadding: Theme.gap
                            text: fileRow.modelData.what.join("; ")
                            color: Theme.fgDim
                            font.pixelSize: Theme.fontSizeSmall
                            wrapMode: Text.WordWrap
                        }
                    }
                }

                Text {
                    width: parent.width
                    visible: removal.plan !== null
                    text: removal.plan && removal.plan.files.length === 0
                          ? "There is nothing of hyprcustard's in your config to take out."
                          : "Left as they are:"
                    color: Theme.fg
                    font.pixelSize: Theme.fontSizeSmall
                    wrapMode: Text.WordWrap
                }
                Repeater {
                    model: removal.plan ? removal.plan.kept : []

                    Text {
                        required property string modelData
                        width: parent.width
                        leftPadding: Theme.gap
                        text: "•  " + modelData
                        color: Theme.muted
                        font.pixelSize: Theme.fontSizeSmall
                        wrapMode: Text.WordWrap
                    }
                }
            }

            // ---------------------------------------------------------------
            // What someone helping would ask first, shown before it is copied.
            Card {
                id: report
                Layout.fillWidth: true
                title: "Reporting a problem"
                // Says so once copied, until the details are looked at again.
                property bool copied: false
                subtitle: "Open an issue at github.com/ManofJELLO/hyprcustard/issues and paste these "
                          + "details into it. They are shown here first: paths in your home folder "
                          + "are written from ~, and nothing else about you is in them."

                Row {
                    spacing: Theme.gap

                    PillButton {
                        text: App.state.report ? "Look again" : "Show the details"
                        onClicked: {
                            report.copied = false
                            App.run("app.report")
                        }
                    }
                    PillButton {
                        visible: !!App.state.report
                        text: report.copied ? "Copied" : "Copy"
                        labels: ["Copy", "Copied"]
                        primary: true
                        onClicked: {
                            reportText.selectAll()
                            reportText.copy()
                            reportText.deselect()
                            report.copied = true
                        }
                    }
                }

                TextEdit {
                    id: reportText
                    width: parent.width
                    visible: !!App.state.report
                    readOnly: true
                    selectByMouse: true
                    wrapMode: TextEdit.Wrap
                    text: App.state.report || ""
                    color: Theme.fgDim
                    selectionColor: Theme.accent
                    font.family: Theme.monoFamily
                    font.pixelSize: Theme.fontSizeSmall
                }
            }

            Card {
                Layout.fillWidth: true
                title: "About"

                Row {
                    width: parent.width
                    spacing: Theme.gap

                    Image {
                        width: 64
                        height: 64
                        source: "qrc:/qt/qml/dev/hyprcustard/gui/icons/hyprcustard.png"
                        sourceSize.width: 128
                        sourceSize.height: 128
                        smooth: true
                    }

                    Text {
                        width: parent.width - 64 - Theme.gap
                        anchors.verticalCenter: parent.verticalCenter
                        wrapMode: Text.WordWrap
                        color: Theme.muted
                        font.pixelSize: Theme.fontSizeSmall
                        text: "hyprcustard " + App.appVersion + " — a theming GUI for Hyprland, "
                              + "including the HyprWindowShade shader plugin. It writes into blocks "
                              + "of its own, comments out any line of yours it takes over, and backs "
                              + "each file up first."
                    }
                }
            }

            Item {
                Layout.preferredHeight: Theme.pad
            }
        }
    }
}
