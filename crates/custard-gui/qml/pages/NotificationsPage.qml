import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// Who shows notifications, and how hyprcustard's bar shows them. The choices
// are the bar's, kept and saved as on the Bar page.
Item {
    id: page

    readonly property var bar: App.state.bar || ({})
    readonly property var choice: page.bar.settings || ({})
    readonly property bool installed: page.bar.installed === true
    readonly property bool running: page.bar.running === true

    Component.onCompleted: App.run("bar.refresh")
    onVisibleChanged: if (visible) App.run("bar.refresh")

    function set(changes) {
        App.run("bar.set", changes)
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
                label: "Saves at once"
                text: "Changes here are saved as you make them, and a running bar follows them at "
                      + "once. Its colors come from the Colors page."
            }

            Card {
                Layout.fillWidth: true
                visible: page.bar.scanned === true && !page.installed
                title: "The bar is not set up"
                subtitle: "hyprcustard's notifications come from its bar. Set the bar up first; "
                          + "another notification program you use is left alone until then."

                PillButton {
                    text: "Open the Bar page"
                    onClicked: App.openPage("bar")
                }
            }

            Card {
                id: notesCard
                Layout.fillWidth: true
                readonly property var info: page.bar.notify || ({})
                readonly property bool on: page.choice.notifications === true
                readonly property bool blurred: ((page.bar.blur || {}).notifications || {}).blurred === true
                readonly property var serving: notesCard.info.serving || null
                readonly property var others: notesCard.info.others || []
                readonly property var lines: notesCard.info.lines || []
                readonly property var moved: notesCard.info.moved || []
                readonly property bool stuck: notesCard.lines.some(function (l) { return !l.movable })
                readonly property string otherName: notesCard.others.length > 0 ? notesCard.others.join(" and ")
                                                    : notesCard.serving && notesCard.serving.by !== "" && !notesCard.serving.bar
                                                      ? notesCard.serving.by : "it"

                title: "Notifications from the bar"
                subtitle: "The bar can show notifications itself: popups in its colors, a list of what "
                          + "has come in, and a bell that opens it. Only one program at a time can show "
                          + "them, so another one (dunst, mako, swaync…) is handed over, not run alongside."

                FieldRow {
                    width: parent.width
                    label: "Show them with the bar"
                    hint: page.running || !notesCard.on ? "" : "The bar is not running: start it on the Bar page for it to show them."
                    Toggle {
                        checked: notesCard.on
                        onToggled: page.set({ notifications: checked })
                    }
                }

                FieldRow {
                    id: exampleRow
                    // Which example goes next; they take turns.
                    property int next: 0
                    width: parent.width
                    visible: notesCard.on
                    label: "Try your settings"
                    hint: "Sends a made-up notification the way any app would, so it shows with the "
                          + "settings below: where it goes, how long it stays, and the sound. In do not "
                          + "disturb it goes straight to the list."
                    PillButton {
                        enabled: page.installed
                        text: "Send an example"
                        onClicked: {
                            App.run("bar.notifyExample", { n: exampleRow.next })
                            exampleRow.next = exampleRow.next + 1
                        }
                    }
                }

                Text {
                    visible: notesCard.serving !== null
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: {
                        var s = notesCard.serving
                        if (!s || s.by === "")
                            return "Nothing is showing notifications right now."
                        if (s.bar)
                            return notesCard.on && page.running ? "The bar is showing notifications."
                                                            : "A Quickshell is showing notifications."
                        return s.by + " is showing notifications"
                               + (notesCard.on ? ". The bar takes over as soon as " + s.by + " stops." : ".")
                    }
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                }

                Repeater {
                    model: notesCard.moved.concat(notesCard.lines)
                    Text {
                        required property var modelData
                        readonly property bool isMoved: notesCard.moved.indexOf(modelData) >= 0
                        width: parent ? parent.width : 0
                        text: (isMoved ? "commented out, " : "") + App.lineIn(modelData) + ":  "
                              + modelData.text
                        color: isMoved ? Theme.muted : modelData.movable === false ? Theme.warn : Theme.fg
                        font.family: Theme.monoFamily
                        font.pixelSize: Theme.fontSizeSmall
                        elide: Text.ElideRight
                    }
                }

                Text {
                    visible: notesCard.stuck
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "The line in yellow has other code on it, so hyprcustard will not comment it "
                          + "out. Put the start command on a line of its own to hand it over."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSizeSmall
                }

                Text {
                    visible: !notesCard.on && notesCard.moved.length > 0
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "The bar no longer shows notifications, but your daemon's start line is still "
                          + "commented out. Give it back to have it start at login again."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSizeSmall
                }

                ButtonRow {
                    spacing: Theme.gapSmall
                    PillButton {
                        visible: notesCard.on && (notesCard.lines.length > 0 || notesCard.others.length > 0)
                        enabled: !notesCard.stuck
                        text: notesCard.others.length > 0 ? "Stop " + notesCard.otherName + " and hand over"
                                                      : "Hand over at login"
                        tooltip: "Comment out the lines above, marked so Give it back restores them, so "
                                 + notesCard.otherName + " no longer starts at login, and stop it now: the bar "
                                 + "takes over at once. A backup of your config is made first."
                        onClicked: App.run("bar.notifyHandOver", {})
                    }
                    PillButton {
                        visible: notesCard.moved.length > 0
                        text: "Give it back"
                        tooltip: notesCard.on ? "Put your start line back as it was. It starts at your next login."
                                          : "Put your start line back as it was, and start it again now."
                        onClicked: App.run("bar.notifyGiveBack", {})
                    }
                }

                FieldRow {
                    width: parent.width
                    visible: notesCard.on
                    label: "Where they pop up"
                    hint: "The list opens here too, clear of the bar."
                    Dropdown {
                        width: 260
                        readonly property var ids: ["top-right", "top-left", "top", "bottom-right", "bottom-left", "bottom"]
                        model: ["Top right", "Top left", "Top", "Bottom right", "Bottom left", "Bottom"]
                        currentIndex: Math.max(0, ids.indexOf(page.choice.notify_position || "top-right"))
                        onActivated: function (index) { page.set({ notify_position: ids[index] }) }
                    }
                }
                LabeledSlider {
                    width: parent.width
                    visible: notesCard.on
                    label: "How long a popup stays (seconds)"
                    from: 2
                    to: 60
                    stepSize: 1
                    integer: true
                    value: page.choice.notify_timeout || 6
                    markValue: 6
                    onSettled: function (v) { page.set({ notify_timeout: Math.round(v) }) }
                }
                LabeledSlider {
                    width: parent.width
                    visible: notesCard.on
                    label: "Popup width (px)"
                    from: 280
                    to: 700
                    stepSize: 10
                    integer: true
                    value: page.choice.notify_width || 380
                    markValue: 380
                    onSettled: function (v) { page.set({ notify_width: Math.round(v) }) }
                }
                LabeledSlider {
                    width: parent.width
                    visible: notesCard.on
                    label: "Popups at once"
                    from: 1
                    to: 10
                    stepSize: 1
                    integer: true
                    value: page.choice.notify_max || 4
                    markValue: 4
                    onSettled: function (v) { page.set({ notify_max: Math.round(v) }) }
                }
                FieldRow {
                    width: parent.width
                    visible: notesCard.on
                    label: "Blur behind them"
                    hint: notesCard.blurred
                          ? "A layer rule for \"notifications\" blurs what is behind the popups and the "
                            + "list. It is on the Window rules page, to change or take away."
                          : "No rule blurs behind them yet. This adds one on the Window rules page for the "
                            + "layer named \"notifications\", which dunst and mako use too."
                    PillButton {
                        visible: !notesCard.blurred
                        text: "Add a blur rule"
                        tooltip: "Adds a layer rule that blurs behind the popups and the list, leaving "
                                 + "the clear room around them alone. A backup of your config is made first."
                        onClicked: App.run("bar.blurLayer", { namespace: "notifications" })
                    }
                    Text {
                        visible: notesCard.blurred === true
                        y: 7
                        text: "On"
                        color: Theme.fg
                        font.pixelSize: Theme.fontSize
                    }
                }
                FieldRow {
                    width: parent.width
                    visible: notesCard.on
                    label: "Play a sound"
                    hint: !page.bar.soundPlayer
                          ? "Nothing here can play it: it needs pw-play (from pipewire) or paplay (from libpulse)."
                          : "A short metallic click as each one comes in. It stays quiet in do not "
                            + "disturb unless the notification is critical, when an app asks for quiet, "
                            + "and when an app only updates one it already sent."
                    Row {
                        spacing: Theme.gap
                        Toggle {
                            anchors.verticalCenter: parent.verticalCenter
                            enabled: !!page.bar.soundPlayer
                            checked: page.choice.notify_sound === true
                            onToggled: page.set({ notify_sound: checked })
                        }
                        PillButton {
                            enabled: !!page.bar.soundPlayer && page.installed
                            text: "Try it"
                            tooltip: "Play the click once, through " + (page.bar.soundPlayer || "pw-play") + "."
                            onClicked: App.run("bar.notifyTrySound", {})
                        }
                    }
                }

                FieldRow {
                    width: parent.width
                    visible: notesCard.on
                    label: "Print jobs"
                    hint: page.bar.cups !== true
                          ? "Nothing here prints yet: it needs CUPS, the print system, running."
                          : "While something prints, the mark's lines are green and the list has the job, "
                            + "with a button to cancel it. A printer that is out of paper, jammed or "
                            + "offline sends a notification, taken back once it prints again."
                    Toggle {
                        height: Theme.rowHeight
                        text: "Show them"
                        checked: page.choice.print_status !== false
                        onToggled: page.set({ print_status: checked })
                    }
                }
                FieldRow {
                    width: parent.width
                    visible: notesCard.on
                    label: "When it is done"
                    Toggle {
                        height: Theme.rowHeight
                        enabled: page.choice.print_status !== false
                        text: "Send a notification"
                        checked: page.choice.print_done === true
                        onToggled: page.set({ print_done: checked })
                    }
                }

                Text {
                    visible: notesCard.on
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: "An app's own time wins when it gives one, and a critical one stays until you "
                          + "close it. While the pointer is over the popups none of them goes, and a popup "
                          + "never moves once it is up. Click the bell for the list, right-click it for do "
                          + "not disturb. A key can open the list with:"
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSizeSmall
                }
                TextEdit {
                    visible: notesCard.on
                    width: parent.width
                    readOnly: true
                    selectByMouse: true
                    wrapMode: TextEdit.WrapAnywhere
                    text: (page.bar.quickshell || "qs") + " ipc -p " + (page.bar.dir || "") + " call notifications toggle"
                    color: Theme.fg
                    font.family: Theme.monoFamily
                    font.pixelSize: Theme.fontSizeSmall
                }
            }

            Item {
                Layout.preferredHeight: Theme.pad
            }
        }
    }
}
