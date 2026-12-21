import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// Border shaders: HyprWindowShade draws a shader on the ring around a
// window in place of its border. Border shaders carry no rule tags, so like
// layers these are plugin calls made at session start; a save also puts
// them on the running desktop.
Item {
    id: page

    readonly property var borders: App.borders
    readonly property var apps: page.borders.apps || []
    readonly property bool anyBorderShader: {
        for (var i = 0; i < App.shaders.length; ++i)
            if (App.shaders[i].isBorder === true)
                return true
        return false
    }

    function pathOf(ref) {
        return ref && ref.path ? ref.path : ""
    }

    function updateApp(app, changes) {
        var copy = JSON.parse(JSON.stringify(app))
        for (var k in changes)
            copy[k] = changes[k]
        App.run("border.updateApp", { app: copy })
    }

    function addApp(cls) {
        if (cls.trim() !== "")
            App.run("border.addApp", { "class": cls.trim() })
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
                label: "Saved with Save"
                text: "Border shaders are written with the Save button at the top. Saving also "
                      + "puts them on the running desktop, when HyprWindowShade is loaded."
            }

            Card {
                Layout.fillWidth: true
                visible: !page.anyBorderShader
                title: "No border shaders yet"
                subtitle: "A border shader is a .glsl file with a vec4 border(vec2 uv) function, "
                          + "written against Umbriel's border API, so the border effects of "
                          + "Umbriel's collection work. Put them in your shader folder ("
                          + App.shaderDirDisplay + "), or in a folder inside it such as "
                          + "umbriel/effects, and they are offered here."
            }

            // --- the focused window ---
            Card {
                Layout.fillWidth: true
                title: "The focused window"
                subtitle: "The border moves with the focus. While a border shader is on, the "
                          + "plugin widens your border to the width the shader asks for "
                          + "(// @border), and gives yours back when it goes."

                FieldRow {
                    width: parent.width
                    label: "Border"
                    hint: "activebordershader"

                    ShaderPicker {
                        width: parent.width
                        kind: "border"
                        placeholder: "your own border"
                        path: page.pathOf(page.borders.focused)
                        onPicked: function (path, duration, isDefault) {
                            App.run("border.setFocused", { path: path })
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    label: "Inside"
                    hint: "activewindowshader: over the window's content"

                    ShaderPicker {
                        width: parent.width
                        placeholder: "nothing"
                        path: page.pathOf(page.borders.focused_inside)
                        onPicked: function (path, duration, isDefault) {
                            App.run("border.setFocused", { path: path, inside: true })
                        }
                    }
                }

                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    text: "Umbriel's border presets come in pairs: an effect on the border and "
                          + "one over the window, on the same clock, and they travel together as "
                          + "the focus moves. Their colors are the Colors page's: its Border "
                          + "shaders row writes them."
                }
            }

            // --- by app ---
            Card {
                Layout.fillWidth: true
                title: "By app"
                subtitle: "A border shader on every window of one app. The focused window's "
                          + "border goes over it."

                RowLayout {
                    width: parent.width
                    spacing: Theme.gap

                    LineEdit {
                        id: classField
                        Layout.fillWidth: true
                        mono: true
                        placeholderText: "window class: kitty, firefox…"
                        onCommit: function (v) {
                            page.addApp(v)
                            text = ""
                        }
                    }

                    Dropdown {
                        Layout.preferredWidth: 150
                        visible: App.liveClasses.length > 0
                        model: ["open windows…"].concat(App.liveClasses)
                        currentIndex: 0
                        onActivated: function (index) {
                            if (index === 0)
                                return
                            page.addApp(App.liveClasses[index - 1])
                            currentIndex = 0
                        }
                    }

                    PillButton {
                        text: "Add"
                        primary: true
                        onClicked: {
                            page.addApp(classField.text)
                            classField.text = ""
                        }
                    }
                }
            }

            Repeater {
                model: page.apps

                Card {
                    id: appCard

                    required property var modelData

                    Layout.fillWidth: true
                    title: appCard.modelData["class"]

                    RowLayout {
                        width: parent.width
                        spacing: Theme.gap

                        Toggle {
                            text: "enabled"
                            checked: appCard.modelData.enabled
                            onToggled: page.updateApp(appCard.modelData, { enabled: checked })
                        }

                        Item {
                            Layout.fillWidth: true
                        }

                        PillButton {
                            text: "Remove"
                            danger: true
                            onClicked: App.run("border.removeApp", { id: appCard.modelData.id })
                        }
                    }

                    FieldRow {
                        width: parent.width
                        label: "Border"
                        hint: "classbordershader"

                        ShaderPicker {
                            width: parent.width
                            kind: "border"
                            placeholder: "pick a border shader"
                            path: page.pathOf(appCard.modelData.shader)
                            onPicked: function (path, duration, isDefault) {
                                page.updateApp(appCard.modelData,
                                               { shader: path === "" ? null : { path: path } })
                            }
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
