import QtQuick

// A temperature in °C, from the sensor temps.sh finds (TempReader). With no
// sensor it hides itself, once, at start. A GPU that is asleep shows "off"
// and is not woken to be read.
Module {
    id: t

    // "cpu" or "gpu".
    required property string kind
    property int glyph: 0

    readonly property string name: kind === "gpu" ? "GPU" : "CPU"
    readonly property TempReader reader: kind === "gpu" ? Stats.gpuTemp : Stats.cpuTemp
    property Need need: Need { stat: t.kind + "_temp"; on: t.shown }

    visible: shown && reader.there
    text: Config.glyphs ? reader.reading + " " + String.fromCodePoint(glyph) : name + " " + reader.reading
    textAlign: "right"
    minText: Config.glyphs ? "99°C " + String.fromCodePoint(glyph) : name + " 99°C"
    spill: true
    tooltip: name + " temperature" + (reader.sensor !== "" ? " (" + reader.sensor + ")" : "")
             + (reader.asleep ? "\nThe GPU is asleep, and is left so." : "")
}
