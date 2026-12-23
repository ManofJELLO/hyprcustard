import QtQuick
import QtQuick.Controls.Basic
import dev.hyprcustard.gui

// A slider with a label and an editable number beside it.
//
// `moved` fires while dragging (for a live preview) and `settled` fires once the
// drag ends or the number is typed — which is when the value is staged, so a
// drag stages once rather than two hundred times.
//
// `markValue` puts a tick on the track: where the value was before you started
// moving it. Set it only while that differs from the value, or it sits under
// the handle as noise.
Item {
    id: root

    property string label: ""
    property real from: 0
    property real to: 1
    property real stepSize: 0.01
    property real value: 0
    property bool integer: false
    // A reference point on the track, or null for none.
    property var markValue: null

    // True while the handle is held, so a caller feeding `value` from state
    // can leave it alone mid-drag.
    readonly property bool pressed: slider.pressed

    readonly property bool hasMark: root.markValue !== null && root.markValue !== undefined
                                    && root.markValue >= root.from && root.markValue <= root.to

    // `value` is the page's, bound to its state, and is never written here:
    // that would cut the binding, and the slider would stop following the
    // state. While held, and until the page answers, the handle shows where
    // it was let go.
    property bool waiting: false
    readonly property real shown: slider.pressed || root.waiting ? slider.value : root.value
    function follow() {
        root.waiting = false
        slider.value = Qt.binding(function () { return root.value })
        number.text = Qt.binding(function () { return root.format(root.shown) })
    }
    onValueChanged: if (root.waiting) root.follow()
    Timer {
        id: answer
        interval: 1500
        onTriggered: if (root.waiting) root.follow()
    }

    signal moved(real value)
    signal settled(real value)

    implicitHeight: Math.max(Theme.rowHeight, col.implicitHeight)
    implicitWidth: 320

    function format(v) {
        if (root.integer)
            return String(Math.round(v))
        var decimals = root.stepSize >= 1 ? 0 : (root.stepSize >= 0.1 ? 1 : (root.stepSize >= 0.01 ? 2 : 3))
        return v.toFixed(decimals)
    }

    Column {
        id: col
        width: parent.width
        spacing: 2

        Item {
            width: parent.width
            // Tall enough for the number box, so it is never clipped.
            height: Math.max(caption.implicitHeight, number.height)

            Text {
                id: caption
                text: root.label
                color: Theme.fgDim
                font.pixelSize: Theme.fontSize
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
            }

            LineEdit {
                id: number
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: 78
                height: 26
                implicitHeight: 26
                // The style's 6px top and bottom would leave the text less
                // room than its own height, cutting off the top of it.
                topPadding: 0
                bottomPadding: 0
                mono: true
                horizontalAlignment: Text.AlignRight
                text: root.format(root.shown)
                onCommit: function (v) {
                    var parsed = parseFloat(v)
                    if (isNaN(parsed))
                        parsed = root.value
                    parsed = Math.max(root.from, Math.min(root.to, parsed))
                    root.settled(parsed)
                    // The page's answer, or what it was, if it refused.
                    root.follow()
                }
            }
        }

        Slider {
            id: slider
            width: parent.width
            from: root.from
            to: root.to
            stepSize: root.stepSize
            value: root.value
            snapMode: Slider.SnapAlways
            implicitHeight: 22

            onMoved: root.moved(value)
            onPressedChanged: {
                if (pressed)
                    return
                root.waiting = true
                answer.restart()
                root.settled(value)
            }

            background: Inset {
                id: track
                x: slider.leftPadding
                y: slider.topPadding + slider.availableHeight / 2 - height / 2
                width: slider.availableWidth
                height: 8
                radius: Theme.brutal ? 0 : 4

                // The filled part.
                Rectangle {
                    width: Math.max(height, slider.visualPosition * parent.width)
                    height: parent.height
                    radius: Theme.brutal ? 0 : 4
                    visible: slider.visualPosition > 0
                    color: Theme.brutal ? (root.enabled ? Theme.pop(Theme.accent) : Theme.muted)
                                        : Theme.wash(root.enabled ? Theme.accent : Theme.muted, 0.7)
                }

                // Where the value sits in the file. Positioned on the handle's
                // own travel, not the track's full width, so the mark and the
                // handle line up at every value rather than only in the middle.
                Rectangle {
                    visible: root.hasMark
                    width: 2
                    height: 12
                    radius: 1
                    color: Theme.muted
                    anchors.verticalCenter: parent.verticalCenter
                    x: {
                        var span = root.to - root.from
                        var at = span === 0 ? 0 : (root.markValue - root.from) / span
                        return at * (track.width - 16) + 8 - width / 2
                    }
                }
            }

            handle: Raised {
                id: knob
                x: slider.leftPadding + slider.visualPosition * (slider.availableWidth - width)
                y: slider.topPadding + slider.availableHeight / 2 - height / 2
                // Neubrutalism: a square, outlined, over a small hard shadow,
                // sitting into it while held.
                width: Theme.brutal ? 18 : 16
                height: width
                radius: Theme.brutal ? 0 : 8
                depth: Theme.brutal ? Theme.depthSmall : (slider.pressed ? 1 : 2)
                pressed: slider.pressed
                outline: 2
                ring: slider.visualFocus

                // A dot in the accent, so the handle reads as part of the fill.
                Rectangle {
                    anchors.centerIn: parent
                    transform: Translate { x: knob.shift; y: knob.shift }
                    width: 6
                    height: 6
                    radius: Theme.brutal ? 0 : 3
                    color: root.enabled ? Theme.accent : Theme.muted
                }
            }
        }
    }
}
