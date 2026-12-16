import QtQuick

// The notification mark (AlertMark) and how many notifications are in the
// list: hollow with none, red with some. Click opens the list; right-click
// turns do not disturb on or off, which the mark shows struck through.
// Hidden while the bar does not show notifications.
Module {
    id: bell

    required property var center

    readonly property int count: center ? center.count : 0
    readonly property bool dnd: center ? center.dnd : false

    visible: shown && Config.notifications
    text: Config.glyphs
          ? (count > 0 ? String(Math.min(count, 99)) : "")
          : (dnd ? "Quiet" : "Notes") + (count > 0 ? " " + Math.min(count, 99) : "")
    minText: Config.glyphs ? "99" : "Quiet 99"
    icon: Config.glyphs ? markIcon : null

    Component {
        id: markIcon
        AlertMark {
            state: bell.dnd ? "quiet" : bell.count > 0 ? "waiting" : "none"
            size: Math.round(Theme.fontSize * 1.3)
        }
    }
    tooltip: (count === 0 ? "No notifications" : count === 1 ? "1 notification" : count + " notifications")
             + (dnd ? "\nDo not disturb is on: popups are held back." : "")
             + "\nClick for the list; right-click for do not disturb."

    buttons: Qt.LeftButton | Qt.RightButton
    onClicked: mouse => {
        if (!bell.center)
            return;
        if (mouse.button === Qt.RightButton) {
            bell.center.toggleDnd();
        } else {
            bell.dismissTooltip();
            bell.center.togglePanel();
        }
    }
}
