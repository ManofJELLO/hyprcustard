import QtQuick
import Quickshell
import Quickshell.Services.Pipewire

// The default output's volume, by the shouting tiger (TigerMark): its speed
// lines show the level, and go when muted. Click mutes, scroll changes it
// by 1%, right-click opens the bar's sound panel under it, or the mixer the
// Bar page names when it has the panel off.
Module {
    id: vol

    // The sound panel, and where the bar sits, to open the panel under this.
    property var sound: null
    property real barLeft: 0
    property var barScreen: null

    readonly property var sink: Pipewire.defaultAudioSink
    PwObjectTracker { objects: vol.sink ? [vol.sink] : [] }

    readonly property bool ready: sink !== null && sink.audio !== null
    readonly property int percent: ready ? Math.round(sink.audio.volume * 100) : 0
    readonly property bool muted: ready && sink.audio.muted

    // With no output it shows as muted rather than hiding, so the modules
    // beside it never shift. The number's width is kept while it is hidden.
    text: Config.glyphs
          ? (muted || !ready ? "" : String(percent))
          : (!ready ? "No audio" : muted ? "Muted" : "Vol " + percent + "%")
    minText: Config.glyphs ? "100" : "Vol 100%"
    icon: Config.glyphs ? tigerIcon : null
    iconGap: 4

    Component {
        id: tigerIcon
        TigerMark {
            muted: vol.muted || !vol.ready
            mono: Config.volumeTiger === "mono"
            waves: vol.percent === 0 ? 0 : Math.min(3, Math.ceil(vol.percent / 34))
            size: Math.min(Math.round(Theme.fontSize * 1.65), Config.height - 8)
        }
    }
    tooltip: (vol.sink?.description ?? "No audio output")
             + (vol.ready ? (vol.muted ? "\nMuted" : "\n" + vol.percent + "%") : "")
             + (Config.soundPanel ? "\nRight-click for the sound panel" : "")
    padLeft: Theme.groupPad
    padRight: Theme.modulePad

    buttons: Qt.LeftButton | Qt.RightButton
    onClicked: mouse => {
        if (mouse.button === Qt.RightButton) {
            vol.dismissTooltip();
            if (Config.soundPanel && vol.sound)
                vol.sound.toggleAt(vol.barScreen, vol.barLeft + vol.mapToItem(null, vol.width / 2, 0).x);
            else
                Config.run(Config.mixer);
        } else if (ready) {
            Quiet.now();
            sink.audio.muted = !sink.audio.muted;
        }
    }
    onScrolled: wheel => {
        if (!ready || wheel.angleDelta.y === 0) return;
        const step = wheel.angleDelta.y > 0 ? 0.01 : -0.01;
        Quiet.now();
        sink.audio.volume = Math.max(0, Math.min(1, sink.audio.volume + step));
    }
}
