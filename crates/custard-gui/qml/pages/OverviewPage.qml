import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// Each part of a desktop, and what fills it: hyprcustard's own piece, a
// program of the user's, or none. The engine decides all of that
// (desktop.rs); this lists it and opens what sets each part up.
//
// The rows are made once and keep their places: only what they say changes,
// and only opening or closing one moves the ones under it.
Item {
    id: page

    readonly property var groups: (App.state.desktop || ({})).groups || []
    // The part whose details are open, by id; one at a time.
    property string openId: ""

    function look() {
        if (page.visible && App.ready)
            App.run("desktop.refresh", {})
    }

    readonly property bool ready: App.ready
    onReadyChanged: page.look()
    Component.onCompleted: page.look()
    onVisibleChanged: page.look()

    // Back from a terminal, where something may have been installed.
    Connections {
        target: Qt.application
        function onStateChanged() {
            if (Qt.application.state === Qt.ApplicationActive)
                page.look()
        }
    }

    component PartRow: Column {
        id: row

        property var part: ({})
        readonly property bool hasPage: !!row.part.page
        readonly property bool open: !row.hasPage && page.openId === row.part.id
        readonly property var offer: row.part.offer || null
        // A command of the page's for this part, such as giving lines units.
        readonly property var button: row.part.button || null

        width: parent ? parent.width : 0
        spacing: Theme.gapSmall

        RowLayout {
            width: parent.width
            height: Theme.rowHeight
            spacing: Theme.gap

            // The part and what fills it: side by side, or one over the other
            // where a narrow window leaves no room for the name.
            GridLayout {
                readonly property bool narrow: row.width < 600
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                columns: narrow ? 1 : 2
                rowSpacing: 0
                columnSpacing: Theme.gap

                Text {
                    Layout.preferredWidth: 150
                    Layout.fillWidth: parent.narrow
                    text: row.part.label || ""
                    color: Theme.fg
                    font.pixelSize: Theme.fontSize
                    elide: Text.ElideRight
                }
                Text {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    text: row.part.by || "None"
                    color: row.part.by ? Theme.fgDim : Theme.muted
                    font.pixelSize: parent.narrow ? Theme.fontSizeSmall : Theme.fontSize
                    elide: Text.ElideRight
                }
            }
            // A dot beside the words, filled where something fills the part:
            // in some color schemes the tints are nearly the same. As wide as
            // the longest status, so nothing beside it moves when it changes.
            Row {
                Layout.preferredWidth: 150
                spacing: Theme.gapSmall

                readonly property color tint: row.part.tone === "ok" ? Theme.ok
                                              : row.part.tone === "warn" ? Theme.warn : Theme.muted

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 9
                    height: 9
                    radius: 4.5
                    color: row.part.tone === "off" ? "transparent" : parent.tint
                    border.width: 1.5
                    border.color: parent.tint
                }
                Badge {
                    text: row.part.status || ""
                    tint: parent.tint
                }
            }
            PillButton {
                labels: ["Open", "Show", "Close"]
                text: row.hasPage ? "Open" : row.open ? "Close" : "Show"
                tooltip: row.part.about || ""
                onClicked: {
                    if (row.hasPage)
                        App.openPage(row.part.page)
                    else
                        page.openId = row.open ? "" : row.part.id
                }
            }
        }

        Rectangle {
            visible: row.open
            width: parent.width
            implicitHeight: details.implicitHeight + 2 * Theme.gap
            radius: Theme.radiusSmall
            color: Theme.bgAlt
            border.width: 1
            border.color: Theme.border

            Column {
                id: details
                x: Theme.gap
                y: Theme.gap
                width: parent.width - 2 * Theme.gap
                spacing: Theme.gap

                Text {
                    width: parent.width
                    wrapMode: Text.WordWrap
                    text: row.part.about || ""
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                }
                Text {
                    width: parent.width
                    visible: text !== ""
                    wrapMode: Text.WordWrap
                    text: row.part.detail || ""
                    color: Theme.fg
                    font.pixelSize: Theme.fontSize
                }
                Text {
                    width: parent.width
                    visible: !!row.part.packages
                    wrapMode: Text.WordWrap
                    text: "You can install " + (row.part.packages || "")
                          + " with your package manager, then come back here."
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSizeSmall
                }

                // Where the user's own config runs it.
                Repeater {
                    model: row.open ? row.part.lines || [] : []
                    Text {
                        required property var modelData
                        width: parent ? parent.width : 0
                        text: App.lineIn(modelData) + ":  " + modelData.text
                        color: Theme.fgDim
                        font.family: Theme.monoFamily
                        font.pixelSize: Theme.fontSizeSmall
                        elide: Text.ElideRight
                    }
                }

                TextEdit {
                    id: offered
                    width: parent.width
                    visible: row.offer !== null && !row.part.added
                    readOnly: true
                    selectByMouse: true
                    wrapMode: TextEdit.WrapAnywhere
                    text: row.offer ? row.offer.text : ""
                    color: Theme.fg
                    font.family: Theme.monoFamily
                    font.pixelSize: Theme.fontSizeSmall
                }
                Text {
                    width: parent.width
                    visible: offered.visible && row.offer.addable !== true
                    wrapMode: Text.WordWrap
                    text: "Copy this into " + App.configPathDisplay + ", with another key if you "
                          + "use that one already."
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                }
                ButtonRow {
                    visible: row.offer !== null || row.part.added === true || row.button !== null

                    PillButton {
                        visible: row.button !== null
                        text: row.button ? row.button.label : ""
                        tooltip: row.button ? row.button.tooltip : ""
                        onClicked: App.run(row.button.run, {})
                    }

                    PillButton {
                        visible: (row.offer !== null && row.offer.addable === true) || row.part.added === true
                        labels: ["Add to my config", "Take it out"]
                        text: row.part.added ? "Take it out" : "Add to my config"
                        tooltip: row.part.added
                                 ? "Take its start out of hyprcustard's block in your config"
                                 : "Start it at login, from a block of hyprcustard's at the end of "
                                   + App.configPathDisplay + ". A backup is made first."
                        onClicked: App.run("desktop.start", { id: row.part.id, on: !row.part.added })
                    }
                    PillButton {
                        visible: row.offer !== null
                        enabled: offered.visible
                        text: "Copy"
                        tooltip: "Copy it, to put in your config yourself"
                        onClicked: {
                            offered.selectAll()
                            offered.copy()
                            offered.deselect()
                        }
                    }
                }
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
                label: "Your desktop"
                text: "What fills each part of it: hyprcustard's own piece, a program of yours, or "
                      + "none. Every part is optional, and nothing here changes until you press it."
            }

            Repeater {
                // Counts rather than the lists: a new state changes what the
                // rows say without making them again.
                model: page.groups.length

                Card {
                    id: groupCard
                    required property int index
                    readonly property var group: page.groups[groupCard.index] || ({ label: "", parts: [] })
                    Layout.fillWidth: true
                    title: groupCard.group.label

                    Repeater {
                        model: groupCard.group.parts.length

                        PartRow {
                            required property int index
                            part: groupCard.group.parts[index] || ({})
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
