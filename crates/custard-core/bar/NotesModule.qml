import QtQuick

// The notification mark (AlertMark): hollow with nothing in the list, red
// with something; hovering says how many. Click opens the list; right-click
// turns do not disturb on or off, which the mark shows struck through.
// While something prints, the mark's lines are green.
// Do not disturb looks the same whatever waits: only hovering says.
// Hidden while the bar does not show notifications.
Module {
    id: bell

    required property var center

    readonly property int count: center ? center.count : 0
    readonly property bool dnd: center ? center.dnd : false

    visible: shown && Config.notifications
    text: Config.glyphs ? ""
          : dnd ? "Quiet"
          : (Printing.printing ? "Print" : "Notes") + (count > 0 ? " " + Math.min(count, 99) : "")
    minText: Config.glyphs ? "" : "Notes 99"
    icon: Config.glyphs ? markIcon : null

    Component {
        id: markIcon
        AlertMark {
            state: bell.dnd ? "quiet" : bell.count > 0 ? "waiting" : "none"
            printing: Printing.printing
            size: Math.round(Theme.fontSize * 1.3)
        }
    }
    // What prints, and the rest by their number.
    readonly property string prints: {
        const all = Printing.going;
        if (all.length === 0)
            return "";
        const j = all.find(j => j.trouble) ?? all.find(j => j.printing) ?? all[0];
        const name = j.name.length > 40 ? j.name.slice(0, 39) + "\u2026" : j.name;
        return name + ": " + j.status.charAt(0).toLowerCase() + j.status.slice(1)
               + (all.length > 1 ? "\nand " + (all.length - 1) + " more to print" : "") + "\n";
    }
    tooltip: prints + (count === 0 ? "No notifications" : count === 1 ? "1 notification" : count + " notifications")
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
