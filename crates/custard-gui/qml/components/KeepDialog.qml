import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// "Keep these settings?", after a change that could leave someone unable to
// undo it themselves: swapped mouse buttons, a keyboard layout they cannot
// type in, a cursor they cannot see.
//
// It counts down, and when it runs out the change is put back. The session
// has also started a process of its own that puts it back a few seconds
// later still, should this window hang or close: Keep stops both. It opens
// over the window, centered, and moves nothing behind it.
Item {
    id: root

    anchors.fill: parent
    visible: App.guard !== null
    z: 210

    readonly property int guardId: App.guard ? App.guard.id : -1
    property int secondsLeft: 0

    // A new change, or a further one, starts the count again.
    onGuardIdChanged: {
        if (root.guardId < 0) {
            tick.stop()
            return
        }
        root.secondsLeft = App.guard.seconds || 15
        tryField.text = ""
        tick.restart()
        // A keyboard change is tried by typing; anything else, by reaching
        // for the button.
        if (App.guard.keyboard === true)
            tryField.forceActiveFocus()
        else if (App.guard.screens === true)
            // On a dark screen, a hopeful Enter must not keep it.
            backButton.forceActiveFocus()
        else
            keepButton.forceActiveFocus()
    }

    Timer {
        id: tick
        interval: 1000
        repeat: true
        onTriggered: {
            root.secondsLeft -= 1
            if (root.secondsLeft <= 0) {
                tick.stop()
                App.run("look.guardRevert", { id: root.guardId })
            }
        }
    }

    // Swallows clicks and keys aimed at the window behind it: the answer is
    // one of the two buttons, or the countdown.
    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.bg
        opacity: 0.7
    }

    Rectangle {
        anchors.centerIn: parent
        width: Math.min(460, root.width - 2 * Theme.pad)
        height: content.implicitHeight + 2 * Theme.pad
        radius: Theme.radius
        color: "transparent"

        Raised {
            anchors.fill: parent
            z: -1
            radius: parent.radius
            edge: Theme.brutal ? "transparent" : Theme.wash(Theme.accent, 0.35)
            depth: Theme.depthPopup
            fill: Theme.brutal ? Theme.face : Theme.popupFill
        }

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
                text: "Keep these settings?"
                color: Theme.fg
                font.pixelSize: Theme.fontSizeTitle
                font.weight: Font.DemiBold
                wrapMode: Text.WordWrap
            }

            Text {
                Layout.fillWidth: true
                text: App.guard
                      ? "Changed: " + (App.guard.labels || []).join(", ") + ". If anything stopped "
                        + "working, wait: " + ((App.guard.labels || []).length === 1 ? "it goes" : "they go")
                        + " back by " + ((App.guard.labels || []).length === 1 ? "itself" : "themselves")
                        + " in " + root.secondsLeft + " second" + (root.secondsLeft === 1 ? "" : "s") + "."
                      : ""
                color: Theme.fgDim
                font.pixelSize: Theme.fontSize
                wrapMode: Text.WordWrap
            }

            LineEdit {
                id: tryField
                Layout.fillWidth: true
                visible: App.guard !== null && App.guard.keyboard === true
                placeholderText: "Type here to try it"
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: Theme.gapSmall
                spacing: Theme.controlGap

                Item {
                    Layout.fillWidth: true
                }

                PillButton {
                    id: backButton
                    text: "Put back now"
                    Keys.onReturnPressed: backButton.clicked()
                    Keys.onEnterPressed: backButton.clicked()
                    onClicked: {
                        tick.stop()
                        App.run("look.guardRevert", { id: root.guardId })
                    }
                }

                PillButton {
                    id: keepButton
                    text: "Keep"
                    primary: true
                    onClicked: {
                        tick.stop()
                        App.run("look.guardKeep", {})
                    }
                    Keys.onReturnPressed: keepButton.clicked()
                    Keys.onEnterPressed: keepButton.clicked()
                }
            }
        }
    }
}
