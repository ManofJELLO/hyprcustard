import QtQuick
import QtQuick.Controls.Basic
import dev.hyprcustard.gui

// A text field that looks like the rest of the app and commits on edit, so a
// value is never lost because the field still had focus when Save was pressed.
TextField {
    id: control

    property bool mono: false
    signal commit(string value)

    implicitHeight: Theme.rowHeight
    leftPadding: Theme.gap
    rightPadding: Theme.gap
    color: Theme.fg
    placeholderTextColor: Theme.muted
    selectionColor: Theme.accent
    selectedTextColor: Theme.onAccent
    font.pixelSize: Theme.fontSize
    font.family: control.mono ? Theme.monoFamily : font.family

    background: Inset {
        radius: Theme.radiusSmall
        ring: control.activeFocus
    }

    // In the style, when Settings asks for it; Qt's own caret otherwise.
    cursorDelegate: Theme.styledCaret ? styledCaret : null
    Component {
        id: styledCaret
        Caret {}
    }

    onEditingFinished: control.commit(control.text)
    Keys.onReturnPressed: control.commit(control.text)
    Keys.onEnterPressed: control.commit(control.text)
}
