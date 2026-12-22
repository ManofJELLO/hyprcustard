import QtQuick

// A red dot and how long it has been recording, while it records; a click
// stops it. Not one of the modules to choose: a recording never runs unseen.
Module {
    id: mark

    visible: Recorder.active
    textColor: Theme.red
    property int seconds: 0
    text: "● " + Math.floor(mark.seconds / 60) + ":" + String(mark.seconds % 60).padStart(2, "0")
    tooltip: (Recorder.stopping ? "Finishing " : "Recording to ") + Recorder.home(Recorder.file)
             + (Recorder.stopping ? "" : "\nClick to stop")

    Timer {
        interval: 1000
        repeat: true
        triggeredOnStart: true
        running: Recorder.active
        onTriggered: mark.seconds = Math.round((new Date() - Recorder.started) / 1000)
    }

    buttons: Qt.LeftButton
    onClicked: Recorder.stop()
}
