import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// Which app opens links, folders and each kind of file, the terminal, the
// keyring and the apps that start at login. The engine finds the apps and
// says what is the case now (default_apps.rs, keyring.rs, login_apps.rs); a
// pick here is written at once.
Item {
    id: page

    readonly property var view: App.state.apps || ({})
    readonly property var rows: page.view.rows || []
    readonly property var terminal: page.view.terminal || ({})
    readonly property var envLines: page.view.envLines || []
    readonly property var keyring: page.view.keyring || ({})
    readonly property var login: page.view.login || ({})
    readonly property var loginEntries: page.login.entries || []
    // The lines of the user's own Hyprland config that start something at
    // login, so none of what starts with the session is out of sight.
    readonly property var loginConfig: page.login.config || []

    function look() {
        if (page.visible && App.ready)
            App.run("apps.refresh", {})
    }
    Component.onCompleted: page.look()
    onVisibleChanged: page.look()

    // Back from a terminal, where something may have been installed.
    Connections {
        target: Qt.application
        function onStateChanged() {
            if (Qt.application.state === Qt.ApplicationActive)
                page.look()
        }
    }

    component Note: Text {
        width: parent ? parent.width : 0
        wrapMode: Text.WordWrap
        color: Theme.muted
        font.pixelSize: Theme.fontSizeSmall
    }

    component AppRow: Column {
        id: row

        property var kind: ({})
        signal chose(string app)

        width: parent ? parent.width : 0
        spacing: Theme.gapSmall

        FieldRow {
            width: parent.width
            label: row.kind.label || ""
            hint: (row.kind.notes || []).join(" ")

            Row {
                spacing: Theme.controlGap

                Choice {
                    width: 320
                    labels: row.kind.labels || []
                    at: row.kind.at || 0
                    enabled: labels.length > 1
                    onChose: function (i) { row.chose(row.kind.ids[i]) }
                }
                PillButton {
                    visible: !!row.kind.wrap
                    text: "Open it in " + (page.terminal.now || "a terminal")
                    tooltip: "Chooses it, through a small .desktop file of hyprcustard's that starts "
                             + "the terminal with it"
                    onClicked: row.chose(row.kind.wrap)
                }
            }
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
                text: "A choice is written as you make it, to ~/.config/mimeapps.list and the other "
                      + "places every app looks. The Save button at the top is only for the Hyprland "
                      + "pages."
            }

            Card {
                Layout.fillWidth: true
                title: "Links and files"
                subtitle: "What opens when you click a link or a file. Where nothing is chosen, the first "
                          + "installed app that says it can does. The Keys page has a key for the main ones."

                Repeater {
                    // A count rather than the list: a new state changes what
                    // the rows say without making them again.
                    model: page.rows.length

                    AppRow {
                        id: fileRow
                        required property int index
                        kind: page.rows[fileRow.index] || ({})
                        onChose: function (app) { App.run("apps.set", { kind: fileRow.kind.id, app: app }) }
                    }
                }
            }

            Card {
                Layout.fillWidth: true
                title: "Terminal"
                subtitle: "Where programs without a window of their own open, such as btop or yazi: from "
                          + "hyprcustard, its bar, and the apps above that run in one."

                AppRow {
                    kind: page.terminal
                    onChose: function (app) { App.run("apps.setTerminal", { app: app }) }
                }
                Note {
                    visible: !!page.view.barTerminal
                    text: "The bar keeps its own, set on its page: " + (page.view.barTerminal || "")
                }
                FieldRow {
                    width: parent.width
                    visible: page.envLines.length === 0 || page.view.env === true
                    label: "Set TERMINAL too"
                    hint: "Launchers such as rofi and fuzzel, and many scripts, look there. Written to "
                          + App.configPathDisplay + " in a block of its own, for programs started from "
                          + "then on."
                    Toggle {
                        enabled: !!page.terminal.now || page.view.env === true
                        checked: page.view.env === true
                        onToggled: App.run("apps.env", { on: checked })
                    }
                }
                Repeater {
                    model: page.envLines.length
                    Note {
                        id: envLine
                        required property int index
                        readonly property var line: page.envLines[envLine.index] || ({})
                        text: "Your config sets TERMINAL itself, so that is left to you. "
                              + App.lineIn(envLine.line) + ":  " + (envLine.line.text || "")
                    }
                }
                Note {
                    visible: page.view.scanned === true && !page.view.terminalExec
                    text: "GTK apps find your terminal through xdg-terminal-exec, which is not installed. "
                          + "Nothing here needs it."
                }
            }

            Card {
                Layout.fillWidth: true
                visible: !!page.keyring.status
                title: "Keyring"
                subtitle: "Keeps the passwords apps save, such as your browser's, mail's and Git's, "
                          + "behind one password."

                Note {
                    text: page.keyring.status || ""
                }
                FieldRow {
                    width: parent.width
                    visible: page.keyring.installed === true
                    label: "Keyring"
                    hint: (page.keyring.notes || []).join(" ")

                    Choice {
                        width: 320
                        labels: page.keyring.labels || []
                        at: page.keyring.at || 0
                        enabled: labels.length > 1 && !page.keyring.theirs
                        onChose: function (i) { App.run("apps.keyring", { id: page.keyring.ids[i] }) }
                    }
                }
                Note {
                    visible: !!page.keyring.theirs
                    text: "Your own " + (page.keyring.theirs || "") + " says which one starts, so "
                          + "that is left to you."
                }
            }

            Card {
                Layout.fillWidth: true
                visible: !!page.login.status
                title: "Apps at login"
                subtitle: "What starts with the session: apps that ask to, such as a chat or sync app, "
                          + "from ~/.config/autostart and /etc/xdg/autostart, and what your Hyprland "
                          + "config starts itself."

                Note {
                    text: page.login.status || ""
                }
                FieldRow {
                    width: parent.width
                    visible: page.login.runner === "nobody" || page.login.runner === "ours"
                    label: "Start them"
                    hint: "hyprcustard starts the ones turned on below at each login, from a block at "
                          + "the end of " + App.configPathDisplay + ". One your config starts itself "
                          + "is skipped."
                    Toggle {
                        checked: page.login.runner === "ours"
                        onToggled: App.run("apps.loginRunner", { on: checked })
                    }
                }
                Repeater {
                    // A count rather than the list, as above.
                    model: page.loginEntries.length

                    FieldRow {
                        id: entryRow
                        required property int index
                        readonly property var entry: page.loginEntries[entryRow.index] || ({})
                        width: parent.width
                        label: entryRow.entry.name || ""
                        hint: [entryRow.entry.exec || ""].concat(entryRow.entry.notes || []).join("  ")

                        Row {
                            spacing: Theme.controlGap

                            Toggle {
                                checked: entryRow.entry.on === true
                                onToggled: App.run("apps.login", { id: entryRow.entry.id, on: checked })
                            }
                            PillButton {
                                visible: entryRow.entry.added === true
                                text: "Remove"
                                tooltip: "Takes out the entry hyprcustard added for it"
                                onClicked: App.run("apps.loginRemove", { id: entryRow.entry.id })
                            }
                        }
                    }
                }
                Note {
                    visible: page.loginEntries.length === 0
                    text: "No app asks to start at login."
                }
                Note {
                    visible: page.loginConfig.length > 0
                    text: "Your Hyprland config starts these itself. Turning one off comments its line "
                          + "out, from your next login; turning it on puts the line back."
                }
                Repeater {
                    // A count rather than the list, as above.
                    model: page.loginConfig.length

                    FieldRow {
                        id: configRow
                        required property int index
                        readonly property var start: page.loginConfig[configRow.index] || ({})
                        width: parent.width
                        // A line that runs several commands has no one name.
                        label: configRow.start.named ? configRow.start.name : "Several commands"
                        hint: App.lineIn(configRow.start) + ":  " + (configRow.start.text || "")
                              + (configRow.start.alone === false
                                 ? "\nPart of the code around it, so change it in the file." : "")

                        Toggle {
                            // One that opens a function or a table, say,
                            // cannot be commented out by itself.
                            enabled: configRow.start.alone !== false
                            checked: configRow.start.on === true
                            onToggled: App.run("apps.configStart", {
                                file: configRow.start.file,
                                number: configRow.start.number,
                                text: configRow.start.text,
                                on: checked
                            })
                        }
                    }
                }
                Note {
                    visible: (page.login.elsewhere || 0) > 0
                    text: page.login.elsewhere === 1
                          ? "One more is only for other desktops, such as GNOME or KDE."
                          : (page.login.elsewhere || 0) + " more are only for other desktops, such as "
                            + "GNOME or KDE."
                }
                FieldRow {
                    width: parent.width
                    visible: (page.login.addIds || []).length > 0
                    label: "Add an app"
                    hint: "Puts an entry for it in ~/.config/autostart, which every desktop reads."

                    Choice {
                        width: 320
                        labels: ["Choose an app\u2026"].concat(page.login.addLabels || [])
                        at: 0
                        onChose: function (i) {
                            if (i > 0)
                                App.run("apps.loginAdd", { app: page.login.addIds[i - 1] })
                        }
                    }
                }
            }

            Item {
                Layout.preferredHeight: Theme.pad
            }
        }
    }
}
