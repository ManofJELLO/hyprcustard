import QtQuick

// The screen's backlight (Backlight); scroll changes it by 5%. A machine
// without one (a desktop's monitors) hides it.
Module {
    id: light

    readonly property int percent: Backlight.percent
    readonly property var icons: [0xf00de, 0xf00df, 0xf00e0]

    // Kept in place while it looks, so finding a backlight moves nothing.
    visible: shown && (!Backlight.searched || Backlight.folder !== "")
    text: Config.glyphs ? percent + "% " + String.fromCodePoint(icons[Math.min(2, Math.floor(percent / 34))])
                        : "Light " + percent + "%"
    textAlign: "right"
    minText: Config.glyphs ? "100% " + String.fromCodePoint(icons[2]) : "Light 100%"
    tooltip: Backlight.device !== "" ? "Screen brightness (" + Backlight.device + ")\nScroll to change it."
                                     : "No backlight found"

    onScrolled: wheel => {
        if (Backlight.ready && wheel.angleDelta.y !== 0)
            Backlight.step(wheel.angleDelta.y > 0 ? 1 : -1);
    }

    property bool watching: false
    function watch(on) {
        if (on === light.watching)
            return;
        light.watching = on;
        Backlight.watchers += on ? 1 : -1;
    }
    onShownChanged: light.watch(light.shown)
    Component.onCompleted: light.watch(light.shown)
    Component.onDestruction: light.watch(false)
}
