import QtQuick

// The machine's readings at the top of the notification panel: CPU load,
// memory, and the CPU's and GPU's temperatures, each over a meter. Which
// are there is settled when the panel opens (take), so only their numbers
// change while it is open, and they are read only then.
Item {
    id: root

    property bool live: false
    property var stats: []

    readonly property int tileHeight: Math.round(Theme.fontSize * 5.4)
    readonly property int tileGap: 18
    // Two beside each other where the longest name and reading fit.
    readonly property int columns: (root.width - root.tileGap) / 2 >= widest.advanceWidth + number.advanceWidth + 10 ? 2 : 1

    implicitHeight: Math.ceil(root.stats.length / root.columns) * root.tileHeight
    height: implicitHeight

    function take() {
        root.stats = ["cpu", "memory", "cpu_temp", "gpu_temp"].filter(s => Stats.there(s));
    }

    Need { stat: "cpu"; on: root.live }
    Need { stat: "memory"; on: root.live }
    Need { stat: "cpu_temp"; on: root.live }
    Need { stat: "gpu_temp"; on: root.live }

    TextMetrics { id: widest; font.family: Theme.font; font.pixelSize: Theme.fontSize; text: "GPU temperature" }
    TextMetrics {
        id: number
        font.family: Theme.font
        font.pixelSize: Theme.fontSize + 2
        font.bold: true
        text: "100°C"
    }

    Grid {
        id: tiles
        width: parent.width
        columns: root.columns
        columnSpacing: root.tileGap
        Repeater {
            model: root.stats
            // A reading: its name and number over a meter, and more about
            // it under.
            delegate: Item {
                id: tile
                required property string modelData
                readonly property bool high: Stats.high(tile.modelData)
                width: root.columns === 1 ? root.width : Math.floor((root.width - root.tileGap) / 2)
                height: root.tileHeight

                Text {
                    id: tileName
                    anchors { left: parent.left; top: parent.top; topMargin: 2 }
                    text: Stats.name(tile.modelData)
                    color: Theme.dim
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize
                }
                Text {
                    anchors { right: parent.right; baseline: tileName.baseline }
                    text: Stats.reading(tile.modelData)
                    color: tile.high ? Theme.red : Theme.foreground
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize + 2
                    font.bold: true
                }
                Meter {
                    id: meter
                    anchors {
                        left: parent.left
                        right: parent.right
                        top: tileName.bottom
                        topMargin: Math.round(Theme.fontSize * 0.5)
                    }
                    value: Stats.level(tile.modelData)
                    tint: tile.high ? Theme.red : Theme.aqua
                }
                Text {
                    anchors {
                        left: parent.left
                        right: parent.right
                        top: meter.bottom
                        topMargin: Math.round(Theme.fontSize * 0.3)
                    }
                    text: Stats.detail(tile.modelData)
                    elide: Text.ElideRight
                    color: Theme.dim
                    font.family: Theme.font
                    font.pixelSize: Theme.fontSize - 1
                }
            }
        }
    }
}
