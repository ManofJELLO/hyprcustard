import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// The time zone, network time, the hardware clock, and 12 or 24 hours.
// systemd's timedated keeps the first three for the whole computer, and asks
// for a password through the polkit agent before it changes one, so a change
// runs on a thread (Backend.timeSet) and the page waits meanwhile.
Item {
    id: page

    readonly property var view: App.state.time || ({})
    readonly property var regions: page.view.regions || []
    readonly property bool busy: page.view.busy === true
    // The region looked at: the one the zone is in, until another is picked.
    property int picked: -1
    readonly property int region: page.picked >= 0 ? page.picked : (page.view.region || 0)
    readonly property var shown: page.regions[page.region] || ({})

    function look() {
        if (page.visible && App.ready)
            App.run("time.refresh", {})
    }
    Component.onCompleted: page.look()
    onVisibleChanged: page.look()

    function change(payload) {
        Backend.timeSet(JSON.stringify(payload))
    }

    // Each second, so the minute turns when the clock's does.
    property date now: new Date()
    Timer {
        interval: 1000
        running: page.visible
        repeat: true
        onTriggered: page.now = new Date()
    }

    component Note: Text {
        width: parent ? parent.width : 0
        wrapMode: Text.WordWrap
        color: Theme.muted
        font.pixelSize: Theme.fontSizeSmall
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
                text: "A change is made at once. The time zone, network time and the hardware clock "
                      + "belong to the whole computer, so each asks for your password first."
            }

            EmptyState {
                Layout.fillWidth: true
                visible: page.view.scanned === true && page.view.found === false
                title: "timedatectl did not answer"
                body: "This page asks systemd's timedated, through timedatectl, which is not "
                      + "installed or not running."
            }

            Card {
                Layout.fillWidth: true
                visible: page.view.found === true
                title: Qt.formatDateTime(page.now, page.view.clock24 ? "dddd, MMMM d  HH:mm"
                                                                     : "dddd, MMMM d  h:mm AP")
                subtitle: (page.view.place || "")
                          + (page.view.alias ? " (set by its old name, " + page.view.alias + ")" : "") + ". "
                          + (page.view.ntp
                             ? (page.view.synced ? "Set from the network, and in step."
                                                 : "Set from the network, which has not answered yet.")
                             : "Set by hand.")

                Note {
                    visible: page.busy
                    color: Theme.accent
                    text: "Waiting for your password…"
                }
            }

            Card {
                Layout.fillWidth: true
                visible: page.view.found === true
                title: "Time zone"
                subtitle: "Clocks move with it, the bar's too. Daylight saving comes with the zone."

                FieldRow {
                    width: parent.width
                    label: "Region"
                    Choice {
                        width: 380
                        enabled: !page.busy
                        labels: page.regions.map(function (r) { return r.name })
                        at: page.region
                        onChose: function (i) { page.picked = i }
                    }
                }
                FieldRow {
                    width: parent.width
                    label: "Place"
                    hint: page.shown.at === -1 && page.view.place
                          ? "Now " + page.view.place + ". Pick a place to move there." : ""
                    Choice {
                        width: 380
                        enabled: !page.busy
                        labels: page.shown.labels || []
                        at: page.shown.at === undefined ? -1 : page.shown.at
                        onChose: function (i) {
                            page.change({ timezone: page.shown.zones[i] })
                        }
                    }
                }
            }

            Card {
                Layout.fillWidth: true
                visible: page.view.found === true
                title: "Clock"

                FieldRow {
                    width: parent.width
                    label: "Network time"
                    hint: page.view.canNtp || page.view.ntp
                          ? "From time servers, through systemd-timesyncd, chrony or ntpd."
                          : "There is no network time service here: systemd-timesyncd, chrony or ntpd."
                    Toggle {
                        height: Theme.rowHeight
                        enabled: !page.busy && (page.view.canNtp === true || page.view.ntp === true)
                        text: "Set automatically"
                        checked: page.view.ntp === true
                        onToggled: {
                            var on = checked
                            checked = Qt.binding(function () { return page.view.ntp === true })
                            page.change({ ntp: on })
                        }
                    }
                }
                FieldRow {
                    width: parent.width
                    visible: page.view.ntp === false
                    label: "Date and time"
                    hint: "Year, month and day, then the time in 24 hours."
                    Row {
                        spacing: Theme.controlGap
                        LineEdit {
                            id: typed
                            width: 220
                            mono: true
                            enabled: !page.busy
                            placeholderText: "2026-12-22 08:05"
                            Keys.onReturnPressed: setTime.clicked()
                            Keys.onEnterPressed: setTime.clicked()
                        }
                        PillButton {
                            id: setTime
                            height: Theme.rowHeight
                            text: "Set"
                            enabled: !page.busy && typed.text.trim() !== ""
                            onClicked: page.change({ time: typed.text })
                        }
                    }
                }
                FieldRow {
                    width: parent.width
                    label: "Hours"
                    hint: "For the bar's clock and the lock screen's. The Bar page's Clock format "
                          + "has the rest."
                    Toggle {
                        height: Theme.rowHeight
                        text: "24-hour clock"
                        checked: page.view.clock24 === true
                        onToggled: App.run("time.clock24", { on: checked })
                    }
                }
                FieldRow {
                    width: parent.width
                    label: "Hardware clock"
                    hint: "Only for a computer that also starts Windows, which keeps local time "
                          + "there. Otherwise leave it off: UTC does not jump with daylight saving."
                    Toggle {
                        height: Theme.rowHeight
                        enabled: !page.busy
                        text: "Keep local time"
                        checked: page.view.localRtc === true
                        onToggled: {
                            var on = checked
                            checked = Qt.binding(function () { return page.view.localRtc === true })
                            page.change({ localRtc: on })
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
