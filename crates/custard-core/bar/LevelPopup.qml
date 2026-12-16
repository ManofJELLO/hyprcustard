import QtQuick
import Quickshell
import Quickshell.Services.Pipewire
import Quickshell.Wayland

// The volume, the microphone's mute or the brightness, shown for a moment
// near the bottom of the focused monitor as a key changes it, whichever
// program the key runs. The volume comes from PipeWire, so it shows for any
// key; the brightness only for the bar's own (`call brightness up`), or it
// would pop up as the screen dims on its own.
//
// It takes no clicks and no keys: the pointer goes through it, so it is
// never in the way of what is under it. Changing the volume on the bar or
// in the sound panel does not show it.
PanelWindow {
    id: root

    // The sound panel is open, and shows the same.
    property bool hushed: false

    property bool open: false
    // "volume", "mic" or "brightness".
    property string kind: "volume"

    readonly property var sink: Pipewire.defaultAudioSink
    readonly property var source: Pipewire.defaultAudioSource
    PwObjectTracker { objects: [root.sink, root.source].filter(n => n) }

    readonly property real volume: sink?.audio ? sink.audio.volume : 0
    readonly property bool muted: sink?.audio ? sink.audio.muted : false
    readonly property bool micMuted: source?.audio ? source.audio.muted : false

    // A new output or input comes with its own level, which nobody set just
    // now: it is taken in quietly.
    property bool settledOut: false
    property bool settledIn: false
    onSinkChanged: { root.settledOut = false; settleOut.restart(); }
    onSourceChanged: { root.settledIn = false; settleIn.restart(); }
    Timer { id: settleOut; interval: 1500; running: true; onTriggered: root.settledOut = true }
    Timer { id: settleIn; interval: 1500; running: true; onTriggered: root.settledIn = true }

    onVolumeChanged: if (root.settledOut) root.show("volume")
    onMutedChanged: if (root.settledOut) root.show("volume")
    onMicMutedChanged: if (root.settledIn) root.show("mic")

    function brightness(way) {
        Backlight.step(way);
        if (Backlight.folder !== "" || !Backlight.searched)
            root.show("brightness");
    }

    function show(what) {
        if (!Config.levelPopup || root.hushed || (what !== "brightness" && Date.now() < Quiet.until))
            return;
        root.kind = what;
        // It stays on the monitor it came up on until it goes.
        if (!closer.shown)
            root.screen = Config.menuScreen();
        root.open = true;
        away.restart();
    }
    Timer {
        id: away
        interval: 1500
        onTriggered: root.open = false
    }

    readonly property bool off: kind === "volume" ? muted : kind === "mic" ? micMuted : false
    readonly property real level: kind === "brightness" ? Backlight.percent / 100 : volume

    visible: closer.shown
    Closing {
        id: closer
        open: root.open
    }
    color: "transparent"
    readonly property int pad: Theme.panelRoom
    readonly property int cardHeight: Math.round(Theme.fontSize * 4)
    implicitWidth: 2 * pad + Math.round(Theme.fontSize * 24)
    implicitHeight: 2 * pad + cardHeight
    exclusionMode: ExclusionMode.Ignore
    anchors.bottom: true
    margins.bottom: Math.round((root.screen ? root.screen.height : 1080) * 0.1)
    // Nothing of it takes the pointer.
    mask: Region {}
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "quickshell"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    BlurArea {
        window: root
        on: Config.blur
        item: panel.cardItem
        radius: panel.cardRadius
    }

    TextMetrics {
        id: widest
        font.family: Theme.font
        font.pixelSize: Theme.fontSize + 1
        text: "Muted"
    }

    Panel {
        id: panel
        anchors.fill: parent
        closing: closer

        // The mark's place is as wide as the widest of them.
        Item {
            id: mark
            readonly property int size: Math.round(Theme.fontSize * 2)
            anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
            width: Math.ceil(mark.size * 1.3)
            height: mark.size

            TigerMark {
                visible: root.kind === "volume"
                anchors.centerIn: parent
                size: mark.size
                mono: Config.volumeTiger === "mono"
                muted: root.muted
                waves: root.volume <= 0 ? 0 : Math.min(3, Math.ceil(root.volume * 100 / 34))
            }
            Text {
                visible: root.kind !== "volume"
                anchors.centerIn: parent
                text: root.kind === "mic"
                      ? (Config.glyphs ? String.fromCodePoint(root.micMuted ? 0xf036d : 0xf036c) : "Mic")
                      : Config.glyphs ? String.fromCodePoint(0xf00e0) : "Light"
                color: Theme.foreground
                font.family: Theme.font
                font.pixelSize: Config.glyphs ? mark.size : Theme.fontSize
            }
        }
        Meter {
            visible: root.kind !== "mic"
            anchors {
                left: mark.right
                leftMargin: 14
                right: said.left
                rightMargin: 14
                verticalCenter: parent.verticalCenter
            }
            value: root.level
            tint: root.off ? Theme.dim : root.kind === "brightness" ? Theme.yellow : Theme.aqua
        }
        Text {
            visible: root.kind === "mic"
            anchors { left: mark.right; leftMargin: 14; verticalCenter: parent.verticalCenter }
            text: root.micMuted ? "Microphone muted" : "Microphone on"
            color: Theme.foreground
            font.family: Theme.font
            font.pixelSize: Theme.fontSize + 1
        }
        Text {
            id: said
            visible: root.kind !== "mic"
            anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter }
            width: Math.ceil(widest.advanceWidth)
            horizontalAlignment: Text.AlignRight
            text: root.off ? "Muted" : Math.round(root.level * 100) + "%"
            color: Theme.foreground
            font.family: Theme.font
            font.pixelSize: Theme.fontSize + 1
        }
    }
}
