pragma ComponentBehavior: Bound

import QtQuick

// The launcher's caret drawn in the bar's style, for its search field's
// cursorDelegate while hyprcustard's Settings turns it on (Config.caret),
// as hyprcustard's own Caret.qml draws its fields':
//  - frosted acrylic: a glowing rainbow, its colors drifting slowly;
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

    // Acrylic's rainbow: half the color wheel from top to bottom, turning
    // once every few seconds, only while the caret shows.
    property real hue: 0
    NumberAnimation on hue {
        running: Config.acrylic && caret.shown
        from: 0
        to: 1
        duration: 6000
        loops: Animation.Infinite
    }
    function rainbow(at) {
        return Qt.hsva((caret.hue + at * 0.5) % 1, Theme.dark ? 0.7 : 0.85, Theme.dark ? 1 : 0.9, 1)
    }
    component Rainbow: Gradient {
        GradientStop { position: 0; color: caret.rainbow(0) }
        GradientStop { position: 0.33; color: caret.rainbow(0.33) }
        GradientStop { position: 0.67; color: caret.rainbow(0.67) }
        GradientStop { position: 1; color: caret.rainbow(1) }
    }

    // The glow, centered on the caret and wider than it: in acrylic the
    // rainbow's, in neumorphic the accent's.
    Repeater {
        model: Config.brutal ? [] : (Config.acrylic ? [[10, 0.14], [5, 0.3]] : [[6, 0.18]])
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
            gradient: Config.acrylic ? glowRainbow : null
            Rainbow { id: glowRainbow }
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
        color: Theme.aqua
        gradient: Config.acrylic ? coreRainbow : (Config.brutal ? null : coreLit)
        Rainbow { id: coreRainbow }
        Gradient {
            id: coreLit
            GradientStop { position: 0; color: Qt.lighter(Theme.aqua, 1.35) }
            GradientStop { position: 1; color: Theme.aqua }
        }
    }
}
