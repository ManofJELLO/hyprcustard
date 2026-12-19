import QtQuick
import dev.hyprcustard.gui

// A color swatch that can be clicked. Transparency shows against a checker,
// so a half-transparent border color looks half-transparent here too.
Rectangle {
    id: swatch

    // `#aarrggbb`, as the backend hands colors out.
    property string value: "#ff000000"
    property string tooltip: ""
    signal clicked()

    implicitWidth: 34
    implicitHeight: 26
    radius: Theme.radiusSmall
    color: "transparent"
    border.width: 1
    border.color: hover.hovered ? Theme.wash(Theme.fg, 0.45) : Theme.border
    clip: true

    Image {
        anchors.fill: parent
        anchors.margins: 1
        visible: fill.color.a < 1
        source: "qrc:/qt/qml/dev/hyprcustard/gui/icons/checker.png"
        fillMode: Image.Tile
        horizontalAlignment: Image.AlignLeft
        verticalAlignment: Image.AlignTop
        smooth: false
    }

    Rectangle {
        id: fill
        anchors.fill: parent
        anchors.margins: 1
        radius: swatch.radius - 1
        color: swatch.value
    }

    HoverHandler {
        id: hover
        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        onTapped: swatch.clicked()
    }
    Tip {
        visible: hover.hovered && swatch.tooltip !== ""
        text: swatch.tooltip
    }
}
