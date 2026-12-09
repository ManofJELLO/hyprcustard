import QtQuick

// The bell: how many notifications are in the list. Click opens the list;
// right-click turns do not disturb on or off, which the bell shows struck
// through. Hidden while the bar does not show notifications.
Module {
    id: bell

    required property var center

    readonly property int count: center ? center.count : 0
    readonly property bool dnd: center ? center.dnd : false

    visible: shown && Config.notifications
    text: Config.glyphs
          ? (count > 0 ? Math.min(count, 99) + " " : "") + String.fromCodePoint(dnd ? 0xf009b : count > 0 ? 0xf116b : 0xf009a)
          : (dnd ? "Quiet" : "Notes") + (count > 0 ? " " + Math.min(count, 99) : "")
    minText: Config.glyphs ? "99 " + String.fromCodePoint(0xf116b) : "Quiet 99"
    tooltip: (count === 0 ? "No notifications" : count === 1 ? "1 notification" : count + " notifications")
             + (dnd ? "\nDo not disturb is on: popups are held back." : "")
             + "\nClick for the list; right-click for do not disturb."
    padRight: 11

    buttons: Qt.LeftButton | Qt.RightButton
    onClicked: mouse => {
        if (!bell.center)
            return;
        if (mouse.button === Qt.RightButton)
            bell.center.toggleDnd();
        else
            bell.center.togglePanel();
    }
}
