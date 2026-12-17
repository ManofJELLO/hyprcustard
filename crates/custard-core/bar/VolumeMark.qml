import QtQuick

// The volume, as the drawing the Bar page picks: the shouting tiger
// (TigerMark) or the boom box (BoomMark), each in color or in black and
// white. Both take the same room.
Item {
    id: mark

    // 0 to 1.
    property real level: 0
    property bool muted: false
    property int size: 20

    readonly property bool boom: Config.volumeMark.startsWith("boombox")
    readonly property bool mono: Config.volumeMark.endsWith("mono")

    implicitWidth: Math.ceil(52 * mark.size / 40)
    implicitHeight: mark.size

    TigerMark {
        visible: !mark.boom
        size: mark.size
        mono: mark.mono
        muted: mark.muted
        waves: mark.level <= 0 ? 0 : Math.min(3, Math.ceil(mark.level * 100 / 34))
    }
    BoomMark {
        visible: mark.boom
        size: mark.size
        mono: mark.mono
        muted: mark.muted
        level: mark.level
    }
}
