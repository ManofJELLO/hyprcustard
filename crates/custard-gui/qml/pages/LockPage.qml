import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// The lock screen and what happens while nobody is at the desk: hyprlock and
// hypridle, on configs the app writes. Both are optional, and neither is set
// up until asked for.
Item {
    id: page

    readonly property var lock: (App.state.away || ({})).lock || ({})
    readonly property var idle: (App.state.away || ({})).idle || ({})
    readonly property var lockChoice: page.lock.settings || ({})
    readonly property var idleChoice: page.idle.settings || ({})
    readonly property var machine: page.idle.machine || ({})
    readonly property bool lockOurs: page.lock.owner === "ours"
    readonly property bool idleOurs: page.idle.owner === "ours"

    // The same parts the Overview page lists: what fills them, and lines to
    // copy or add.
    function part(id) {
        var groups = (App.state.desktop || ({})).groups || []
        for (var i = 0; i < groups.length; ++i)
            for (var j = 0; j < groups[i].parts.length; ++j)
                if (groups[i].parts[j].id === id)
                    return groups[i].parts[j]
        return ({})
    }
    readonly property var lockPart: page.part("lock")
    readonly property var idlePart: page.part("idle")

    function look() {
        if (!page.visible || !App.ready)
            return
        App.run("desktop.refresh", {})
        Backend.lockPicture()
    }
    readonly property bool ready: App.ready
    onReadyChanged: page.look()
    Component.onCompleted: page.look()
    onVisibleChanged: page.look()

    // hypridle takes a moment to start or stop.
    Timer {
        id: settle
        interval: 1500
        onTriggered: App.run("desktop.refresh", {})
    }

    component Note: Text {
        width: parent ? parent.width : 0
        wrapMode: Text.WordWrap
        color: Theme.fgDim
        font.pixelSize: Theme.fontSize
    }
    component Code: TextEdit {
        width: parent ? parent.width : 0
        readOnly: true
        selectByMouse: true
        wrapMode: TextEdit.WrapAnywhere
        color: Theme.fg
        font.family: Theme.monoFamily
        font.pixelSize: Theme.fontSizeSmall
        function take() {
            selectAll()
            copy()
            deselect()
        }
    }

    // How long a step waits. The list never changes, so a new state cannot
    // move the choice.
    component Wait: FieldRow {
        id: wait
        property string key: ""
        readonly property int minutes: page.idleChoice[wait.key] || 0
        width: parent ? parent.width : 0

        function say(m) {
            return m === 0 ? "Never" : m === 1 ? "After 1 minute"
                   : m === 60 ? "After 1 hour" : m % 60 === 0 ? "After " + m / 60 + " hours"
                   : "After " + m + " minutes"
        }
        Dropdown {
            width: 260
            readonly property var choices: [0, 1, 2, 3, 4, 5, 8, 10, 12, 15, 20, 30, 45, 60, 90, 120, 180]
            model: choices.map(wait.say)
            currentIndex: choices.indexOf(wait.minutes)
            // One set by hand in the settings file.
            displayText: wait.say(wait.minutes)
            onActivated: function (index) {
                var change = {}
                change[wait.key] = choices[index]
                App.run("idle.set", change)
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
                text: "Changes here are saved as you make them. Both parts are optional, and "
                      + "nothing is set up until you press the button for it."
            }

            Card {
                Layout.fillWidth: true
                title: "Lock screen"
                subtitle: "hyprlock, in the app's style, colors and font. It follows them, and the "
                          + "wallpaper, as they change."

                LockSketch {
                    width: parent.width
                    lock: page.lock
                }

                Note {
                    text: !page.lock.installed
                          ? "hyprlock is not installed. Install the hyprlock package with your package "
                            + "manager, then come back here."
                          : page.lock.owner === "theirs"
                            ? "hyprlock is on a config of your own, " + (page.lock.path || "") + ", and "
                              + "stays on it unless you press the button."
                            : page.lockOurs
                              ? "hyprlock uses this look. For settings of your own, add them to "
                                + (page.lock.path || "") + "."
                              : "hyprlock has no config yet, and quits straight away without one. This "
                                + "writes one."
                }
                ButtonRow {
                    PillButton {
                        visible: !page.lockOurs
                        enabled: page.lock.installed === true
                        primary: true
                        text: page.lock.owner === "theirs" ? "Use this one instead" : "Set it up"
                        tooltip: page.lock.owner === "theirs"
                                 ? "Yours is renamed to hyprlock.conf.yours, and goes back in its place "
                                   + "when you take this one out"
                                 : "Writes " + (page.lock.path || "")
                        onClicked: App.run("lock.setUp", {})
                    }
                    PillButton {
                        visible: page.lockOurs
                        enabled: App.hyprlandRunning
                        text: "Try it"
                        tooltip: "Locks your screen now"
                        onClicked: App.confirm("Lock the screen now?",
                                               "This is the real lock screen. For the first "
                                               + (page.lock.trySeconds || 15) + " seconds, moving the "
                                               + "mouse or pressing a key unlocks it. After that it "
                                               + "needs your password.",
                                               "Lock it", false, function () { App.run("lock.tryIt", {}) })
                    }
                    PillButton {
                        visible: page.lockOurs
                        text: page.lock.aside ? "Go back to mine" : "Take it out"
                        tooltip: page.lock.aside
                                 ? "Puts your own hyprlock.conf back as it was"
                                 : "Removes the config, so hyprlock does nothing, as before"
                        onClicked: App.run("lock.takeOut", {})
                    }
                }
            }

            Card {
                Layout.fillWidth: true
                visible: page.lockOurs
                title: "What it shows"

                FieldRow {
                    width: parent.width
                    label: "Background"
                    hint: "A video wallpaper is shown as a still from it. Your desktop is how it "
                          + "looked as it locked, with your windows in it."
                    Dropdown {
                        width: 260
                        readonly property var ids: ["wallpaper", "desktop", "color"]
                        model: ["Your wallpaper", "Your desktop", "A plain color"]
                        currentIndex: Math.max(0, ids.indexOf(page.lockChoice.background))
                        onActivated: function (index) { App.run("lock.set", { background: ids[index] }) }
                    }
                }
                LabeledSlider {
                    width: parent.width
                    enabled: page.lockChoice.background !== "color"
                    opacity: enabled ? 1 : 0.45
                    label: "Blur"
                    from: 0
                    to: 10
                    stepSize: 1
                    integer: true
                    value: page.lockChoice.blur === undefined ? 4 : page.lockChoice.blur
                    markValue: 4
                    onSettled: function (v) { App.run("lock.set", { blur: Math.round(v) }) }
                }
                Note {
                    visible: page.lockChoice.background === "desktop" && page.lockChoice.blur < 4
                    text: "With this little blur, anyone can read what was on your screen."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSizeSmall
                }
                FieldRow {
                    width: parent.width
                    label: "Clock"
                    Row {
                        spacing: Theme.pad
                        Toggle {
                            anchors.verticalCenter: parent.verticalCenter
                            checked: page.lockChoice.clock === true
                            onToggled: App.run("lock.set", { clock: checked })
                        }
                        Toggle {
                            anchors.verticalCenter: parent.verticalCenter
                            enabled: page.lockChoice.clock === true
                            text: "24 hours"
                            checked: page.lockChoice.clock_24 === true
                            onToggled: App.run("lock.set", { clock_24: checked })
                        }
                    }
                }
                FieldRow {
                    width: parent.width
                    label: "Date"
                    Toggle {
                        checked: page.lockChoice.date === true
                        onToggled: App.run("lock.set", { date: checked })
                    }
                }
                FieldRow {
                    width: parent.width
                    label: "Your user name"
                    Toggle {
                        checked: page.lockChoice.name === true
                        onToggled: App.run("lock.set", { name: checked })
                    }
                }
                FieldRow {
                    width: parent.width
                    visible: page.lock.fingerprints === true || page.lockChoice.fingerprint === true
                    label: "Fingerprint"
                    hint: "Unlocks with a finger you have enrolled (fprintd-enroll does that). The "
                          + "password still works."
                    Toggle {
                        checked: page.lockChoice.fingerprint === true
                        onToggled: App.run("lock.set", { fingerprint: checked })
                    }
                }
            }

            Card {
                Layout.fillWidth: true
                visible: page.lock.installed === true || (page.lockPart.lines || []).length > 0
                title: "A key to lock with"
                subtitle: (page.lockPart.lines || []).length > 0
                          ? "Your config has one."
                          : "The bar's power menu can lock too."

                Repeater {
                    model: (page.lockPart.lines || []).length
                    Text {
                        required property int index
                        readonly property var line: (page.lockPart.lines || [])[index] || ({})
                        width: parent ? parent.width : 0
                        text: App.lineIn(line) + ":  " + (line.text || "")
                        color: Theme.fg
                        font.family: Theme.monoFamily
                        font.pixelSize: Theme.fontSizeSmall
                        elide: Text.ElideRight
                    }
                }
                Code {
                    id: keyLine
                    visible: (page.lockPart.lines || []).length === 0
                    text: page.lockPart.offer ? page.lockPart.offer.text
                          : "hl.bind(\"SUPER + L\", hl.dsp.exec_cmd(\"hyprlock\"))"
                }
                Note {
                    visible: keyLine.visible
                    text: "Copy this into " + App.configPathDisplay + ", with another key if you use "
                          + "that one already."
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                }
                ButtonRow {
                    visible: keyLine.visible
                    PillButton {
                        text: "Copy"
                        onClicked: keyLine.take()
                    }
                }
            }

            Card {
                Layout.fillWidth: true
                title: "While you are away"
                subtitle: "hypridle does these when nobody has touched the keyboard or mouse for a "
                          + "while. It waits while a video plays or an app keeps the screen on."

                Note {
                    text: !page.idle.installed
                          ? "hypridle is not installed. Install the hypridle package with your package "
                            + "manager, then come back here."
                          : page.idle.owner === "theirs"
                            ? "hypridle is on a config of your own, " + (page.idle.path || "") + ", and "
                              + "stays on it unless you press the button."
                            : !page.idleOurs
                              ? "Nothing is set up, so the screen stays on and unlocked. These are the "
                                + "times it would start with."
                              : page.idle.running ? "hypridle is running with these times."
                              : idleLine.visible ? "hypridle is not running, and nothing starts it at login."
                                                 : "hypridle is not running. It starts at your next login."
                }

                Wait {
                    key: "dim"
                    visible: page.machine.backlight === true
                    enabled: page.machine.brightnessctl === true
                    label: "Dim the screen"
                    hint: page.machine.brightnessctl ? "" : "Needs brightnessctl, which is not installed."
                }
                Wait {
                    key: "lock"
                    enabled: !!page.machine.lock
                    label: "Lock"
                    hint: !page.machine.lock
                          ? "No lock screen is installed."
                          : page.machine.lock === "hyprlock" && page.lock.owner === "none"
                            ? "hyprlock cannot lock until it is set up, at the top of this page." : ""
                }
                Wait {
                    key: "screen"
                    label: "Turn the screen off"
                    hint: "A key or the mouse turns it back on."
                }
                Wait {
                    key: "suspend"
                    label: "Suspend"
                    hint: "Puts the whole computer to sleep. Downloads and music stop."
                }
                FieldRow {
                    width: parent.width
                    label: "Lock before sleep"
                    hint: "Whatever puts it to sleep: this, the lid or the power menu."
                    Toggle {
                        enabled: !!page.machine.lock
                        checked: page.idleChoice.before_sleep === true
                        onToggled: App.run("idle.set", { before_sleep: checked })
                    }
                }

                // A config, and nothing that starts it: theirs, or the app's
                // after its start was taken out by hand.
                Code {
                    id: idleLine
                    visible: page.idle.owner !== "none" && !!page.idlePart.offer && !page.idlePart.added
                    text: page.idlePart.offer ? page.idlePart.offer.text : ""
                }
                Note {
                    visible: idleLine.visible
                    text: "This line would start it."
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                }
                ButtonRow {
                    PillButton {
                        visible: !page.idleOurs
                        enabled: page.idle.installed === true
                        primary: true
                        text: page.idle.owner === "theirs" ? "Use these times instead" : "Turn it on"
                        tooltip: (page.idle.owner === "theirs"
                                  ? "Your config is renamed to hypridle.conf.yours, and goes back in its "
                                    + "place when you take this one out. "
                                  : "Writes " + (page.idle.path || "") + " and starts hypridle. ")
                                 + "If nothing starts hypridle at login yet, a block at the end of "
                                 + App.configPathDisplay + " does."
                        onClicked: {
                            App.run("idle.setUp", {})
                            settle.restart()
                        }
                    }
                    PillButton {
                        visible: idleLine.visible
                        text: "Add to my config"
                        tooltip: "Start it at login, from a block of hyprcustard's at the end of "
                                 + App.configPathDisplay + ". A backup is made first."
                        onClicked: App.run("desktop.start", { id: "idle", on: true })
                    }
                    PillButton {
                        visible: page.idle.owner === "theirs" && page.idlePart.added === true
                        text: "Take its start out"
                        tooltip: "Take its start out of hyprcustard's block in your config"
                        onClicked: App.run("desktop.start", { id: "idle", on: false })
                    }
                    PillButton {
                        visible: page.idleOurs
                        text: page.idle.aside ? "Go back to mine" : "Turn it off"
                        tooltip: page.idle.aside
                                 ? "Puts your own hypridle.conf back as it was"
                                 : "Stops hypridle, and takes its config and its start at login out"
                        onClicked: {
                            App.run("idle.takeOut", {})
                            settle.restart()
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
