import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// Keyboards, mice, touchpads, touchscreens and tablets.
//
// The settings are look options, shown and saved the way the Look page's
// are. Above them, the keyboard's layouts, which are a list rather than
// three comma strings. A touchpad's, touchscreen's or tablet's settings show
// only while one is connected.
//
// A change that could leave someone unable to undo it — swapped buttons, a
// layout they cannot type in — asks to be kept, and goes back by itself if
// no one answers: see Main.qml's "Keep these settings?".
LookPage {
    id: inputPage

    section: "input"

    readonly property var inputState: App.input
    readonly property var kb: inputPage.inputState.keyboard
                              || ({ layouts: [{ layout: "us", variant: "" }], switch: "", caps: "", compose: "", other: [] })
    readonly property var devices: inputPage.inputState.devices || ({})
    readonly property var deviceList: inputPage.inputState.deviceList || []
    // The names, as text, so a state push that changes only values keeps
    // the rows, and a slider is not rebuilt mid-drag.
    readonly property string deviceNames: inputPage.deviceList.map(d => d.name).join("|")

    // Hyprland is asked which devices there are when the page shows.
    function lookForDevices() {
        if (inputPage.visible && App.ready)
            App.run("input.scanDevices", {})
    }
    onVisibleChanged: inputPage.lookForDevices()

    // The system's layouts and options, asked for once: they never change
    // while the app runs, and are too large to send with every state.
    property var xkb: ({ layouts: [], variants: ({}), switch: [], caps: [], compose: [] })
    Component.onCompleted: {
        inputPage.lookForDevices()
        var x = App.queryJson("xkb", {})
        if (x && x.layouts)
            inputPage.xkb = x
    }
    readonly property bool haveList: inputPage.xkb.layouts.length > 0

    function setKeyboard(changes) {
        var k = JSON.parse(JSON.stringify(inputPage.kb))
        for (var c in changes)
            k[c] = changes[c]
        App.run("input.setKeyboard", k)
    }

    function setLayout(index, changes) {
        var ls = JSON.parse(JSON.stringify(inputPage.kb.layouts))
        for (var c in changes)
            ls[index][c] = changes[c]
        inputPage.setKeyboard({ layouts: ls })
    }

    function moveLayout(index, delta) {
        var ls = JSON.parse(JSON.stringify(inputPage.kb.layouts))
        var to = index + delta
        if (to < 0 || to >= ls.length)
            return
        var item = ls.splice(index, 1)[0]
        ls.splice(to, 0, item)
        inputPage.setKeyboard({ layouts: ls })
    }

    function removeLayout(index) {
        var ls = JSON.parse(JSON.stringify(inputPage.kb.layouts))
        ls.splice(index, 1)
        inputPage.setKeyboard({ layouts: ls })
    }

    // "Add a layout" opens a row to choose one in; nothing changes on the
    // desktop until one is chosen.
    property bool adding: false

    function variantsOf(layout) {
        return (inputPage.xkb.variants || ({}))[layout] || []
    }

    // "" is the first entry of each option list: none.
    function optionIndex(list, code) {
        var i = list.findIndex(e => e.code === code)
        return i >= 0 ? i + 1 : 0
    }

    // What LookOptionRow edits a device's own settings through.
    component DeviceHost: QtObject {
        property var device: ({})
        readonly property var byKey: {
            var m = ({})
            var fields = (device || {}).fields || []
            for (var i = 0; i < fields.length; ++i)
                m[fields[i].key] = fields[i]
            return m
        }
        function parentOf(key) {
            return ""
        }
        // Each goes on the desktop once let go, where a risky one asks to be
        // kept, as the guarded options do.
        function tryLive(key, value) {
        }
        function set(key, value) {
            var o = byKey[key]
            // A click that moved nothing must not start setting it here.
            if (o && !o.overridden && JSON.stringify(o.value) === JSON.stringify(value))
                return
            App.run("input.setDevice", { name: device.name, field: key, value: value })
        }
        function hyprHex(value) {
            return App.hyprHex(value)
        }
    }

    bottomExtras: Component {
        Card {
            title: "Each device"
            subtitle: "Settings of a device's own, over the ones above: a mouse slower than the "
                      + "touchpad, a second keyboard in another layout, the touchpad off while a "
                      + "mouse is plugged in. Saved like the rest."
            spacing: Theme.pad

            Text {
                width: parent.width
                visible: inputPage.deviceList.length === 0
                wrapMode: Text.WordWrap
                color: Theme.muted
                font.pixelSize: Theme.fontSizeSmall
                text: inputPage.inputState.devicesScanned ? "Hyprland lists no keyboard, mouse or touchpad."
                                                          : "Asking Hyprland which devices there are…"
            }

            Repeater {
                model: inputPage.deviceNames === "" ? [] : inputPage.deviceNames.split("|")

                Column {
                    id: deviceRow
                    required property int index
                    readonly property var device: inputPage.deviceList[deviceRow.index] || ({})
                    readonly property var keys: (deviceRow.device.fields || []).map(f => f.key)
                    // Open while it has settings of its own; a click opens or
                    // closes it, and nothing else does.
                    property bool open: (deviceRow.device.count || 0) > 0

                    width: parent.width
                    spacing: Theme.gap

                    DeviceHost {
                        id: deviceHost
                        device: deviceRow.device
                    }

                    RowLayout {
                        width: parent.width
                        spacing: Theme.gap
                        PillButton {
                            compact: true
                            text: deviceRow.open ? "▾" : "▸"
                            tooltip: deviceRow.open ? "Fold its settings away" : "Show its settings"
                            onClicked: deviceRow.open = !deviceRow.open
                        }
                        Text {
                            Layout.fillWidth: true
                            text: deviceRow.device.name || ""
                            elide: Text.ElideMiddle
                            color: Theme.fg
                            font.family: Theme.monoFamily
                            font.pixelSize: Theme.fontSize
                        }
                        Text {
                            text: [
                                ({ keyboard: "Keyboard", mouse: "Mouse", touchpad: "Touchpad" })[deviceRow.device.kind] || "",
                                deviceRow.device.connected ? "" : "not connected",
                                deviceRow.device.count > 0
                                    ? deviceRow.device.count + " of its own" : ""
                            ].filter(s => s !== "").join(" · ")
                            color: Theme.muted
                            font.pixelSize: Theme.fontSizeSmall
                        }
                        PillButton {
                            compact: true
                            visible: (deviceRow.device.count || 0) > 0
                            text: "Reset all"
                            tooltip: "Stop giving this device settings of its own: it follows the ones "
                                     + "above again once you save."
                            onClicked: App.run("input.resetDevice", { name: deviceRow.device.name })
                        }
                    }

                    Repeater {
                        model: deviceRow.open ? deviceRow.keys : []
                        LookOptionRow {
                            required property var modelData
                            host: deviceHost
                            key: modelData
                            resetFn: function (k) {
                                App.run("input.resetDevice", { name: deviceRow.device.name, field: k })
                            }
                            resetTip: "Stop setting this for this device: it follows the setting above again."
                        }
                    }
                }
            }
        }
    }

    topExtras: Component {
        ColumnLayout {
            spacing: Theme.pad

            // --- keyboard layouts ------------------------------------------
            Card {
                Layout.fillWidth: true
                title: "Keyboard layouts"
                subtitle: inputPage.kb.layouts.length > 1
                          ? "The first is the one you start with."
                          : "Add another to switch between them."

                Repeater {
                    model: inputPage.kb.layouts.length

                    RowLayout {
                        id: layoutRow
                        required property int index
                        readonly property var layout: inputPage.kb.layouts[layoutRow.index] || ({ layout: "", variant: "" })
                        readonly property var variants: inputPage.variantsOf(layoutRow.layout.layout)
                        width: parent ? parent.width : 0
                        spacing: Theme.controlGap

                        Dropdown {
                            id: layoutPick
                            visible: inputPage.haveList
                            Layout.fillWidth: true
                            Layout.preferredWidth: 3
                            model: inputPage.xkb.layouts.map(e => e.name)
                            currentIndex: inputPage.xkb.layouts.findIndex(e => e.code === layoutRow.layout.layout)
                            onActivated: function (i) {
                                layoutPick.currentIndex = Qt.binding(function () {
                                    return inputPage.xkb.layouts.findIndex(e => e.code === layoutRow.layout.layout)
                                })
                                var code = inputPage.xkb.layouts[i].code
                                if (code !== layoutRow.layout.layout)
                                    inputPage.setLayout(layoutRow.index, { layout: code, variant: "" })
                            }
                        }
                        Dropdown {
                            id: variantPick
                            visible: inputPage.haveList
                            enabled: layoutRow.variants.length > 0
                            Layout.fillWidth: true
                            Layout.preferredWidth: 3
                            model: ["Standard"].concat(layoutRow.variants.map(e => e.name))
                            currentIndex: inputPage.optionIndex(layoutRow.variants, layoutRow.layout.variant)
                            onActivated: function (i) {
                                variantPick.currentIndex = Qt.binding(function () {
                                    return inputPage.optionIndex(layoutRow.variants, layoutRow.layout.variant)
                                })
                                var code = i === 0 ? "" : layoutRow.variants[i - 1].code
                                if (code !== layoutRow.layout.variant)
                                    inputPage.setLayout(layoutRow.index, { variant: code })
                            }
                        }
                        // No list on this system: the codes themselves.
                        LineEdit {
                            visible: !inputPage.haveList
                            Layout.fillWidth: true
                            mono: true
                            placeholderText: "layout, such as us"
                            text: layoutRow.layout.layout
                            onCommit: function (value) {
                                if (value.trim() !== layoutRow.layout.layout)
                                    inputPage.setLayout(layoutRow.index, { layout: value.trim() })
                            }
                        }
                        LineEdit {
                            visible: !inputPage.haveList
                            Layout.fillWidth: true
                            mono: true
                            placeholderText: "variant, or empty"
                            text: layoutRow.layout.variant
                            onCommit: function (value) {
                                if (value.trim() !== layoutRow.layout.variant)
                                    inputPage.setLayout(layoutRow.index, { variant: value.trim() })
                            }
                        }
                        PillButton {
                            compact: true
                            mark: "up"
                            Accessible.name: "Move up"
                            enabled: layoutRow.index > 0
                            tooltip: "Move up: the first is the one you start with"
                            onClicked: inputPage.moveLayout(layoutRow.index, -1)
                        }
                        PillButton {
                            compact: true
                            mark: "down"
                            Accessible.name: "Move down"
                            enabled: layoutRow.index < inputPage.kb.layouts.length - 1
                            tooltip: "Move down"
                            onClicked: inputPage.moveLayout(layoutRow.index, 1)
                        }
                        PillButton {
                            compact: true
                            mark: "close"
                            Accessible.name: "Remove"
                            enabled: inputPage.kb.layouts.length > 1
                            tooltip: "Remove this layout"
                            onClicked: inputPage.removeLayout(layoutRow.index)
                        }
                    }
                }

                // The row for a layout being added.
                RowLayout {
                    visible: inputPage.adding && inputPage.haveList
                    width: parent.width
                    spacing: Theme.controlGap

                    Dropdown {
                        id: addPick
                        Layout.fillWidth: true
                        readonly property var free: inputPage.xkb.layouts.filter(
                            e => !inputPage.kb.layouts.some(l => l.layout === e.code))
                        model: ["Choose a layout…"].concat(addPick.free.map(e => e.name))
                        currentIndex: 0
                        onActivated: function (i) {
                            addPick.currentIndex = 0
                            if (i === 0)
                                return
                            var ls = JSON.parse(JSON.stringify(inputPage.kb.layouts))
                            ls.push({ layout: addPick.free[i - 1].code, variant: "" })
                            inputPage.adding = false
                            inputPage.setKeyboard({ layouts: ls })
                        }
                    }
                    PillButton {
                        compact: true
                        mark: "close"
                        Accessible.name: "Don't add one"
                        tooltip: "Don't add one"
                        onClicked: inputPage.adding = false
                    }
                }

                ButtonRow {
                    PillButton {
                        text: "Add a layout"
                        enabled: !inputPage.adding
                        onClicked: {
                            if (inputPage.haveList) {
                                inputPage.adding = true
                                return
                            }
                            // No list: a row to type a code in, starting as US English.
                            var ls = JSON.parse(JSON.stringify(inputPage.kb.layouts))
                            ls.push({ layout: "us", variant: "" })
                            inputPage.setKeyboard({ layouts: ls })
                        }
                    }
                    PillButton {
                        visible: inputPage.inputState.keyboardSetHere === true
                        text: "Reset"
                        tooltip: "Stop setting the layouts here. Once you save, your own config's "
                                 + "layouts apply again, or US English if it sets none."
                        onClicked: App.run("input.resetKeyboard", {})
                    }
                }

                GridLayout {
                    width: parent.width
                    columns: 2
                    columnSpacing: Theme.pad
                    rowSpacing: Theme.controlGap
                    visible: inputPage.haveList

                    Text {
                        visible: inputPage.kb.layouts.length > 1
                        text: "Switch layouts with"
                        color: Theme.fgDim
                        font.pixelSize: Theme.fontSize
                    }
                    Dropdown {
                        id: switchPick
                        visible: inputPage.kb.layouts.length > 1
                        Layout.fillWidth: true
                        model: ["Nothing"].concat(inputPage.xkb.switch.map(e => e.name))
                        currentIndex: inputPage.optionIndex(inputPage.xkb.switch, inputPage.kb.switch)
                        onActivated: function (i) {
                            switchPick.currentIndex = Qt.binding(function () {
                                return inputPage.optionIndex(inputPage.xkb.switch, inputPage.kb.switch)
                            })
                            var code = i === 0 ? "" : inputPage.xkb.switch[i - 1].code
                            if (code !== inputPage.kb.switch)
                                inputPage.setKeyboard({ switch: code })
                        }
                    }

                    Text {
                        text: "Caps Lock"
                        color: Theme.fgDim
                        font.pixelSize: Theme.fontSize
                    }
                    Dropdown {
                        id: capsPick
                        Layout.fillWidth: true
                        model: ["Caps Lock, as usual"].concat(inputPage.xkb.caps.map(e => e.name))
                        currentIndex: inputPage.optionIndex(inputPage.xkb.caps, inputPage.kb.caps)
                        onActivated: function (i) {
                            capsPick.currentIndex = Qt.binding(function () {
                                return inputPage.optionIndex(inputPage.xkb.caps, inputPage.kb.caps)
                            })
                            var code = i === 0 ? "" : inputPage.xkb.caps[i - 1].code
                            if (code !== inputPage.kb.caps)
                                inputPage.setKeyboard({ caps: code })
                        }
                    }

                    Text {
                        text: "Compose key"
                        color: Theme.fgDim
                        font.pixelSize: Theme.fontSize
                    }
                    Dropdown {
                        id: composePick
                        Layout.fillWidth: true
                        model: ["None"].concat(inputPage.xkb.compose.map(e => e.name))
                        currentIndex: inputPage.optionIndex(inputPage.xkb.compose, inputPage.kb.compose)
                        onActivated: function (i) {
                            composePick.currentIndex = Qt.binding(function () {
                                return inputPage.optionIndex(inputPage.xkb.compose, inputPage.kb.compose)
                            })
                            var code = i === 0 ? "" : inputPage.xkb.compose[i - 1].code
                            if (code !== inputPage.kb.compose)
                                inputPage.setKeyboard({ compose: code })
                        }
                    }
                }

                Text {
                    width: parent.width
                    visible: inputPage.haveList && inputPage.kb.layouts.length > 1 && inputPage.kb.switch === ""
                    wrapMode: Text.WordWrap
                    color: Theme.warn
                    font.pixelSize: Theme.fontSizeSmall
                    text: "Nothing switches between the layouts yet: pick a key above, or bind one "
                          + "on the Keys page."
                }
                Text {
                    width: parent.width
                    visible: (inputPage.kb.other || []).length > 0
                    wrapMode: Text.WordWrap
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    text: "Also kept as they are: " + (inputPage.kb.other || []).join(", ") + "."
                }
                Text {
                    width: parent.width
                    visible: !inputPage.haveList
                    wrapMode: Text.WordWrap
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    text: "This system has no list of keyboard layouts (xkeyboard-config), so "
                          + "they are typed as codes: us, de, fr. An unknown one leaves the "
                          + "keyboard as it was."
                }

                LineEdit {
                    width: parent.width
                    placeholderText: "Type here to try the layout and the key repeat"
                }
            }

            // --- devices not connected -------------------------------------
            Text {
                Layout.fillWidth: true
                readonly property var missing: [
                    inputPage.devices.touchpad ? "" : "touchpad",
                    inputPage.devices.touch ? "" : "touchscreen",
                    inputPage.devices.tablet ? "" : "drawing tablet"
                ].filter(n => n !== "")
                visible: missing.length > 0
                wrapMode: Text.WordWrap
                color: Theme.muted
                font.pixelSize: Theme.fontSizeSmall
                text: "No " + (missing.length > 1
                               ? missing.slice(0, -1).join(", ") + " or " + missing[missing.length - 1]
                               : missing[0])
                      + " is connected, so " + (missing.length > 1 ? "their" : "its")
                      + " settings are not shown. They appear when one is."
            }
        }
    }
}
