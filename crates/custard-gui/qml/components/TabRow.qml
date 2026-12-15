import QtQuick
import dev.hyprcustard.gui

// The parts of one page, one shown at a time: a row of buttons that stay
// where they are, the chosen one pressed in.
ButtonRow {
    id: tabs

    property var labels: []
    property int current: 0

    Repeater {
        model: tabs.labels

        PillButton {
            required property string modelData
            required property int index
            text: modelData
            checked: tabs.current === index
            onClicked: tabs.current = index
        }
    }
}
