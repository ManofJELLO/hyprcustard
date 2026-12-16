import QtQuick

// CPU use, every second.
Module {
    id: cpu

    property Need need: Need { stat: "cpu"; on: cpu.shown }

    text: Config.glyphs ? Math.round(Stats.cpu) + "% " : "CPU " + Math.round(Stats.cpu) + "%"
    textAlign: "right"
    minText: Config.glyphs ? "99% " : "CPU 99%"
    spill: true
}
