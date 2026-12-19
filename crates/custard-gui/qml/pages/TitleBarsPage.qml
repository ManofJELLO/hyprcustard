import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Effects
import dev.hyprcustard.gui

// Title bars on windows, from CustardBars, the app's own plugin.
//
// The bar's settings are look options, shown and saved the way the Look
// page's are. Above them: whether the plugin is there to draw anything, and
// the buttons, which are a list rather than options. Beside them, the
// preview: CustardBars itself, in a nested Hyprland, on two windows.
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

    // The app's style, as Settings names it.
    readonly property string styleName: ({ neumorphic: "neumorphic", neubrutalism: "neubrutalism",
                                           acrylic: "Frosted acrylic" })[barsPage.bars.style] || "neumorphic"
    readonly property bool follow: barsPage.bars.follow === true
    // Nothing about the bars set anywhere yet: matching the app is the
    // place to start.
    readonly property bool fresh: !barsPage.managed && barsPage.hand.length === 0 && barsPage.setHere === 0

    // Their buttons Save cannot comment out, by line.
    readonly property string stuckLines: App.linesIn(barsPage.hand.filter(function (h) { return !h.movable }))
    // Line numbers of their own add_button calls: "lines 40, 46".
    readonly property string handLines: App.linesIn(barsPage.hand)

    sidePane: Component {
        ShaderPreview {
            bars: true
            frameMax: barsPage.sideBySide ? 100000 : 200
            shaderPath: barsPage.bars.previewPath || ""
            shaderName: "title bars"
            ready: barsPage.bars.built === true
            notReady: "CustardBars is not installed: the Plugins page installs it"
        }
    }

    topExtras: Component {
        ColumnLayout {
            spacing: Theme.pad

            // --- hyprbars, which drew them before ------------------------------
            Card {
                Layout.fillWidth: true
                visible: barsPage.bars.oldLoaded === true || barsPage.bars.oldEnabled === true
                title: "hyprbars is still on"

                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: Theme.warn
                    font.pixelSize: Theme.fontSize
                    text: "The app draws title bars with its own plugin, CustardBars, now. hyprbars, "
                          + "which it used before, is still "
                          + (barsPage.bars.oldEnabled ? "enabled in hyprpm" : "loaded")
                          + ", and would draw its bars over these. Your settings from before are "
                          + "here, moved over: Save writes them for CustardBars."
                          + (barsPage.bars.oldEnabled ? ""
                             : " Something other than hyprpm loads it; take that out of your config.")
                }

                ButtonRow {
                    visible: barsPage.bars.oldEnabled === true
                    PillButton {
                        primary: true
                        text: "Disable hyprbars"
                        enabled: !App.hyprpmBusy
                        tooltip: "hyprpm disable hyprbars — it stays installed, with hyprwm's "
                                 + "other plugins"
                        onClicked: App.hyprpm("disable", barsPage.bars.oldName || "hyprbars")
                    }
                }
            }

            // --- is there a plugin to draw them? -----------------------------
            Card {
                Layout.fillWidth: true
                // Nothing to say once it is loaded.
                visible: !App.barsLoaded
                title: barsPage.bars.built ? "CustardBars is not loaded" : "CustardBars is not installed"

                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                    text: barsPage.bars.built
                          ? "It is built, but your session is not running it, so nothing here "
                            + "shows on your windows yet. Enable it on the Plugins page, "
                            + "then Reload there. The preview runs it either way."
                          : "CustardBars comes in the HyprWindowShade repository, beside the "
                            + "shader plugin. The Plugins page installs it with "
                            + "hyprpm. You can set "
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
                            + "plugins hyprpm has enabled, so CustardBars would not load at login by "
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

            // --- in the app's style ------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Style"
                spacing: Theme.pad

                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                    text: !barsPage.follow
                          ? "Match the app's " + barsPage.styleName + " style: the bar and its "
                            + "buttons drawn the way the app draws its own shapes, in your theme's "
                            + "colors. They change with the app's style, theme and color scheme. "
                            + "Anything you set further down still wins over the style."
                          : "The bars match the app's " + barsPage.styleName + " style and your "
                            + "theme's colors, from " + barsPage.bars.styleFile + ", which the app "
                            + "rewrites when the style, theme or scheme changes. Anything you set "
                            + "further down wins over the style. Window borders, corners and shadows "
                            + "stay as the Look page sets them. The buttons are the app's own "
                            + "marks, with nothing around them: a red hash to close, as on the "
                            + "bar's notification mark; a parted diamond in the title's color to "
                            + "maximize (whole while the window is maximized); and Hyprland's "
                            + "drop in your scheme's teal to float."
                            + (barsPage.bars.followSaved ? "" : " Save to put it on your windows.")
                }

                Text {
                    width: parent.width
                    visible: barsPage.follow && !barsPage.managed && barsPage.hand.length > 0
                    wrapMode: Text.WordWrap
                    color: Theme.warn
                    font.pixelSize: Theme.fontSize
                    text: "The style brings its own close, maximize and float buttons, so Save "
                          + "comments out yours (" + barsPage.handLines + "). To keep yours, bring "
                          + "them here under Buttons: the style then leaves its own out."
                }

                ButtonRow {
                    PillButton {
                        visible: !barsPage.follow
                        primary: barsPage.fresh
                        text: "Match the app's style"
                        tooltip: "Draw the title bars in the app's style and colors"
                        onClicked: App.run("bars.follow", { on: true })
                    }
                    PillButton {
                        visible: barsPage.follow
                        text: barsPage.bars.followSaved ? "Stop matching the app" : "Don't"
                        onClicked: App.run("bars.follow", { on: false })
                    }
                }
            }

            // --- which windows -----------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Which windows"

                Toggle {
                    id: floatingOnly
                    width: Math.min(implicitWidth, parent.width)
                    text: "Floating windows only"
                    checked: barsPage.bars.floatingOnly === true
                    onToggled: {
                        App.run("bars.floatingOnly", { on: floatingOnly.checked })
                        floatingOnly.checked = Qt.binding(() => barsPage.bars.floatingOnly === true)
                    }
                }

                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                    text: (barsPage.bars.floatingOnly
                           ? "Tiled windows have no bar, and move with your keys and mouse binds as "
                             + "before. A floating window has one, and you can drag it by its bar. "
                             + "The bar comes and goes as a window floats or tiles."
                           : "Every window has a bar. Turn this on to keep them to floating windows, "
                             + "which you can then drag by the bar, and leave tiled windows bare.")
                          + (barsPage.bars.floatingOnly !== barsPage.bars.floatingOnlySaved
                             ? " Save to keep it." : "")
                          + (barsPage.bars.floatingOnly
                             ? " The preview shows its windows with bars either way." : "")
                }
            }

            // --- the color scheme sets their colors --------------------------
            Card {
                Layout.fillWidth: true
                // In the app's style, the colors file leaves the bars alone.
                visible: barsPage.bars.schemeColors === true && !barsPage.follow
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
                    text: barsPage.follow
                          ? "The style draws close, maximize, and float or tile, in its own look."
                            + (barsPage.hand.length > 0
                               ? " Your hyprland.lua adds " + App.plural(barsPage.hand.length, "button")
                                 + " (" + barsPage.handLines + "), which Save comments out: bring them "
                                 + "here to keep them instead."
                               : " To change them, set your own here, starting from the style's.")
                          : barsPage.hand.length > 0
                          ? "Your hyprland.lua adds " + App.plural(barsPage.hand.length, "button")
                            + " (" + barsPage.handLines + "). They stay yours until you bring them "
                            + "here or start over; either way Save comments your lines out, so no "
                            + "button is drawn twice."
                          : "No buttons yet: the bar shows only the title. Start with the usual "
                            + "three (close, maximize, and float or tile), or add your own."
                }

                ButtonRow {
                    visible: !barsPage.managed

                    PillButton {
                        visible: barsPage.hand.some(h => h.button !== null)
                        primary: true
                        text: "Bring them here"
                        tooltip: "Edit your own buttons on this page"
                        onClicked: App.run("bars.takeTheirs", {})
                    }
                    PillButton {
                        visible: barsPage.follow
                        text: "Set my own"
                        tooltip: "Edit the buttons here, starting from the style's three"
                        onClicked: App.run("bars.startButtons", { fromStyle: true })
                    }
                    PillButton {
                        visible: !barsPage.follow
                        primary: barsPage.hand.length === 0
                        text: barsPage.hand.length > 0 ? "Start over with the usual three"
                                                       : "Add the usual three"
                        onClicked: App.run("bars.startButtons", {})
                    }
                    PillButton {
                        visible: !barsPage.follow && barsPage.hand.length === 0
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
                        readonly property bool pictured: (buttonRow.modelData.image || "") !== ""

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
                                spacing: Theme.controlGap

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
                                        visible: !buttonRow.pictured
                                        text: buttonRow.modelData.icon
                                        color: buttonRow.modelData.fg
                                        font.pixelSize: 14
                                    }

                                    // Its picture, white, tinted in the icon's color as
                                    // the plugin tints it.
                                    Image {
                                        id: picture
                                        anchors.centerIn: parent
                                        visible: false
                                        width: 18
                                        height: 18
                                        fillMode: Image.PreserveAspectFit
                                        smooth: true
                                        mipmap: true
                                        source: buttonRow.pictured ? "file://" + buttonRow.modelData.image : ""
                                    }
                                    MultiEffect {
                                        visible: buttonRow.pictured
                                        source: picture
                                        anchors.fill: picture
                                        colorization: 1.0
                                        colorizationColor: buttonRow.modelData.fg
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
                                    ToolTip.text: buttonRow.pictured
                                                  ? "Shown in place of the picture if it cannot be read"
                                                  : "A letter, a symbol, or a Nerd Font glyph, in the title's font"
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
                                    mark: "up"
                                    Accessible.name: "Move up"
                                    enabled: buttonRow.index > 0
                                    tooltip: "Toward the edge of the bar"
                                    onClicked: App.run("bars.moveButton", { index: buttonRow.index, delta: -1 })
                                }
                                PillButton {
                                    compact: true
                                    mark: "down"
                                    Accessible.name: "Move down"
                                    enabled: buttonRow.index < barsPage.buttons.length - 1
                                    tooltip: "Toward the title"
                                    onClicked: App.run("bars.moveButton", { index: buttonRow.index, delta: 1 })
                                }
                                PillButton {
                                    compact: true
                                    danger: true
                                    mark: "close"
                                    Accessible.name: "Remove"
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

                            // A picture on it: the app's marks, or one from their config.
                            RowLayout {
                                width: parent.width
                                visible: buttonRow.pictured
                                spacing: Theme.gap
                                Text {
                                    Layout.fillWidth: true
                                    elide: Text.ElideMiddle
                                    color: Theme.fgDim
                                    font.pixelSize: Theme.fontSizeSmall
                                    text: "Picture: " + (buttonRow.modelData.image || "")
                                          + (buttonRow.modelData.activeWhen
                                             ? ", another while " + buttonRow.modelData.activeWhen : "")
                                }
                                PillButton {
                                    compact: true
                                    text: "Use the text"
                                    tooltip: "Take the picture off, and show the icon text instead"
                                    onClicked: barsPage.setButton(buttonRow.index, { image: "", imageActive: "",
                                                                                    activeWhen: "", iconSize: 0 })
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
                             ? " Except " + barsPage.stuckLines + ", which shares its line "
                               + "with other code: comment that out by hand, or the plugin draws "
                               + "it as well."
                             : "")
                }

                ButtonRow {
                    visible: barsPage.managed

                    PillButton {
                        text: "Add a button"
                        onClicked: App.run("bars.addButton", {})
                    }
                    PillButton {
                        text: "Stop setting buttons here"
                        tooltip: barsPage.follow
                                 ? "Go back to the style's buttons"
                                 : barsPage.hand.length > 0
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
