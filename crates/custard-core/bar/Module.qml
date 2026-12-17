import QtQuick
import QtQuick.Layouts

// One bar section: padded text, optional colored edge, hover tooltip and
// mouse handling. `minText` reserves width so changing numbers (CPU, memory,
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
    property int edgeLeft: 0
    property int edgeRight: 0
    // The colored edges: flat bars in the style and neubrutalism; a
    // neumorphic bar has a groove pressed into it instead, a little wider,
    // its floor tinted with the edge's color.
    readonly property int grooveWidth: 6
    readonly property color grooveFill: Qt.tint(Theme.well,
        Qt.rgba(edgeColor.r, edgeColor.g, edgeColor.b, 0.3))
    readonly property int _edgeLeft: edgeLeft > 0 && Config.neumorphic ? grooveWidth : edgeLeft
    readonly property int _edgeRight: edgeRight > 0 && Config.neumorphic ? grooveWidth : edgeRight
    // A left edge opens a group: room before it, as after it (padLeft),
    // so the module before does not run up against it.
    readonly property real edgeLead: _edgeLeft > 0 ? Theme.groupPad - Theme.modulePad : 0
    // The width the right edge takes, for a module working out its room.
    readonly property int edgeRightSpace: _edgeRight
    property color edgeColor: "transparent"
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
    implicitWidth: edgeLead + _edgeLeft + padLeft + labelBox.width + _iconSpace + padRight + _edgeRight

    TextMetrics {
        id: reserve
        font: label.font
        text: m.minText
    }

    Rectangle {
        visible: m._edgeLeft > 0 && !Config.neumorphic
        anchors { left: parent.left; top: parent.top; bottom: parent.bottom }
        anchors.leftMargin: m.edgeLead
        width: m._edgeLeft
        color: m.edgeColor
    }
    Rectangle {
        visible: m._edgeRight > 0 && !Config.neumorphic
        anchors { right: parent.right; top: parent.top; bottom: parent.bottom }
        width: m._edgeRight
        color: m.edgeColor
    }
    // The grooves. Written out twice rather than as an inline component,
    // which Quickshell's reload (a running bar taking an update) refuses.
    Neu {
        visible: m._edgeLeft > 0 && Config.neumorphic
        anchors.left: parent.left
        anchors.leftMargin: m.edgeLead
        anchors.verticalCenter: parent.verticalCenter
        width: m.grooveWidth
        height: Math.round(m.height * 0.6)
        sunk: true
        radius: m.grooveWidth / 2
        depth: 2
        fill: m.grooveFill
    }
    Neu {
        visible: m._edgeRight > 0 && Config.neumorphic
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        width: m.grooveWidth
        height: Math.round(m.height * 0.6)
        sunk: true
        radius: m.grooveWidth / 2
        depth: 2
        fill: m.grooveFill
    }

    Item {
        id: labelBox
        x: m.edgeLead + m._edgeLeft + m.padLeft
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
