import QtQuick
import dev.hyprcustard.gui

// A Dropdown whose entries come from the app's state: it shows what the
// state says is chosen, and only asks for a change.
Dropdown {
    id: choice

    property var labels: []
    // What is chosen now, in the list.
    property int at: 0
    signal chose(int index)

    // As text, so a new state with the same entries is no change: the
    // list would be made again, under the pointer if it is open.
    readonly property string entries: JSON.stringify(choice.labels)
    // A ComboBox goes to its first entry when its model changes, and to
    // the picked one before the session has answered.
    function follow() {
        choice.currentIndex = Qt.binding(function () { return choice.at })
    }
    width: Math.min(parent ? parent.width : 320, 320)
    model: JSON.parse(choice.entries)
    onModelChanged: choice.follow()
    Component.onCompleted: choice.follow()
    onActivated: function (i) {
        choice.follow()
        if (i !== choice.at)
            choice.chose(i)
    }
}
