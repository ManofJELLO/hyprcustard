import QtQuick

// The notification mark (AlertMark): hollow with nothing in the list, red
// with something; hovering says how many. Click opens the panel: the list,
// do not disturb, and the brightness, night light and power profile.
// Right-click opens the power menu.
// While something prints, the mark's lines are green.
// Do not disturb strikes it through and looks the same whatever waits: only
// hovering says.
// Where another program shows the notifications the mark is still here, for
// the rest; with nothing for the panel to show, any click is the power menu.
Module {
    id: bell

    required property var center
    required property var menu

    readonly property int count: center ? center.count : 0
    readonly property bool dnd: center ? center.dnd : false

    readonly property bool on: Config.notifications
    // The panel has something to show.
    readonly property bool useful: center ? center.useful : false

    text: Config.glyphs ? ""
          : !on ? "Menu"
          : dnd ? "Quiet"
          : (Printing.printing ? "Print" : "Notes") + (count > 0 ? " " + Math.min(count, 99) : "")
    minText: Config.glyphs || !on ? "" : "Notes 99"
    icon: Config.glyphs ? markIcon : null

    Component {
        id: markIcon
        AlertMark {
            state: !bell.on ? "none" : bell.dnd ? "quiet" : bell.count > 0 ? "waiting" : "none"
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
    tooltip: prints
             + (!on ? "" : (count === 0 ? "No notifications" : count === 1 ? "1 notification" : count + " notifications")
                + (dnd ? "\nDo not disturb is on: popups are held back." : "") + "\n")
             + (useful ? "Click to open; right-click for the power menu" : "Click for the power menu")

    buttons: Qt.LeftButton | Qt.RightButton
    onClicked: mouse => {
        bell.dismissTooltip();
        if (mouse.button === Qt.RightButton || !bell.useful)
            bell.menu.toggle();
        else
            bell.center.togglePanel();
    }
}
