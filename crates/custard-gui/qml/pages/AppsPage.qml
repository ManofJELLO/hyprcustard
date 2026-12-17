import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// Which app opens links, folders and each kind of file, and the terminal.
// The engine finds the apps and says what is the case now
// (default_apps.rs); a pick here is written at once.
Item {
    id: page

    readonly property var view: App.state.apps || ({})
    readonly property var rows: page.view.rows || []
    readonly property var terminal: page.view.terminal || ({})
    readonly property var envLines: page.view.envLines || []

    function look() {
        if (page.visible && App.ready)
            App.run("apps.refresh", {})
    }
    readonly property bool ready: App.ready
    onReadyChanged: page.look()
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
                text: "A choice is written to ~/.config/mimeapps.list as you make it, where every app "
                      + "looks. The Save button at the top is only for the Hyprland pages."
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

            Item {
                Layout.preferredHeight: Theme.pad
            }
        }
    }
}
