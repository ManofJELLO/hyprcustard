import QtQuick
import QtQuick.Controls.Basic
import dev.hyprcustard.gui

Button {
    id: control

    property bool primary: false
    property bool danger: false
    property string tooltip: ""
    // Badge-sized, for a button that sits inside a row of labels rather than
    // in a row of its own.
    property bool compact: false
    // An icon instead of words: see Mark. Name it with Accessible.name.
    property string mark: ""
    // Every label the button can show, for one whose text changes: it keeps
    // the width of the widest, so a button beside it never moves.
    property var labels: []

    readonly property real _widest: {
        let w = 0
        for (let i = 0; i < control.labels.length; ++i)
            w = Math.max(w, labelMetrics.advanceWidth(control.labels[i]))
        return Math.ceil(w)
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            (control.mark !== "" ? 12 : implicitContentWidth) + leftPadding + rightPadding,
                            _widest + leftPadding + rightPadding)

    FontMetrics {
        id: labelMetrics
        font.pixelSize: control.compact ? Theme.fontSizeSmall : Theme.fontSize
        font.weight: Theme.brutal ? Font.Bold
                     : control.primary || control.compact ? Font.DemiBold : Font.Normal
    }

    implicitHeight: control.compact ? 22 : Theme.rowHeight
    padding: control.compact ? 2 : Theme.gap
    leftPadding: control.compact ? Theme.gap : Theme.pad
    rightPadding: control.compact ? Theme.gap : Theme.pad
    hoverEnabled: true

    readonly property color _tint: danger ? Theme.error : Theme.accent
    readonly property bool _sunk: control.down || control.checked
    // Neubrutalism fills a primary, danger or chosen button with its color
    // at full strength, black text on it.
    readonly property bool _filled: Theme.brutal && (control.primary || control.danger || control.checked)
                                    && control.enabled
    readonly property color _ink: {
        if (!control.enabled)
            return Theme.muted
        if (control._filled)
            return Theme.ink
        if (control.primary)
            return Theme.accent
        if (control.danger)
            return Theme.error
        return Theme.fg
    }
    readonly property real _radius: control.compact && !Theme.brutal ? height / 2 : Theme.radiusSmall

    // Raised, and pressed in while held. A primary or danger button says so
    // with the color of its text.
    background: Raised {
        id: face
        implicitHeight: control.implicitHeight
        opacity: control.enabled ? 1.0 : 0.45
        // Neubrutalism: a held button sits down into its shadow rather than
        // being pressed in, and one under the pointer lifts.
        sunk: Theme.brutal ? false : control._sunk
        pressed: control.down
        hovered: control.hovered && control.enabled
        radius: control._radius
        depth: Theme.brutal ? (control.compact ? Theme.depthSmall : Theme.depth)
               : control._sunk ? (control.compact ? 2 : Theme.depthSmall)
               : (control.compact ? 2 : (control.hovered ? Theme.depthSmall + 1 : Theme.depthSmall))
        ring: control.visualFocus
        ringColor: control._tint
        // Neubrutalism fills a primary or danger button with its color.
        fill: control._filled ? Theme.pop(control._tint)
              : (control._sunk ? Theme.well : Theme.face)
    }

    contentItem: Text {
        // On the face, wherever it has moved to.
        transform: Translate { x: face.shift; y: face.shift }
        text: control.text
        color: control._ink
        font.pixelSize: control.compact ? Theme.fontSizeSmall : Theme.fontSize
        font.weight: Theme.brutal ? Font.Bold
                     : control.primary || control.compact ? Font.DemiBold : Font.Normal
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }

    Loader {
        active: control.mark !== ""
        anchors.centerIn: parent
        transform: Translate { x: face.shift; y: face.shift }
        sourceComponent: Mark {
            kind: control.mark
            color: control._ink
            ground: face.fill
        }
    }

    Tip {
        text: control.tooltip
        visible: control.tooltip !== "" && control.hovered
        delay: 500
    }
}
