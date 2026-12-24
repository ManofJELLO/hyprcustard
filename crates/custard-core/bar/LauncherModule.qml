import QtQuick
import Quickshell

// hyprcustard's mark: click opens the app launcher, right-click hyprcustard
// itself.
Module {
    id: button

    required property var launcher

    text: Config.glyphs ? "" : "Apps"
    icon: Config.glyphs ? logo : null
    tooltip: "Click for your apps; right-click for hyprcustard"
    // At the bar's end; the clock comes after as the marks on the right do.
    padLeft: Theme.groupPad

    Component {
        id: logo
        CustardMark { size: Math.min(Math.round(Theme.fontSize * 1.6), Config.height - 8) }
    }

    buttons: Qt.LeftButton | Qt.RightButton
    onClicked: mouse => {
        button.dismissTooltip();
        // Already running, it shows its window.
        if (mouse.button === Qt.RightButton)
            Quickshell.execDetached(Config.inUnit([Config.app]));
        else
            button.launcher.toggle();
    }
}
