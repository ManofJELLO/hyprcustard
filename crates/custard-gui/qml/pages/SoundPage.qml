import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// Which speakers and microphone are the default, and what each sound device
// is set to. PipeWire's WirePlumber keeps both across logins; the engine
// asks it when the page shows (sound.rs), and a choice is made at once.
Item {
    id: page

    readonly property var view: App.state.sound || ({})
    readonly property var output: page.view.output || ({})
    readonly property var input: page.view.input || ({})
    readonly property var devices: page.view.devices || []

    function look() {
        if (page.visible && App.ready)
            App.run("sound.refresh", {})
    }
    Component.onCompleted: page.look()
    onVisibleChanged: page.look()

    // Back from another app, where a device may have been plugged in.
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

    // The default output or input: what is chosen, and what plays now.
    component DefaultRow: Column {
        id: row

        property string label: ""
        property var list: ({})
        property bool isOutput: true

        width: parent ? parent.width : 0
        spacing: Theme.gapSmall

        FieldRow {
            width: parent.width
            label: row.label
            Choice {
                width: 380
                labels: row.list.labels || []
                at: row.list.at || 0
                enabled: (row.list.ids || []).filter(i => i !== "").length > 0
                onChose: function (i) {
                    var id = row.list.ids[i]
                    if (id !== "")
                        App.run("sound.default", { id: parseInt(id), output: row.isOutput })
                }
            }
        }
        Note {
            visible: !!row.list.missing
            text: "The one you chose, " + (row.list.missing || "") + ", is not connected. "
                  + (row.list.playing && !row.list.dummy
                     ? row.list.playing + " is used until it is back."
                     : "Until it is back, nothing plays, unless a device below is turned on.")
        }
        Note {
            visible: !row.list.missing && row.list.dummy === true
            text: "Nothing can play: every sound device is off or unplugged. Turn one on below."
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
                text: "A choice is made at once, and PipeWire remembers it after you log in again. The "
                      + "bar's sound panel switches between them too."
            }

            EmptyState {
                Layout.fillWidth: true
                visible: page.view.scanned === true && page.view.found === false
                title: "PipeWire did not answer"
                body: "This page asks PipeWire, through pw-dump and wpctl (the pipewire and wireplumber "
                      + "packages), which are not installed or not running."
            }

            Card {
                Layout.fillWidth: true
                visible: page.view.found === true
                title: "Default"
                subtitle: "Where sound plays and which microphone apps hear, unless an app is told "
                          + "otherwise."

                DefaultRow {
                    label: "Output"
                    list: page.output
                    isOutput: true
                }
                DefaultRow {
                    label: "Input"
                    list: page.input
                    isOutput: false
                }
            }

            Card {
                Layout.fillWidth: true
                visible: page.view.found === true && page.devices.length > 0
                title: "Sound devices"
                subtitle: "How each one is used: off, stereo, surround, or a headset's music or call "
                          + "mode. Ways that need something plugged in that is not are left out."

                Repeater {
                    // A count rather than the list: a new state changes what
                    // the rows say without making them again.
                    model: page.devices.length

                    Column {
                        id: deviceRow
                        required property int index
                        readonly property var device: page.devices[deviceRow.index] || ({})
                        width: parent.width
                        spacing: Theme.gapSmall

                        FieldRow {
                            width: parent.width
                            labelWidth: 220
                            label: deviceRow.device.label || ""
                            Choice {
                                width: 380
                                labels: deviceRow.device.labels || []
                                at: deviceRow.device.at || 0
                                enabled: labels.length > 1
                                onChose: function (i) {
                                    App.run("sound.profile", { id: deviceRow.device.id,
                                                               index: deviceRow.device.ids[i] })
                                }
                            }
                        }
                        Note {
                            visible: deviceRow.device.unplugged === true
                            text: "What this way needs is not plugged in."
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
