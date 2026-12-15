import QtQuick
import Quickshell

// Closes a window that casts a shadow: the shadow fades first, and then the
// window goes. Bind the window's `visible` to `shown`, and its shapes'
// `cast` to `cast`.
//
// Hyprland fades a closed window from a picture of it, and (0.57) blurs
// behind all of that picture, whatever region the window had named for it
// (BlurArea): a shadow still in it turned dark as it went. The card alone
// is in the picture this way, and fades with the blur behind it.
//
// What the window shows must stay as it is until `gone`: anything reset on
// closing is seen to change. It takes no clicks or keys by then (`closing`).
Scope {
    id: root

    property bool open: false
    // Whether the window is up: from `open` until its shadow has gone.
    property bool shown: false
    readonly property bool closing: root.shown && !root.open
    // How much of its shadow a shape casts, 1 to 0.
    property real cast: 1
    // The window is down, and what it showed can be reset.
    signal gone()

    function apply() {
        if (root.open) {
            fade.stop();
            end.stop();
            root.cast = 1;
            root.shown = true;
        } else if (root.shown) {
            fade.restart();
            end.restart();
        }
    }
    onOpenChanged: root.apply()
    Component.onCompleted: root.apply()

    NumberAnimation {
        id: fade
        target: root
        property: "cast"
        to: 0
        duration: 60
    }
    // Long enough after the fade that a frame without the shadow is the
    // last one drawn. A timer, so that the window goes whether or not its
    // screen is drawing.
    Timer {
        id: end
        interval: 100
        onTriggered: {
            root.shown = false;
            root.gone();
        }
    }
}
