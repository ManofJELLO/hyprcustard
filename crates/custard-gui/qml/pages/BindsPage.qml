import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// Desktop keys, shader keybinds, and the calls made once at session start.
Item {
    id: page

    function updateBind(bind, changes) {
        var copy = { id: bind.id, enabled: bind.enabled, key: bind.key, action: bind.action }
        for (var k in changes)
            copy[k] = changes[k]
        App.run("bind.update", { bind: copy })
    }

    function updateStartup(entry, changes) {
        var copy = { id: entry.id, enabled: entry.enabled, action: entry.action }
        for (var k in changes)
            copy[k] = changes[k]
        App.run("startup.update", { startup: copy })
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
                text: "Desktop keys are saved as you change them. The shader keys and startup "
                      + "actions under them wait for the Save button at the top."
            }

            DesktopKeysCard {
                Layout.fillWidth: true
            }

            // ---------------------------------------------------------------
            // Keybinds
            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Shader keys"
                subtitle: "Each bind looks the plugin up when the key is pressed rather than when " +
                          "the config is read, so it still exists — and says so — if the plugin " +
                          "failed to load."

                PillButton {
                    text: "Add shader key"
                    primary: true
                    onClicked: App.run("bind.add", {})
                }
            }

            EmptyState {
                Layout.fillWidth: true
                visible: App.binds.length === 0
                title: "No shader keys"
                body: "Add one to toggle a shader without opening this app."
            }

            Repeater {
                model: App.binds

                Card {
                    id: bindCard

                    required property var modelData

                    Layout.fillWidth: true

                    // Wraps when the card is too narrow for it all.
                    ButtonRow {
                        spacing: Theme.gap

                        LineEdit {
                            width: Math.min(200, parent.width)
                            mono: true
                            placeholderText: "SUPER + W"
                            text: bindCard.modelData.key
                            onCommit: function (v) {
                                page.updateBind(bindCard.modelData, { key: v.trim() })
                            }
                        }

                        Toggle {
                            height: Theme.rowHeight
                            text: "enabled"
                            checked: bindCard.modelData.enabled
                            onToggled: page.updateBind(bindCard.modelData, { enabled: checked })
                        }

                        PillButton {
                            text: "Try it"
                            enabled: App.hyprlandRunning && App.pluginLoaded
                            tooltip: App.hyprlandRunning
                                     ? "Run this action now, without saving"
                                     : "Hyprland is not running"
                            onClicked: App.run("live.apply", { action: bindCard.modelData.action })
                        }

                        PillButton {
                            text: "Remove"
                            danger: true
                            onClicked: App.run("bind.remove", { id: bindCard.modelData.id })
                        }
                    }

                    ActionEditor {
                        width: parent.width
                        action: bindCard.modelData.action
                        onEdited: function (action) {
                            page.updateBind(bindCard.modelData, { action: action })
                        }
                    }
                }
            }

            // ---------------------------------------------------------------
            // Startup actions
            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                Layout.topMargin: Theme.pad
                title: "At session start"
                subtitle: "Class shaders and other one-off calls, run from hyprland.start. " +
                          "Layer shaders have their own page and are written here automatically."

                PillButton {
                    text: "Add startup action"
                    primary: true
                    onClicked: App.run("startup.add", {})
                }
            }

            Repeater {
                model: App.startup

                Card {
                    id: startCard

                    required property var modelData

                    Layout.fillWidth: true

                    ButtonRow {
                        spacing: Theme.gap

                        Toggle {
                            height: Theme.rowHeight
                            text: "enabled"
                            checked: startCard.modelData.enabled
                            onToggled: page.updateStartup(startCard.modelData, { enabled: checked })
                        }

                        PillButton {
                            text: "Try it"
                            enabled: App.hyprlandRunning && App.pluginLoaded
                            onClicked: App.run("live.apply", { action: startCard.modelData.action })
                        }

                        PillButton {
                            text: "Remove"
                            danger: true
                            onClicked: App.run("startup.remove", { id: startCard.modelData.id })
                        }
                    }

                    ActionEditor {
                        width: parent.width
                        action: startCard.modelData.action
                        onEdited: function (action) {
                            page.updateStartup(startCard.modelData, { action: action })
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
