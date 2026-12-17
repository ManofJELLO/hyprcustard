import QtQuick

// The notification mark (AlertMark): hollow with nothing in the list, red
// with something; hovering says how many. Click opens the panel: the
// machine's readings, the brightness, night light and power profile, what
// every hotkey does, the list and do not disturb. Right-click opens the
// power menu.
// One of the readings can stand beside it, as the Bar page picks. It turns
// red when it runs high.
// While something prints, the mark's lines are green.
// Do not disturb strikes it through and looks the same whatever waits: only
// hovering says.
// Where another program shows the notifications the mark is still here, for
// the rest.
Module {
    id: bell

    required property var center
    required property var menu

    readonly property int count: center ? center.count : 0
    readonly property bool dnd: center ? center.dnd : false

    readonly property bool on: Config.notifications

    // The reading beside the mark.
    readonly property string stat: Config.stat
    readonly property bool bare: stat === "none"
    readonly property bool high: !bare && Stats.high(stat)
    property Need need: Need { stat: bell.stat; on: bell.shown }
    readonly property string short: ({ cpu: "CPU ", memory: "RAM ", cpu_temp: "CPU ", gpu_temp: "GPU " })[stat] ?? ""
    // Two digits: a third runs on into the room on the left.
    readonly property string usual: bare ? "" : stat === "cpu" || stat === "memory" ? "99%" : "99°C"

    readonly property string word: !on ? "Menu"
          : dnd ? "Quiet"
          : (Printing.printing ? "Print" : "Notes") + (count > 0 ? " " + Math.min(count, 99) : "")
    text: Config.glyphs ? (bare ? "" : Stats.reading(stat))
          : bare ? word : short + Stats.reading(stat) + " · " + word
    minText: Config.glyphs ? usual
             : (bare ? "" : short + usual + " · ") + (on ? "Notes 99" : "Menu")
    spill: !bare
    textAlign: bare ? "center" : "right"
    textColor: high ? Theme.red : Theme.foreground
    icon: Config.glyphs ? markIcon : null
    iconGap: Theme.modulePad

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
    tooltip: (bare ? "" : Stats.name(stat) + (Stats.detail(stat) !== "" ? ": " + Stats.detail(stat) : "") + "\n")
             + prints
             + (!on ? "" : (count === 0 ? "No notifications" : count === 1 ? "1 notification" : count + " notifications")
                + (dnd ? "\nDo not disturb is on: popups are held back." : "") + "\n")
             + "Click to open; right-click for the power menu"

    buttons: Qt.LeftButton | Qt.RightButton
    onClicked: mouse => {
        bell.dismissTooltip();
        if (mouse.button === Qt.RightButton)
            bell.menu.toggle();
        else
            bell.center.togglePanel();
    }
}
