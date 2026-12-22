import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Window
import dev.hyprcustard.gui

// The screens: where each one is, and how it runs.
//
// Changes are staged here and go on all the screens at once with Apply.
// "Keep these settings?" then counts down, and they are written to the
// config only when kept: a screen that went dark comes back by itself.
Item {
    id: page

    readonly property var view: App.state.displays || ({ list: [], theirs: [], dirty: 0, kept: false })
    readonly property var list: page.view.list || []
    readonly property var placed: page.list.filter(d => d.use === "on")
    // Off, or repeating another: listed under the picture.
    readonly property var unplaced: page.list.filter(d => d.use !== "on")

    // The screen whose settings are shown: the one picked, else the one this
    // window is on, else the first.
    property string pickedName: ""
    readonly property var chosen: page.list.find(d => d.name === page.pickedName)
                                  || page.list.find(d => d.name === Screen.name)
                                  || page.list[0] || null
    readonly property var screen: page.chosen
        || ({ name: "", label: "", use: "on", mirrors: [], sizes: [], rates: [], scales: [], ownMode: null,
              mode: { width: 0, height: 0, rate: 0, own: false }, scale: 1, turn: 0, flipped: false,
              vrr: null, vrrCapable: null, tenBit: false, x: 0, y: 0 })
    readonly property bool runs: page.screen.use !== "off"

    function look() {
        if (page.visible && App.ready)
            App.run("displays.refresh", {})
    }
    Component.onCompleted: page.look()
    onVisibleChanged: page.look()

    function set(changes) {
        changes.name = page.screen.name
        App.run("displays.set", changes)
    }

    function labelOf(name) {
        var d = page.list.find(e => e.name === name)
        return d ? d.label : name
    }

    function rateText(rate) {
        return (Math.round(rate * 100) / 100) + " Hz"
    }

    // Under the picture and under the settings, so neither is far from it.
    component ApplyRow: ButtonRow {
        PillButton {
            text: "Apply"
            primary: true
            enabled: page.view.dirty > 0
            tooltip: "Show this on your screens, and ask whether to keep it"
            onClicked: App.run("displays.apply", {})
        }
        PillButton {
            text: "Undo changes"
            enabled: page.view.dirty > 0
            tooltip: "Back to how the screens are now"
            onClicked: App.run("displays.discard", {})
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
                label: "Own Apply"
                text: "Changes to the screens wait until you press Apply. You then have 15 seconds to keep "
                      + "them: if a screen goes dark, do nothing, and everything goes back by itself. The "
                      + "night light, at the bottom, saves at once."
            }

            EmptyState {
                Layout.fillWidth: true
                visible: page.list.length === 0
                title: "No screens to show"
                body: App.hyprlandRunning ? "Hyprland did not list any." : "Hyprland is not running."
            }

            Card {
                Layout.fillWidth: true
                visible: page.list.length > 0
                title: "Arrangement"
                subtitle: page.placed.length > 1
                          ? "Drag the screens to where they stand on your desk. The outline shows where one will land."
                          : "Your screen, to scale. With another one on, you can drag them into place here."

                ScreenMap {
                    id: map
                    width: parent.width
                    screens: page.placed
                    chosen: page.screen.name
                    here: Screen.name
                    onPicked: function (name) { page.pickedName = name }
                    onDropped: function (name, x, y) {
                        App.run("displays.set", { name: name, x: x, y: y })
                    }
                }

                Text {
                    width: parent.width
                    text: "The short bar marks a screen's own bottom edge, where its stand is."
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    wrapMode: Text.WordWrap
                }

                // Its line is kept while there is another screen, so turning
                // one off moves nothing below.
                ButtonRow {
                    visible: page.list.length > 1
                    Text {
                        visible: page.unplaced.length === 0
                        height: Theme.rowHeight
                        verticalAlignment: Text.AlignVCenter
                        text: "Every screen is on."
                        color: Theme.muted
                        font.pixelSize: Theme.fontSizeSmall
                    }
                    Repeater {
                        model: page.unplaced.length
                        PillButton {
                            required property int index
                            readonly property var of: page.unplaced[index] || ({ name: "", label: "", use: "off" })
                            checked: of.name === page.screen.name
                            text: of.label + (of.use === "off" ? ": off" : ": same as "
                                              + page.labelOf(of.use.replace("mirror:", "")))
                            tooltip: of.name
                            onClicked: page.pickedName = of.name
                        }
                    }
                }

                ApplyRow {}
            }

            Card {
                Layout.fillWidth: true
                visible: page.list.length > 0
                title: page.screen.label
                subtitle: (page.screen.label === page.screen.name ? [] : [page.screen.name])
                          .concat(page.screen.inches ? [page.screen.inches + " inches"] : []).join(" · ")

                FieldRow {
                    width: parent.width
                    label: "Use it for"
                    Choice {
                        readonly property var mirrors: page.screen.mirrors || []
                        labels: ["Its own desktop"].concat(mirrors.map(m => "The same as " + m.label
                                   + (m.label === m.name ? "" : " (" + m.name + ")")), ["Nothing: turn it off"])
                        at: page.screen.use === "on" ? 0
                            : page.screen.use === "off" ? mirrors.length + 1
                            : 1 + mirrors.findIndex(m => "mirror:" + m.name === page.screen.use)
                        onChose: function (i) {
                            page.set({ use: i === 0 ? "on" : i > mirrors.length ? "off" : "mirror:" + mirrors[i - 1].name })
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    enabled: page.runs
                    label: "Resolution"
                    Choice {
                        readonly property var sizes: page.screen.sizes
                        labels: sizes.map(s => s.width + " × " + s.height + (s.best ? " (recommended)" : ""))
                        at: sizes.findIndex(s => s.width === page.screen.mode.width
                                            && s.height === page.screen.mode.height)
                        onChose: function (i) {
                            page.set({ mode: { width: sizes[i].width, height: sizes[i].height } })
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    enabled: page.runs
                    label: "Refresh rate"
                    hint: page.screen.ownMode
                          ? "Your config has a timing of your own for this screen. It is kept unless you choose another rate."
                          : ""
                    Choice {
                        // Their own modeline first, where it is for this size.
                        readonly property bool own: !!page.screen.ownMode
                            && page.screen.ownMode.width === page.screen.mode.width
                            && page.screen.ownMode.height === page.screen.mode.height
                        readonly property var rates: page.screen.rates
                        labels: (own ? [page.rateText(page.screen.ownMode.rate) + " (your own timing)"] : [])
                               .concat(rates.map(r => page.rateText(r)))
                        at: page.screen.mode.own ? 0
                            : (own ? 1 : 0) + rates.findIndex(r => Math.abs(r - page.screen.mode.rate) < 0.02)
                        onChose: function (i) {
                            if (own && i === 0)
                                page.set({ mode: { own: true } })
                            else
                                page.set({ mode: { width: page.screen.mode.width, height: page.screen.mode.height,
                                                   rate: rates[i - (own ? 1 : 0)] } })
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    enabled: page.runs
                    label: "Scale"
                    hint: "How large everything is. Only the sizes that stay sharp at this resolution are listed."
                    Choice {
                        readonly property var scales: page.screen.scales
                        labels: scales.map(s => Math.round(s * 100) + "%")
                        at: scales.findIndex(s => Math.abs(s - page.screen.scale) < 0.005)
                        onChose: function (i) { page.set({ scale: scales[i] }) }
                    }
                }

                FieldRow {
                    width: parent.width
                    enabled: page.runs
                    label: "Rotation"
                    hint: "How the screen itself is turned on its stand."
                    Choice {
                        labels: ["Upright", "Turned right, on its side", "Upside down", "Turned left, on its side"]
                        at: page.screen.turn
                        onChose: function (i) { page.set({ turn: i }) }
                    }
                }

                FieldRow {
                    width: parent.width
                    visible: page.list.length > 1
                    enabled: page.screen.use === "on" && page.placed.length > 1
                    label: "Position"
                    hint: "From the left and from the top, for when dragging is not exact enough."
                    Row {
                        spacing: Theme.gapSmall
                        LineEdit {
                            id: atX
                            width: 90
                            mono: true
                            text: String(page.screen.x)
                            Accessible.name: "From the left"
                            onCommit: function (v) { page.place(v, page.screen.y, atX, atY) }
                        }
                        LineEdit {
                            id: atY
                            width: 90
                            mono: true
                            text: String(page.screen.y)
                            Accessible.name: "From the top"
                            onCommit: function (v) { page.place(page.screen.x, v, atX, atY) }
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    enabled: page.runs && page.screen.vrrCapable !== false
                    label: "Adaptive sync"
                    hint: page.screen.vrrCapable === false
                          ? "This screen cannot change its refresh rate as it goes."
                          : "Also called VRR, FreeSync or G-Sync: the screen waits for each frame."
                    Choice {
                        labels: ["As set on the Behavior page", "Off", "On", "For fullscreen windows", "For fullscreen games"]
                        at: page.screen.vrr === null || page.screen.vrr === undefined ? 0 : page.screen.vrr + 1
                        onChose: function (i) { page.set({ vrr: i === 0 ? null : i - 1 }) }
                    }
                }

                Toggle {
                    width: parent.width
                    enabled: page.runs
                    text: "10-bit color: smoother gradients, on screens that can show it"
                    checked: page.screen.tenBit === true
                    onToggled: {
                        var on = checked
                        checked = Qt.binding(function () { return page.screen.tenBit === true })
                        page.set({ tenBit: on })
                    }
                }
                Toggle {
                    width: parent.width
                    enabled: page.runs
                    text: "Flip the picture, as in a mirror: for some projectors"
                    checked: page.screen.flipped === true
                    onToggled: {
                        var on = checked
                        checked = Qt.binding(function () { return page.screen.flipped === true })
                        page.set({ flipped: on })
                    }
                }

                ApplyRow {}
            }

            Card {
                Layout.fillWidth: true
                visible: page.list.length > 0
                title: "In your config"

                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                    text: page.view.kept
                          ? "What you kept is in hyprcustard's own block at the end of " + App.configPathDisplay
                            + ". Your own monitor lines are still there, but this block wins over them."
                          : "Nothing from this page is in " + App.configPathDisplay
                            + " yet. What you keep goes into a block of its own at the end, and your own "
                            + "monitor lines are left as they are."
                }
                Text {
                    readonly property var mine: page.view.theirs || []
                    width: parent.width
                    visible: mine.length > 0
                    wrapMode: Text.WordWrap
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    text: "Your own: " + App.linesIn(mine) + "."
                }
                Text {
                    readonly property var after: (page.view.theirs || []).filter(l => l.after)
                    width: parent.width
                    visible: after.length > 0
                    wrapMode: Text.WordWrap
                    color: Theme.warn
                    font.pixelSize: Theme.fontSizeSmall
                    text: "After the block, so winning over what you set here: " + App.linesIn(after) + "."
                }
                ButtonRow {
                    PillButton {
                        text: "Go back to my own lines"
                        enabled: page.view.kept === true
                        tooltip: "Take hyprcustard's block out of your config. A backup is made first."
                        onClicked: App.confirm("Go back to your own monitor lines?",
                                               "hyprcustard's block for the screens comes out of "
                                               + App.configPathDisplay + ", and the screens change at once to what "
                                               + "your own lines say.",
                                               "Take it out", false,
                                               function () { App.run("displays.takeOut", {}) })
                    }
                }
            }

            Card {
                id: nightCard
                Layout.fillWidth: true
                readonly property var night: (App.state.sound || ({})).night || ({})
                // Every half hour, and the time chosen if it falls between.
                function times(now) {
                    let out = []
                    for (let i = 0; i < 48; ++i) {
                        const t = String(Math.floor(i / 2)).padStart(2, "0") + (i % 2 ? ":30" : ":00")
                        out.push(t)
                    }
                    if (now && out.indexOf(now) < 0) {
                        out.push(now)
                        out.sort()
                    }
                    return out
                }
                readonly property var fromTimes: nightCard.times(nightCard.night.from || "21:00")
                readonly property var toTimes: nightCard.times(nightCard.night.to || "07:00")

                title: "Night light"
                subtitle: "Warms the screen in the evening, through hyprsunset, and gives it its own "
                          + "colors back in the morning. Saves at once, unlike the screens above. The "
                          + "bar's night light button still turns it on or off until the next change."

                Text {
                    width: parent.width
                    visible: nightCard.night.installed === false
                    wrapMode: Text.WordWrap
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    text: "Needs hyprsunset, which is not installed (the hyprsunset package)."
                }
                FieldRow {
                    width: parent.width
                    label: "On a schedule"
                    hint: nightCard.night.theirs === true
                          ? "Your own hyprsunset.conf is set aside while this is on, and comes back when "
                            + "you turn it off."
                          : (nightCard.night.waiting
                             ? "Your own hyprsunset.conf waits as " + nightCard.night.waiting + "."
                             : "")
                    Toggle {
                        // Off still works once hyprsunset is gone, so your own
                        // file comes back.
                        enabled: nightCard.night.installed === true || nightCard.night.schedule === true
                        checked: nightCard.night.schedule === true
                        onToggled: App.run("night.set", { schedule: checked })
                    }
                }
                FieldRow {
                    width: parent.width
                    label: "Warm from"
                    Row {
                        spacing: Theme.controlGap
                        Choice {
                            width: 130
                            labels: nightCard.fromTimes
                            at: Math.max(0, nightCard.fromTimes.indexOf(nightCard.night.from || "21:00"))
                            enabled: nightCard.night.installed === true
                            onChose: function (i) { App.run("night.set", { from: nightCard.fromTimes[i] }) }
                        }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: "until"
                            color: Theme.fgDim
                            font.pixelSize: Theme.fontSize
                        }
                        Choice {
                            width: 130
                            labels: nightCard.toTimes
                            at: Math.max(0, nightCard.toTimes.indexOf(nightCard.night.to || "07:00"))
                            enabled: nightCard.night.installed === true
                            onChose: function (i) { App.run("night.set", { to: nightCard.toTimes[i] }) }
                        }
                    }
                }
                LabeledSlider {
                    width: parent.width
                    label: "Warmth (K)"
                    from: 2500
                    to: 6000
                    stepSize: 100
                    integer: true
                    enabled: nightCard.night.installed === true
                    value: nightCard.night.temperature || 4000
                    markValue: 4000
                    onSettled: function (v) { App.run("night.set", { temperature: Math.round(v) }) }
                }
                Text {
                    width: parent.width
                    visible: nightCard.night.schedule === true
                    wrapMode: Text.WordWrap
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    text: nightCard.night.fromBlock === true
                          ? "hyprsunset starts at login from the HyprCustard desktop block in "
                            + App.configPathDisplay + "."
                          : "Your config or systemd starts hyprsunset at login already."
                }
            }

            Item {
                Layout.preferredHeight: Theme.pad
            }
        }
    }

    // Typed places go where a drag would: beside another screen. The fields
    // then say where that is.
    function place(x, y, fieldX, fieldY) {
        var nx = parseInt(x)
        var ny = parseInt(y)
        if (!isNaN(nx) && !isNaN(ny) && (nx !== page.screen.x || ny !== page.screen.y))
            page.set({ x: nx, y: ny })
        fieldX.text = Qt.binding(function () { return String(page.screen.x) })
        fieldY.text = Qt.binding(function () { return String(page.screen.y) })
    }
}
