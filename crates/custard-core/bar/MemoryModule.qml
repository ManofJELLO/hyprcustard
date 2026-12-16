import QtQuick

// Memory in use, every second; the tooltip gives it in GiB.
Module {
    id: mem

    property Need need: Need { stat: "memory"; on: mem.shown }

    text: Config.glyphs ? Stats.memory + "% " + String.fromCodePoint(0xf035b) : "RAM " + Stats.memory + "%"
    textAlign: "right"
    minText: Config.glyphs ? "100% " + String.fromCodePoint(0xf035b) : "RAM 100%"
    tooltip: Stats.memoryUsed.toFixed(1) + " GiB used"
}
