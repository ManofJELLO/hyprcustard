pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Effects

// The launcher's caret drawn in the bar's style, for its search field's
// cursorDelegate while hyprcustard's Settings turns it on (Config.caret),
// as hyprcustard's own Caret.qml draws its fields':
//  - frosted acrylic: a bright line in a soft glow, cool blue at the top
//    shading to warm amber at the bottom;
//  - neubrutalism: a thick accent block with a hard ink shadow;
//  - neumorphic and flat: a softly lit accent line.
// The field places it and sets its height; it only blinks, and never
// shifts the text or anything else.
Item {
    id: caret

    // The field it is the caret of: a TextInput, or a control built on one.
    readonly property TextInput field: caret.parent as TextInput
    readonly property bool shown: caret.field !== null && caret.field.activeFocus
                                  && !caret.field.readOnly
                                  && caret.field.selectionStart === caret.field.selectionEnd

    width: Config.brutal ? 3 : 2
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

    // Acrylic's spectrum: cool blue at the top, a hint of teal, warm amber at
    // the bottom. It holds still; only the blink changes it.
    component Spectrum: Gradient {
        GradientStop { position: 0; color: Qt.rgba(0.36, 0.70, 1.0, 1) }
        GradientStop { position: 0.5; color: Qt.rgba(0.55, 0.86, 0.76, 1) }
        GradientStop { position: 1; color: Qt.rgba(1.0, 0.70, 0.30, 1) }
    }

    // Acrylic's glow: the spectrum drawn as a line a little wider and
    // longer than the caret, out of sight, then blurred around it.
    Item {
        id: spectrumLine
        readonly property int spread: 24
        x: -spectrumLine.spread
        y: -spectrumLine.spread
        width: caret.width + 2 * spectrumLine.spread
        height: caret.height + 2 * spectrumLine.spread
        visible: false
        // Always on in acrylic: switched off as the caret hid, the blur
        // below did not pick the layer up again, and the glow was gone
        // after the first keystroke.
        layer.enabled: Config.acrylic
        Rectangle {
            anchors.centerIn: parent
            width: 6
            height: caret.height + 6
            radius: 3
            gradient: Spectrum {}
        }
    }
    MultiEffect {
        visible: Config.acrylic
        source: spectrumLine
        anchors.fill: spectrumLine
        autoPaddingEnabled: false
        blurEnabled: true
        blurMax: 20
        blur: 1
    }

    // Neumorphic's glow, the accent's, a little wider than the caret.
    Repeater {
        model: Config.brutal || Config.acrylic ? [] : [[6, 0.18]]
        Rectangle {
            id: glow
            required property var modelData
            width: glow.modelData[0]
            height: caret.height + glow.modelData[0] / 2
            x: (caret.width - glow.width) / 2
            y: -glow.modelData[0] / 4
            radius: glow.width / 2
            opacity: glow.modelData[1]
            color: Theme.aqua
        }
    }

    // Neubrutalism's hard shadow, down and to the right.
    Rectangle {
        visible: Config.brutal
        x: 2
        y: 2
        width: caret.width
        height: caret.height
        color: Theme.ink
    }

    // The caret itself.
    Rectangle {
        anchors.fill: parent
        radius: Config.brutal ? 0 : 1
        // In acrylic a plain bright line: white on dark, the text's color on light.
        color: Config.acrylic ? (Theme.dark ? "white" : Theme.foreground) : Theme.aqua
        gradient: Config.acrylic || Config.brutal ? null : coreLit
        Gradient {
            id: coreLit
            GradientStop { position: 0; color: Qt.lighter(Theme.aqua, 1.35) }
            GradientStop { position: 1; color: Theme.aqua }
        }
    }
}
