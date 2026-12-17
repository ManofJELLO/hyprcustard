import QtQuick
import QtQuick.Layouts
import dev.hyprcustard.gui

// A row of buttons that wraps onto another line when its box is too narrow
// for it, instead of running past the box's edge. It rewraps only when the
// window is resized, which the user does; nothing else moves a button.
//
// It takes the width it is given (its parent's, or its layout's) and never
// asks a layout for more: a long row must not widen the card around it.
Flow {
    width: parent ? parent.width : implicitWidth
    spacing: Theme.controlGap
    Layout.fillWidth: true
    Layout.minimumWidth: 0
    Layout.preferredWidth: 0
}
