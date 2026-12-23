import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// The shader, running.
//
// Not a simulation of the plugin — a second Hyprland with the plugin loaded
// into it, rendering a temporary copy of the shader with whatever values are
// staged right now. The window in it opens, holds and closes on a loop, which
// is the only way to see an open or close shader at all.
//
// Frames arrive as a file on disk that the backend rewrites; the cache buster
// on the URL is what makes Qt look at it again.
Item {
    id: pane

    property string shaderPath: ""
    property string shaderName: ""

    // Title bars instead of a shader: two windows that stay open, with
    // CustardBars loaded. `shaderPath` is then the backend's marker for them.
    property bool bars: false
    // False while there is nothing to run, with `notReady` saying why.
    property bool ready: true
    property string notReady: ""

    // What the backend was asked for. The image is scaled to fit afterwards,
    // so resizing the pane costs sharpness rather than a restart.
    readonly property int captureWidth: 760
    readonly property int captureHeight: 480

    readonly property bool showingThis: App.previewRunning
                                        && App.previewShader === pane.shaderPath

    // True from the first frame drawn until the preview is not this shader's
    // any more. What is on screen cannot be keyed on the image's own status:
    // the frame is replaced ten times a second, and every gap between one
    // frame and the next — or a single read that comes back late or empty —
    // would drop the pane back to its "Not running" placeholder and flash it
    // over a preview that is running perfectly well.
    property bool hasFrame: false

    // Coming up, until there is a picture: the compositor is running a moment
    // before its first frame is here, and that is not "Not running".
    readonly property bool starting: App.previewBusy || (pane.showingThis && !pane.hasFrame)

    onShowingThisChanged: {
        if (!pane.showingThis)
            pane.hasFrame = false
    }

    // Stand the window on the user's own wallpaper, or on the pane's color.
    property bool desktopBackdrop: true

    // The screen keeps the frame's shape, up to this tall: a page that
    // stacks the pane over its settings leaves them room.
    property real frameMax: 100000
    readonly property color _ground: Theme.opaque(Theme.well)

    implicitWidth: 380
    implicitHeight: column.implicitHeight + Theme.pad * 2

    // This pane asked for the run in flight or on screen, and for which
    // shader: another pane's run is not this one's to stop.
    property bool started: false
    property string lastPath: ""

    function start() {
        pane.started = true
        pane.lastPath = pane.shaderPath
        // The screen's own color, so the frame's empty space and the screen
        // it is drawn on are the same shade and the seam disappears.
        App.previewStart(pane.shaderPath, pane.captureWidth, pane.captureHeight,
                         pane._ground, pane.desktopBackdrop)
    }

    // Anything that means "you are not looking at this any more" has to take
    // the compositor with it: nothing else will.
    //
    // The guard is on more than `previewRunning`, because that is false for
    // the several seconds a start is in flight — and a start abandoned
    // half-way still lands, leaving a compositor cycling terminals for a pane
    // nobody can see. Stopping when nothing is running is a no-op anyway.
    function stopIfMine(path) {
        pane.hasFrame = false
        var shader = path === undefined ? pane.shaderPath : path
        var mine = pane.started
                   && (App.previewBusy || (App.previewRunning && App.previewShader === shader))
        if (mine)
            App.previewStop()
        pane.started = pane.started && !mine && App.previewBusy
    }

    // A page once built is kept (see LazyPage), so this fires at window
    // teardown and not a moment before. Leaving the page is
    // `onVisibleChanged` below; this is the app closing.
    Component.onDestruction: pane.stopIfMine()

    // Which is why visibility matters: a hidden page is still a live object
    // with a live timer, and without this the preview would go on running —
    // and grabbing ten frames a second — behind whatever page you switched to.
    // Looked at a moment later, as a resize moves the pane between two places
    // on its page, and it may be hidden for an instant on the way.
    onVisibleChanged: Qt.callLater(pane.stopIfHidden)
    function stopIfHidden() {
        if (!pane.visible) {
            pane.stopIfMine()
            frame.source = ""
        }
    }

    onShaderPathChanged: {
        // What it was showing until now is the one to stop.
        var was = pane.lastPath
        pane.lastPath = pane.shaderPath
        pane.stopIfMine(was)
        frame.source = ""
    }

    // Any command may have changed what is staged, and pushing it is one file
    // write that the plugin notices by itself.
    Connections {
        target: App
        function onStateChanged() {
            if (pane.showingThis)
                App.previewUpdate(pane.shaderPath)
        }
    }

    Timer {
        // Ten frames a second: enough to read an animation, few enough that a
        // grim per frame stays out of the way. One that takes longer than a
        // tick is waited for, not asked for twice.
        interval: 100
        running: pane.showingThis && pane.visible
        repeat: true
        onTriggered: App.previewFrame()
    }
    Connections {
        target: App.backend
        function onPreviewFrameReady(url) {
            if (pane.showingThis && pane.visible)
                frame.source = url
        }
    }

    Raised {
        anchors.fill: parent
    }

    ColumnLayout {
        id: column
        anchors.fill: parent
        anchors.margins: Theme.pad
        spacing: Theme.gap

        ButtonRow {
            Text {
                height: 22
                verticalAlignment: Text.AlignVCenter
                text: "Preview"
                color: Theme.fg
                font.pixelSize: Theme.fontSizeLarge
                font.weight: Theme.brutal ? Font.Black : Font.DemiBold
            }

            PillButton {
                compact: true
                labels: ["On your wallpaper", "On a plain color"]
                text: pane.desktopBackdrop ? "On your wallpaper" : "On a plain color"
                tooltip: pane.desktopBackdrop
                         ? "Standing on your own wallpaper, photographed without any of your "
                           + "windows in the way. Click for a plain color instead."
                         : "Standing on the pane's own color. Click to stand it on your "
                           + "wallpaper instead."
                onClicked: {
                    pane.desktopBackdrop = !pane.desktopBackdrop
                    // Straight to start, with no stop first: starting already
                    // tears down whatever is running, and doing it here too
                    // races — the stop runs on a thread of its own, so a slow
                    // one could land after the new preview and kill it.
                    if (pane.showingThis)
                        pane.start()
                }
            }

            PillButton {
                compact: true
                enabled: !App.previewBusy && App.hyprlandRunning && pane.shaderPath !== ""
                         && (pane.ready || pane.showingThis)
                labels: ["Starting…", "Stop", "Run it"]
                text: App.previewBusy ? "Starting…" : (pane.showingThis ? "Stop" : "Run it")
                tooltip: !App.hyprlandRunning
                         ? "Hyprland is not running, so there is nothing to run a preview in"
                         : !pane.ready ? pane.notReady
                         : pane.bars ? "Run CustardBars in a Hyprland of its own and watch the bars here"
                         : "Run this shader in a Hyprland of its own and watch it here"
                onClicked: pane.showingThis ? App.previewStop() : pane.start()
            }

            // Last, so its showing up moves neither button.
            Badge {
                visible: pane.showingThis && pane.hasFrame
                text: "live"
                tint: Theme.ok
            }
        }

        Raised {
            id: screen
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.minimumHeight: 120
            // Tall enough for the words in it, in a narrow pane.
            Layout.preferredHeight: Math.min(pane.frameMax, Math.max(180,
                Math.round(screen.width * pane.captureHeight / pane.captureWidth)))
            sunk: true
            fill: pane._ground
            radius: Theme.radiusSmall

            Image {
                id: frame
                anchors.fill: parent
                // Clear of the screen's shaded rim and its round corners.
                anchors.margins: Theme.gapSmall
                fillMode: Image.PreserveAspectFit
                // The file keeps its name and changes underneath us, so Qt has
                // to be told not to trust what it already read.
                cache: false
                // Loaded on the spot rather than on the loader thread. An
                // asynchronous load leaves the image without a picture for the
                // moment it takes, and at ten frames a second that moment is
                // most of them. It is small and not compressed, so reading it
                // takes a few milliseconds.
                asynchronous: false
                visible: pane.showingThis && pane.hasFrame
                smooth: true
                onStatusChanged: {
                    if (status === Image.Ready)
                        pane.hasFrame = true
                }
            }

            EmptyState {
                anchors.centerIn: parent
                width: Math.min(300, parent.width - Theme.pad * 2)
                visible: !frame.visible
                title: pane.starting
                       ? "Starting a compositor…"
                       : (App.hyprlandRunning ? "Not running" : "Hyprland is not running")
                body: {
                    if (pane.starting)
                        return "A second Hyprland is coming up with the plugin loaded."
                    if (!App.hyprlandRunning)
                        return "The preview runs a nested Hyprland, so it needs a session to "
                             + "nest inside."
                    if (!pane.ready)
                        return pane.notReady
                    if (pane.bars)
                        return "Run it to see the title bars on two real windows, one focused, "
                             + "with the settings and buttons you have staged."
                    return "Run it to see " + (pane.shaderName === "" ? "this shader"
                                                                      : pane.shaderName)
                         + " on a real window, with the values you have staged."
                }
            }
        }

        // Always there, so starting the preview moves nothing.
        Text {
            Layout.fillWidth: true
            text: pane.bars
                  ? "Changes show here as you make them, buttons too; nothing is written to "
                    + "your config until you save. Buttons shown only under the pointer stay "
                    + "hidden, since nothing points at the preview."
                  : "The window opens, holds and closes on a loop — an open or close shader "
                    + "only exists during that. Values you change here are written to a copy, "
                    + "never to your shader."
            color: Theme.muted
            font.pixelSize: Theme.fontSizeSmall
            wrapMode: Text.WordWrap
        }
    }
}
