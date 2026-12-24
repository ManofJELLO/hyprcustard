import QtQuick
import QtQuick.Layouts

// One bar section: padded text, hover tooltip and mouse handling. `minText` reserves width so changing numbers (CPU, memory,
// volume...) never shift the modules next to it.
Item {
    id: m

    // Turned off on hyprcustard's Bar page: hidden, and its polling stopped.
    property bool shown: true
    property string text: ""
    property string minText: ""
    property real fontSize: Theme.fontSize
    property real padLeft: Theme.modulePad
    property real padRight: Theme.modulePad
    property real padTop: 0
    property real maxTextWidth: 0
    // Where the text sits in the width minText reserves: "right" keeps a
    // glyph at the end of the text ("53°C" and its thermometer) in place,
    // "left" one at the start. Against the icon when there is one.
    property string textAlign: icon ? "right" : "center"
    // Never wider than minText: what is longer runs on to the left, into the
    // room beside the module. For a reading that is seldom three digits, so
    // it needs no blank room kept for the third, and shifts nothing with it.
    property bool spill: false
    property bool rich: false
    // A warning (a low battery) colors the text.
    property color textColor: Theme.foreground
    property string tooltip: ""
    // A drawn icon after the text (AlertMark), in place of a font glyph.
    property Component icon: null
    property real iconGap: 5
    readonly property alias iconItem: iconBox.item
    readonly property real _iconSpace: iconBox.item
        ? iconBox.item.implicitWidth + (labelBox.width > 0 ? m.iconGap : 0) : 0
    property bool tooltipRich: false
    property int buttons: Qt.NoButton
    readonly property alias hovered: hover.hovered

    signal clicked(var mouse)
    signal doubleClicked(var mouse)
    signal scrolled(var wheel)

    visible: shown
    Layout.fillHeight: true
    implicitWidth: padLeft + labelBox.width + _iconSpace + padRight

    TextMetrics {
        id: reserve
        font: label.font
        text: m.minText
    }

    Item {
        id: labelBox
        x: m.padLeft
        anchors.verticalCenter: parent.verticalCenter
        anchors.verticalCenterOffset: m.padTop / 2
        width: {
            const least = m.minText === "" ? 0 : Math.ceil(reserve.advanceWidth);
            const w = m.spill ? least : Math.max(label.implicitWidth, least);
            return m.maxTextWidth > 0 ? Math.min(w, m.maxTextWidth) : w;
        }
        height: label.implicitHeight
        Text {
            id: label
            x: m.textAlign === "right" ? parent.width - width
             : m.textAlign === "left" ? 0 : (parent.width - width) / 2
            anchors.verticalCenter: parent.verticalCenter
            width: m.spill ? implicitWidth : Math.min(implicitWidth, parent.width)
            text: m.text
            elide: Text.ElideRight
            textFormat: m.rich ? Text.RichText : Text.PlainText
            color: m.textColor
            font.family: Theme.font
            font.pixelSize: m.fontSize
        }
    }

    Loader {
        id: iconBox
        sourceComponent: m.icon
        x: labelBox.x + labelBox.width + (labelBox.width > 0 ? m.iconGap : 0)
        anchors.verticalCenter: parent.verticalCenter
        anchors.verticalCenterOffset: m.padTop / 2
    }

    HoverHandler { id: hover }

    MouseArea {
        anchors.fill: parent
        acceptedButtons: m.buttons
        enabled: m.buttons !== Qt.NoButton
        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
        onClicked: mouse => m.clicked(mouse)
        onDoubleClicked: mouse => m.doubleClicked(mouse)
        onWheel: wheel => m.scrolled(wheel)
    }

    // For a click that opens something: see Tooltip.
    function dismissTooltip() {
        tip.dismiss();
    }

    Tooltip {
        id: tip
        target: m
        hovered: m.hovered
        text: m.tooltip
        rich: m.tooltipRich
    }
}
