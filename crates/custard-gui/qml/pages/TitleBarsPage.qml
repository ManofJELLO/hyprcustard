import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// Title bars on windows, from the hyprbars plugin.
//
// The bar's settings are look options, shown and saved the way the Look
// page's are. Above them: whether the plugin is there to draw anything, and
// the buttons, which are a list rather than options. Beside them, the
// preview: hyprbars itself, in a nested Hyprland, on two windows.
LookPage {
    id: barsPage

    section: "titlebars"

    readonly property var bars: App.titlebars
    readonly property var buttons: barsPage.bars.buttons
    readonly property bool managed: barsPage.buttons !== null && barsPage.buttons !== undefined
    readonly property var hand: barsPage.bars.hand || []
    readonly property var actions: barsPage.bars.actions || []

    // The action list as the dropdown shows it: the named ones, then the
    // way out to a command of one's own.
    readonly property var actionLabels: barsPage.actions.map(a => a.label).concat(["A command of my own"])

    function setButton(index, changes) {
        var b = JSON.parse(JSON.stringify(barsPage.buttons[index]))
        for (var k in changes)
            b[k] = changes[k]
        App.run("bars.setButton", { index: index, button: b })
    }

    // Their buttons Save cannot comment out, by line.
    readonly property string stuckLines: barsPage.hand.filter(function (h) { return !h.movable })
                                                      .map(function (h) { return h.line }).join(", ")
    // Line numbers of their own add_button calls: "lines 40, 46".
    readonly property string handLines: {
        var out = barsPage.hand.map(h => String(h.line))
        return (out.length === 1 ? "line " : "lines ") + out.join(", ")
    }

    sidePane: Component {
        ShaderPreview {
            bars: true
            shaderPath: barsPage.bars.previewPath || ""
            shaderName: "title bars"
            ready: barsPage.bars.built === true
            notReady: "hyprbars is not installed: the Plugin page under this one installs it"
        }
    }

    topExtras: Component {
        ColumnLayout {
            spacing: Theme.pad

            // --- is there a plugin to draw them? -----------------------------
            Card {
                Layout.fillWidth: true
                // Nothing to say once it is loaded.
                visible: !App.barsLoaded
                title: barsPage.bars.built ? "hyprbars is not loaded" : "hyprbars is not installed"

                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                    text: barsPage.bars.built
                          ? "It is built, but your session is not running it, so nothing here "
                            + "shows on your windows yet. Enable it on the Plugin page under this "
                            + "one, then Reload there. The preview runs it either way."
                          : "hyprbars comes from hyprwm's own hyprland-plugins repository. The "
                            + "Plugin page under this one installs it with hyprpm. You can set "
                            + "everything here first; it is saved behind a check that the plugin "
                            + "is loaded."
                }
            }

            // --- loading it at login ------------------------------------------
            Card {
                Layout.fillWidth: true
                visible: (barsPage.bars.built === true && barsPage.bars.hyprpmAtLogin !== true)
                         || barsPage.bars.loadAtLogin === true
                title: "Loading it at login"

                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: barsPage.bars.loadAtLogin ? Theme.fgDim : Theme.warn
                    font.pixelSize: Theme.fontSize
                    text: !barsPage.bars.loadAtLogin
                          ? "Nothing in hyprland.lua runs hyprpm reload, which is what loads the "
                            + "plugins hyprpm has enabled, so hyprbars would not load at login by "
                            + "itself. If you load plugins some other way, leave this be."
                          : barsPage.bars.loadAtLoginSaved
                          ? "The look block runs hyprpm reload at login, loading every plugin "
                            + "hyprpm has enabled."
                          : "Save adds hyprpm reload at login to the look block:"
                }

                Text {
                    width: parent.width
                    visible: barsPage.bars.loadAtLogin === true && barsPage.bars.loadAtLoginSaved !== true
                    text: "hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"hyprpm reload\")\nend)"
                    color: Theme.fgDim
                    font.family: Theme.monoFamily
                    font.pixelSize: Theme.fontSizeSmall
                }

                ButtonRow {
                    spacing: Theme.gap
                    PillButton {
                        visible: !barsPage.bars.loadAtLogin
                        primary: true
                        text: "Load it at login"
                        tooltip: "Run hyprpm reload when Hyprland starts, from the look block"
                        onClicked: App.run("bars.loadAtLogin", { on: true })
                    }
                    PillButton {
                        visible: barsPage.bars.loadAtLogin === true
                        text: barsPage.bars.loadAtLoginSaved ? "Take it out" : "Don't"
                        onClicked: App.run("bars.loadAtLogin", { on: false })
                    }
                }
            }

            // --- the color scheme sets their colors --------------------------
            Card {
                Layout.fillWidth: true
                visible: barsPage.bars.schemeColors === true
                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                    text: barsPage.bars.schemeWins
                          ? "Your color scheme colors the bar and its title, through the Colors "
                            + "page's Hyprland file. Its line comes after the look block in "
                            + "hyprland.lua, so it wins over a bar or title color set here, and "
                            + "the preview shows the scheme's. Move that line above the look block "
                            + "to let this page decide."
                          : "Your color scheme colors the bar and its title, through the Colors "
                            + "page's Hyprland file, and the preview shows it. The look block "
                            + "comes after that file's line in hyprland.lua, so a bar or title "
                            + "color set here wins over the scheme's."
                }
            }

            // --- buttons -----------------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Buttons"
                subtitle: "From the edge of the bar inward. A click focuses the window, then runs "
                          + "the button's action. The preview shows changes at once; your windows "
                          + "get them when you save."
                spacing: Theme.pad

                // Their own, while the app sets none.
                Text {
                    width: parent.width
                    visible: !barsPage.managed
                    wrapMode: Text.WordWrap
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                    text: barsPage.hand.length > 0
                          ? "Your hyprland.lua adds " + App.plural(barsPage.hand.length, "button")
                            + " (" + barsPage.handLines + "). They stay yours until you bring them "
                            + "here or start over; either way Save comments your lines out, so no "
                            + "button is drawn twice."
                          : "No buttons yet: the bar shows only the title. Start with the usual "
                            + "three (close, maximize, and float or tile), or add your own."
                }

                ButtonRow {
                    visible: !barsPage.managed
                    spacing: Theme.gap

                    PillButton {
                        visible: barsPage.hand.some(h => h.button !== null)
                        primary: true
                        text: "Bring them here"
                        tooltip: "Edit your own buttons on this page"
                        onClicked: App.run("bars.takeTheirs", {})
                    }
                    PillButton {
                        primary: barsPage.hand.length === 0
                        text: barsPage.hand.length > 0 ? "Start over with the usual three"
                                                       : "Add the usual three"
                        onClicked: App.run("bars.startButtons", {})
                    }
                    PillButton {
                        visible: barsPage.hand.length === 0
                        text: "Add one"
                        onClicked: App.run("bars.addButton", {})
                    }
                }

                // By count, not by the list: every state push brings a new
                // list, and a model that changed with it would rebuild each
                // row, a size slider in mid-drag included.
                Repeater {
                    model: barsPage.managed ? barsPage.buttons.length : 0

                    Rectangle {
                        id: buttonRow
                        required property int index
                        readonly property var modelData: (barsPage.managed && barsPage.buttons[buttonRow.index])
                                                         || ({ bg: "#00000000", fg: "#00000000", icon: "", size: 14, action: "", actionName: "custom" })
                        readonly property bool custom: buttonRow.modelData.actionName === "custom"

                        width: parent.width
                        implicitHeight: buttonColumn.implicitHeight + Theme.gap * 2
                        color: "transparent"
                        radius: Theme.radiusSmall

                        Inset {
                            anchors.fill: parent
                            z: -1
                            radius: parent.radius
                        }

                        Column {
                            id: buttonColumn
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: Theme.gap
                            spacing: Theme.gap

                            RowLayout {
                                width: parent.width
                                spacing: Theme.gap

                                // The button as the bar draws it, near enough.
                                Rectangle {
                                    Layout.preferredWidth: 26
                                    Layout.preferredHeight: 26
                                    radius: 13
                                    color: buttonRow.modelData.bg
                                    border.width: 1
                                    border.color: Theme.border

                                    Text {
                                        anchors.centerIn: parent
                                        text: buttonRow.modelData.icon
                                        color: buttonRow.modelData.fg
                                        font.pixelSize: 14
                                    }
                                }

                                ColorButton {
                                    value: buttonRow.modelData.bg
                                    tooltip: "The button's color"
                                    onClicked: barsPage.pickColor(buttonRow.modelData.bg, function (c, done) {
                                        if (done)
                                            barsPage.setButton(buttonRow.index, { bg: c })
                                    })
                                }
                                ColorButton {
                                    value: buttonRow.modelData.fg
                                    tooltip: "The icon's color"
                                    onClicked: barsPage.pickColor(buttonRow.modelData.fg, function (c, done) {
                                        if (done)
                                            barsPage.setButton(buttonRow.index, { fg: c })
                                    })
                                }

                                LineEdit {
                                    id: iconEdit
                                    Layout.preferredWidth: 64
                                    placeholderText: "icon"
                                    text: buttonRow.modelData.icon
                                    ToolTip.visible: hovered
                                    ToolTip.delay: 600
                                    ToolTip.text: "A letter, a symbol, or a Nerd Font glyph, in the title's font"
                                    onCommit: function (v) {
                                        if (v !== buttonRow.modelData.icon)
                                            barsPage.setButton(buttonRow.index, { icon: v })
                                    }
                                }

                                Dropdown {
                                    id: actionPick
                                    Layout.fillWidth: true
                                    Layout.minimumWidth: 140
                                    model: barsPage.actionLabels
                                    currentIndex: {
                                        var i = barsPage.actions.findIndex(a => a.id === buttonRow.modelData.actionName)
                                        return i >= 0 ? i : barsPage.actions.length
                                    }
                                    onActivated: function (i) {
                                        actionPick.currentIndex = Qt.binding(function () {
                                            var j = barsPage.actions.findIndex(a => a.id === buttonRow.modelData.actionName)
                                            return j >= 0 ? j : barsPage.actions.length
                                        })
                                        // Picking "A command of my own" on a button that
                                        // already has one keeps its command.
                                        var custom = barsPage.actions.findIndex(a => a.id === buttonRow.modelData.actionName) < 0
                                        if (i >= barsPage.actions.length && custom)
                                            return
                                        var command = i < barsPage.actions.length ? barsPage.actions[i].command : ""
                                        if (command !== buttonRow.modelData.action)
                                            barsPage.setButton(buttonRow.index, { action: command })
                                    }
                                }

                                PillButton {
                                    compact: true
                                    text: "↑"
                                    enabled: buttonRow.index > 0
                                    tooltip: "Toward the edge of the bar"
                                    onClicked: App.run("bars.moveButton", { index: buttonRow.index, delta: -1 })
                                }
                                PillButton {
                                    compact: true
                                    text: "↓"
                                    enabled: buttonRow.index < barsPage.buttons.length - 1
                                    tooltip: "Toward the title"
                                    onClicked: App.run("bars.moveButton", { index: buttonRow.index, delta: 1 })
                                }
                                PillButton {
                                    compact: true
                                    danger: true
                                    text: "×"
                                    tooltip: "Take this button off"
                                    onClicked: App.run("bars.removeButton", { index: buttonRow.index })
                                }
                            }

                            LineEdit {
                                width: parent.width
                                visible: buttonRow.custom
                                mono: true
                                placeholderText: "A command to run, such as notify-send hello"
                                text: buttonRow.modelData.action
                                onCommit: function (v) {
                                    if (v.trim() !== buttonRow.modelData.action)
                                        barsPage.setButton(buttonRow.index, { action: v.trim() })
                                }
                            }

                            LabeledSlider {
                                id: sizeSlider
                                width: parent.width
                                label: "Size"
                                from: 6
                                to: 40
                                stepSize: 1
                                integer: true
                                Component.onCompleted: sizeSlider.value = buttonRow.modelData.size
                                Connections {
                                    target: buttonRow
                                    function onModelDataChanged() {
                                        if (!sizeSlider.pressed)
                                            sizeSlider.value = buttonRow.modelData.size
                                    }
                                }
                                onSettled: function (v) {
                                    if (Math.round(v) !== buttonRow.modelData.size)
                                        barsPage.setButton(buttonRow.index, { size: Math.round(v) })
                                }
                            }
                        }
                    }
                }

                Text {
                    width: parent.width
                    visible: barsPage.managed && barsPage.hand.length > 0
                    wrapMode: Text.WordWrap
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSizeSmall
                    text: "Your hyprland.lua adds " + App.plural(barsPage.hand.length, "button")
                          + " of its own (" + barsPage.handLines + "). Save comments "
                          + (barsPage.hand.length === 1 ? "it" : "them") + " out, so each "
                          + "button is drawn once."
                          + (barsPage.stuckLines !== ""
                             ? " Except line " + barsPage.stuckLines + ", which shares its line "
                               + "with other code: comment that out by hand, or the plugin draws "
                               + "it as well."
                             : "")
                }

                ButtonRow {
                    visible: barsPage.managed
                    spacing: Theme.gap

                    PillButton {
                        text: "Add a button"
                        onClicked: App.run("bars.addButton", {})
                    }
                    PillButton {
                        text: "Stop setting buttons here"
                        tooltip: barsPage.hand.length > 0
                                 ? "Leave the buttons to your own lines in hyprland.lua"
                                 : "Leave the buttons out of the look block; with none of your "
                                   + "own, the bar has none"
                        onClicked: App.run("bars.leaveButtons", {})
                    }
                }
            }
        }
    }
}
