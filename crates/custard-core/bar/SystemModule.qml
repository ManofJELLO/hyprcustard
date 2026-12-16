import QtQuick

// One of the machine's readings, as the Bar page picks (or none), beside
// the system mark, whose beat turns red when that reading is high. Click
// opens the system panel under it: all the readings, and what every hotkey
// does.
Module {
    id: sys

    // The system panel, and where the bar sits, to open the panel under this.
    property var panel: null
    property real barLeft: 0
    property var barScreen: null

    readonly property string stat: Config.systemStat
    readonly property bool bare: stat === "none"
    readonly property string short: ({ cpu: "CPU", memory: "RAM", cpu_temp: "CPU", gpu_temp: "GPU" })[stat] ?? ""
    // Two digits: a third runs on into the room on the left.
    readonly property string usual: stat === "cpu" || stat === "memory" ? "99%" : "99°C"
    property Need need: Need { stat: sys.stat; on: sys.shown }

    text: bare ? (Config.glyphs ? "" : "System")
        : Config.glyphs ? Stats.reading(stat) : short + " " + Stats.reading(stat)
    textAlign: "right"
    minText: bare ? "" : Config.glyphs ? usual : short + " " + usual
    spill: !bare
    icon: Config.glyphs ? chip : null
    iconGap: 5

    Component {
        id: chip
        SystemMark {
            hot: Stats.high(sys.stat)
            size: Math.min(Math.round(Theme.fontSize * 1.5), Config.height - 8)
        }
    }

    tooltip: (bare ? "" : Stats.name(stat) + (Stats.detail(stat) !== "" ? ": " + Stats.detail(stat) : "") + "\n")
             + "Click for system stats and hotkeys"

    buttons: Qt.LeftButton
    onClicked: {
        if (!sys.panel)
            return;
        sys.dismissTooltip();
        sys.panel.toggleAt(sys.barScreen, sys.barLeft + sys.mapToItem(null, sys.width / 2, 0).x);
    }
}
