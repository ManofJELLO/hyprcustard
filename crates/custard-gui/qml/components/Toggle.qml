import QtQuick
import QtQuick.Controls.Basic
import dev.hyprcustard.gui

Switch {
    id: control

    // Shown on hover, when set.
    property string tooltip: ""

    implicitHeight: Math.max(26, contentItem.implicitHeight)
    font.pixelSize: Theme.fontSize

    // A pressed-in track with a raised knob. On, the track fills with the
    // accent and the knob takes it too.
    indicator: Inset {
        implicitWidth: 42
        implicitHeight: Theme.brutal ? 24 : 22
        x: control.leftPadding
        y: parent.height / 2 - height / 2
        radius: Theme.brutal ? 0 : height / 2
        fill: control.checked ? (Theme.brutal ? Theme.pop(Theme.accent) : Theme.wash(Theme.accent, 0.45)) : Theme.well
        opacity: control.enabled ? 1.0 : 0.45

        // Neubrutalism: a square knob, outlined thinner, clear of the track's
        // outline.
        Raised {
            readonly property int inset: Theme.brutal ? Theme.inkWidth + 2 : 3
            x: control.checked ? parent.width - width - inset : inset
            y: inset
            width: parent.height - 2 * inset
            height: width
            outline: 2
            radius: Theme.brutal ? 0 : 8
            depth: Theme.brutal ? 0 : 2
            // Neubrutalism fills the track instead, so the knob stays plain.
            fill: control.checked && !Theme.brutal ? Theme.accent : Theme.face

            Behavior on x {
                NumberAnimation { duration: 110; easing.type: Easing.OutCubic }
            }
        }
    }

    contentItem: Text {
        text: control.text
        color: Theme.fgDim
        font: control.font
        leftPadding: control.indicator.width + Theme.gap
        verticalAlignment: Text.AlignVCenter
        // Wraps when the toggle is narrower than its label; one that is
        // given no width keeps the label on one line.
        wrapMode: Text.WordWrap
    }

    Tip {
        text: control.tooltip
        visible: control.tooltip !== "" && control.hovered
    }
}
