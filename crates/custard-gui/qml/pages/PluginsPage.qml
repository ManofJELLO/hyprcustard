import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// Installing, updating and loading the app's two Hyprland plugins, the
// shaders' and the title bars', with hyprpm.
//
// Everything here shells out to `hyprpm`, which takes minutes when it rebuilds
// against a new Hyprland and asks for a password partway through. So the page
// is built around the output rather than around the buttons: what it is doing
// is the part worth looking at.
Item {
    id: page

    // What `hyprpm list` last said.
    property var pluginStatus: ({ installed: false, plugins: [] })
    property int logLines: 0
    // True when the last line is a progress bar, which the next one replaces.
    property bool lastTransient: false
    // Auto-scroll, until the reader turns it off to look at something.
    property bool follow: true

    readonly property bool hyprpmPresent: page.pluginStatus.installed === true
    readonly property string statusError: page.pluginStatus.error || ""
    readonly property bool busy: App.hyprpmBusy

    Component.onCompleted: page.refreshStatus()

    function refreshStatus() {
        page.pluginStatus = App.hyprpmStatus()
    }

    function updateSettings(changes) {
        var copy = JSON.parse(JSON.stringify(App.settings))
        for (var k in changes)
            copy[k] = changes[k]
        App.run("settings.update", { settings: copy })
    }

    function appendLine(line, isTransient) {
        // hyprpm redraws its progress bar with a carriage return. On a
        // terminal that overwrites the line; here it would be hundreds of
        // near-identical rows, so the new frame takes the old one's place.
        if (page.lastTransient) {
            var cut = log.text.lastIndexOf("\n")
            log.text = cut >= 0 ? log.text.substring(0, cut) : ""
            page.logLines = Math.max(0, page.logLines - 1)
        }
        page.lastTransient = isTransient === true

        log.append(line)
        page.logLines += 1

        // A Hyprland rebuild prints tens of thousands of lines, and none of
        // the early ones matter once it has got that far.
        if (page.logLines > 6000) {
            var kept = log.text.split("\n").slice(-3000)
            log.text = kept.join("\n")
            page.logLines = kept.length
        }
        if (page.follow)
            page.scrollToEnd()
    }

    function scrollToEnd() {
        var bar = logScroll.ScrollBar.vertical
        bar.position = Math.max(0, 1 - bar.size)
    }

    Connections {
        target: App.backend

        // The Fishsticks & Custard page runs its jobs through the same
        // signals; their output is its own.
        function onHyprpmStarted(label) {
            if (App.jobOwner !== "hyprpm")
                return
            page.appendLine("", false)
            page.appendLine("── " + label + " ──", false)
        }

        function onHyprpmOutput(line, isTransient) {
            if (App.jobOwner !== "hyprpm")
                return
            page.appendLine(line, isTransient)
        }

        function onHyprpmFinished(ok, message) {
            if (App.jobOwner !== "hyprpm")
                return
            page.appendLine(message, false)
            page.refreshStatus()
        }
    }

    // The output pane wants all the room there is, but this window is often a
    // tile half the height of the screen, so the page scrolls like the others
    // and the pane is never less than a few lines.
    PageScroll {
        id: scroll
        anchors.fill: parent

        ColumnLayout {
            width: Math.min(scroll.availableWidth, Theme.contentMax)
            x: Math.round((scroll.availableWidth - width) / 2)
            spacing: Theme.pad

            // ---------------------------------------------------------------
            // What works on every plugin
            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "hyprpm"
                subtitle: "Hyprland's plugin manager. It builds plugins against the Hyprland you are "
                          + "running, so they have to be updated whenever Hyprland is. It asks for "
                          + "your password for the parts that write outside your home directory."

                Badge {
                    text: page.hyprpmPresent ? "hyprpm found" : "hyprpm not installed"
                    tint: page.hyprpmPresent ? Theme.ok : Theme.error
                }

                Text {
                    width: parent.width
                    visible: !page.hyprpmPresent
                    text: "hyprpm comes with Hyprland — on Arch it is the hyprpm package. Without "
                          + "it, the plugins have to be built and loaded by hand."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSize
                    wrapMode: Text.WordWrap
                }

                Text {
                    width: parent.width
                    visible: page.statusError !== ""
                    text: page.statusError
                    color: Theme.error
                    font.pixelSize: Theme.fontSize
                    wrapMode: Text.WordWrap
                }

                ButtonRow {
                    PillButton {
                        text: "Update all"
                        enabled: page.hyprpmPresent && !page.busy
                        tooltip: "hyprpm update — rebuilds every plugin against the Hyprland you "
                                 + "are running now. This is the slow one."
                        onClicked: App.hyprpm("update", "")
                    }
                    PillButton {
                        text: "Update in a terminal"
                        enabled: page.hyprpmPresent && !page.busy
                        tooltip: "Runs hyprpm update in a terminal window instead, where sudo asks "
                                 + "for the password the way it always has"
                        onClicked: App.hyprpmInTerminal("update", "")
                    }
                    PillButton {
                        text: "Reload"
                        enabled: page.hyprpmPresent && !page.busy
                        tooltip: "hyprpm reload — load enabled plugins into the running compositor"
                        onClicked: App.hyprpm("reload", "")
                    }
                    PillButton {
                        text: "Check again"
                        tooltip: "Run hyprpm list and read the answer"
                        onClicked: page.refreshStatus()
                    }
                }
            }

            // ---------------------------------------------------------------
            // Output
            // ---------------------------------------------------------------
            Rectangle {
                Layout.fillWidth: true
                // Under the hyprpm card, in sight whichever plugin's button
                // was pressed.
                Layout.preferredHeight: Math.max(240, Math.round(scroll.availableHeight * 0.4))
                // As a Card's: room between neighbors' shadows.
                Layout.topMargin: Math.max(0, (Theme.cardGap - Theme.pad) / 2)
                Layout.bottomMargin: Math.max(0, (Theme.cardGap - Theme.pad) / 2)
                color: "transparent"
                radius: Theme.radius

                Raised {
                    anchors.fill: parent
                    z: -1
                    radius: parent.radius
                }

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: Theme.pad
                    spacing: Theme.gap

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Theme.controlGap

                        Text {
                            text: page.busy ? App.hyprpmLabel : "Output"
                            color: Theme.fg
                            font.pixelSize: Theme.fontSizeLarge
                            font.weight: Font.DemiBold
                        }

                        // A build says nothing for minutes at a time; this is how
                        // the window shows it has not died.
                        Badge {
                            visible: page.busy
                            text: "running"
                            tint: Theme.accent

                            SequentialAnimation on opacity {
                                running: page.busy
                                loops: Animation.Infinite
                                NumberAnimation { to: 0.35; duration: 700 }
                                NumberAnimation { to: 1.0; duration: 700 }
                            }
                        }

                        Item {
                            Layout.fillWidth: true
                        }

                        Text {
                            text: "Follow"
                            color: Theme.muted
                            font.pixelSize: Theme.fontSizeSmall
                        }

                        Toggle {
                            checked: page.follow
                            onToggled: {
                                page.follow = checked
                                if (page.follow)
                                    page.scrollToEnd()
                            }
                        }

                        PillButton {
                            text: "Clear"
                            enabled: page.logLines > 0
                            onClicked: {
                                log.text = ""
                                page.logLines = 0
                                page.lastTransient = false
                            }
                        }

                        PillButton {
                            text: "Cancel"
                            danger: true
                            enabled: page.busy
                            tooltip: "Stop hyprpm and whatever it is building"
                            onClicked: App.hyprpmCancel()
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        color: Theme.bgAlt
                        radius: Theme.radiusSmall
                        border.width: 1
                        border.color: Theme.border

                        ScrollView {
                            id: logScroll
                            anchors.fill: parent
                            anchors.margins: 1
                            clip: true

                            // With nothing in it to scroll, the pane should not
                            // swallow the wheel: on a short window the page
                            // behind it is the thing that needs to move.
                            Component.onCompleted: contentItem.interactive = Qt.binding(
                                function () {
                                    return contentItem.contentHeight > contentItem.height
                                })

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

                        EmptyState {
                            anchors.centerIn: parent
                            width: parent.width - 2 * Theme.pad
                            visible: page.logLines === 0
                            title: "Nothing has run yet"
                            body: "Install, Update and Reload print what they are doing here."
                        }
                    }
                }
            }

            // ---------------------------------------------------------------
            // Each plugin
            // ---------------------------------------------------------------
            PluginCard {
                Layout.fillWidth: true
                pluginStatus: page.pluginStatus
                pluginName: App.settings.plugin_name || "HyprWindowShade"
                repoUrl: App.settings.plugin_repo_url || ""
                loadedNow: App.pluginLoaded
                subtitle: "Draws the shaders on windows and layers, for the Effects and Shaders pages."

                FieldRow {
                    width: parent.width
                    label: "Repository"
                    hint: "Where Install takes the plugin from. Change it to install a fork."

                    LineEdit {
                        width: parent.width
                        mono: true
                        text: App.settings.plugin_repo_url || ""
                        onCommit: function (v) {
                            page.updateSettings({ plugin_repo_url: v.trim() })
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Plugin name"
                    hint: "What hyprpm calls it — the name enable, disable and remove take."

                    LineEdit {
                        width: 260
                        mono: true
                        text: App.settings.plugin_name || "HyprWindowShade"
                        onCommit: function (v) {
                            page.updateSettings({ plugin_name: v.trim() })
                        }
                    }
                }
            }

            PluginCard {
                Layout.fillWidth: true
                pluginStatus: page.pluginStatus
                pluginName: App.titlebars.pluginName || "CustardBars"
                repoUrl: App.titlebars.repoUrl || ""
                repoName: App.titlebars.repoName || "HyprWindowShade"
                canRemove: false
                loadedNow: App.barsLoaded
                subtitle: "Draws the title bars. It comes in the HyprWindowShade repository, beside "
                          + "the shader plugin."
                note: "Install adds the repository; then Enable marks CustardBars to be "
                      + "loaded, and Reload loads it now."
                removeNote: "hyprpm removes a whole repository, which would take the shader "
                            + "plugin with it, so here it can only be disabled. "
                            + "To remove both: hyprpm remove "
                            + (App.titlebars.repoName || "HyprWindowShade") + " in a terminal."
            }

            Item {
                Layout.preferredHeight: Theme.pad
            }
        }
    }
}
