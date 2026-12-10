pragma ComponentBehavior: Bound

import QtQuick
import dev.hyprcustard.gui

// A text field's caret drawn in the app's style, for a field's
// cursorDelegate while Settings turns it on (Theme.styledCaret):
//  - frosted acrylic: a bright line in a soft glow, cool blue at the top
//    shading to warm amber at the bottom;
//  - neubrutalism: a thick accent block with a hard ink shadow;
//  - neumorphic: a softly lit accent line.
// The field places it and sets its height; it only blinks, and never
// shifts the text or anything else.
Item {
    id: caret

    // The field it is the caret of: a TextInput, or a control built on one.
    readonly property TextInput field: caret.parent as TextInput
    readonly property bool shown: caret.field !== null && caret.field.activeFocus
                                  && !caret.field.readOnly
                                  && caret.field.selectionStart === caret.field.selectionEnd

    width: Theme.brutal ? 3 : 2
    visible: caret.shown

    // Blinking, at the desktop's rate, fading rather than snapping. A
    // moving caret stays lit, as Qt's own does.
    property bool lit: true
    opacity: caret.lit ? 1 : 0
    Behavior on opacity {
        NumberAnimation { duration: 140; easing.type: Easing.InOutQuad }
    }
    Timer {
        id: blink
        interval: Application.styleHints.cursorFlashTime / 2
        running: caret.shown && interval > 0
        repeat: true
        onTriggered: caret.lit = !caret.lit
        onRunningChanged: caret.lit = true
    }
    Connections {
        target: caret.field
        function onCursorPositionChanged() {
            caret.lit = true
            if (blink.running)
                blink.restart()
        }
    }

    // Acrylic's glow: cool blue at the top, a hint of teal, warm amber at
    // the bottom. It holds still; only the blink changes it.
    component Spectrum: Gradient {
        GradientStop { position: 0; color: Qt.rgba(0.36, 0.70, 1.0, 1) }
        GradientStop { position: 0.5; color: Qt.rgba(0.55, 0.86, 0.76, 1) }
        GradientStop { position: 1; color: Qt.rgba(1.0, 0.70, 0.30, 1) }
    }

    // The glow, centered on the caret and wider than it, in layers that
    // fade outward: in acrylic the spectrum's, in neumorphic the accent's.
    Repeater {
        model: Theme.brutal ? [] : (Theme.acrylic ? [[18, 0.05], [14, 0.07], [10, 0.1], [7, 0.14], [4, 0.22]]
                                            : [[6, 0.18]])
        Rectangle {
            id: glow
            required property var modelData
            width: glow.modelData[0]
            height: caret.height + glow.modelData[0] / 2
            x: (caret.width - glow.width) / 2
            y: -glow.modelData[0] / 4
            radius: glow.width / 2
            opacity: glow.modelData[1]
            color: Theme.accent
            gradient: Theme.acrylic ? glowSpectrum : null
            Spectrum { id: glowSpectrum }
        }
    }

    // Neubrutalism's hard shadow, down and to the right.
    Rectangle {
        visible: Theme.brutal
        x: 2
        y: 2
        width: caret.width
        height: caret.height
        color: Theme.ink
    }

    // The caret itself.
    Rectangle {
        anchors.fill: parent
        radius: Theme.brutal ? 0 : 1
        // In acrylic a plain bright line: white on dark, the text's color on light.
        color: Theme.acrylic ? (Theme.dark ? "white" : Theme.fg) : Theme.accent
        gradient: Theme.acrylic || Theme.brutal ? null : coreLit
        Gradient {
            id: coreLit
            GradientStop { position: 0; color: Qt.lighter(Theme.accent, 1.35) }
            GradientStop { position: 1; color: Theme.accent }
        }
    }
}
