import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// What a theme holds, a switch for each part, before one is put on or saved.
// The list is made as the dialog opens and stays as it is until it closes.
Item {
    id: root

    anchors.fill: parent
    visible: false
    z: 190

    property string heading: ""
    property string body: ""
    property string acceptText: "Apply"
    property var parts: []
    // Which are switched on, by id.
    property var picked: ({})
    property var _onAccept: null
    readonly property int count: root.parts.filter(p => root.picked[p.id] === true).length

    // `parts` as the backend's presetParts gives them. `onAccept` is called
    // with the ids switched on.
    function ask(heading, body, acceptText, parts, onAccept) {
        const on = {}
        for (const p of parts)
            on[p.id] = !p.cannot
        root.heading = heading
        root.body = body
        root.acceptText = acceptText
        root.picked = on
        root.parts = parts
        root._onAccept = onAccept
        list.contentY = 0
        root.visible = true
        acceptButton.forceActiveFocus()
    }

    function set(id, on) {
        const next = Object.assign({}, root.picked)
        next[id] = on
        root.picked = next
    }

    function accept() {
        if (root.count === 0)
            return
        const fn = root._onAccept
        const ids = root.parts.filter(p => root.picked[p.id] === true).map(p => p.id)
        root.close()
        if (fn)
            fn(ids)
    }

    function close() {
        root.visible = false
        root._onAccept = null
    }

    // Swallows clicks and keystrokes aimed at the interface behind it.
    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.close()
        onWheel: function (wheel) { wheel.accepted = true }
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.bg
        opacity: 0.7
    }

    Item {
        id: panel

        anchors.centerIn: parent
        width: Math.min(560, root.width - 2 * Theme.pad)
        height: Math.min(content.implicitHeight + 2 * Theme.pad, root.height - 2 * Theme.pad)

        Raised {
            anchors.fill: parent
            radius: Theme.radius
            edge: Theme.brutal ? "transparent" : Theme.wash(Theme.accent, 0.35)
            depth: Theme.depthPopup
            fill: Theme.brutal ? Theme.face : Theme.popupFill
        }

        // Clicks on the panel itself must not dismiss it.
        MouseArea {
            anchors.fill: parent
        }

        ColumnLayout {
            id: content
            anchors.fill: parent
            anchors.margins: Theme.pad
            spacing: Theme.gap

            Text {
                Layout.fillWidth: true
                text: root.heading
                color: Theme.fg
                font.pixelSize: Theme.fontSizeTitle
                font.weight: Font.DemiBold
                wrapMode: Text.WordWrap
            }
            Text {
                Layout.fillWidth: true
                text: root.body
                color: Theme.fgDim
                font.pixelSize: Theme.fontSize
                wrapMode: Text.WordWrap
            }

            Flickable {
                id: list
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumHeight: 60
                implicitHeight: rows.implicitHeight
                contentHeight: rows.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}

                Column {
                    id: rows
                    width: list.width - Theme.gap
                    spacing: Theme.gap

                    Repeater {
                        model: root.parts

                        Column {
                            id: part
                            required property var modelData
                            width: rows.width
                            spacing: 2

                            Toggle {
                                width: parent.width
                                enabled: !part.modelData.cannot
                                text: part.modelData.label
                                checked: root.picked[part.modelData.id] === true
                                onToggled: root.set(part.modelData.id, checked)
                            }
                            Text {
                                x: 50 + Theme.gap
                                width: parent.width - x
                                text: part.modelData.cannot
                                      ? part.modelData.cannot
                                      : part.modelData.detail
                                visible: text !== ""
                                color: part.modelData.cannot ? Theme.warn : Theme.muted
                                font.pixelSize: Theme.fontSizeSmall
                                wrapMode: Text.WordWrap
                            }
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: Theme.gapSmall
                spacing: Theme.controlGap

                Item {
                    Layout.fillWidth: true
                }
                PillButton {
                    text: "Cancel"
                    onClicked: root.close()
                }
                PillButton {
                    id: acceptButton
                    text: root.acceptText
                    primary: true
                    enabled: root.count > 0
                    onClicked: root.accept()
                }
            }
        }
    }

    Keys.onEscapePressed: root.close()
    Keys.onReturnPressed: root.accept()
    Keys.onEnterPressed: root.accept()

    focus: visible
}
