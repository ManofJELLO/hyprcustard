import QtQuick
import dev.hyprcustard.gui

// The keys a desktop has: volume, brightness, screenshots, the default apps,
// the lock screen and the bar's panels. All are off until turned on, and each is written to
// the config as it is changed.
//
// Every row has the same height and the same columns whatever there is to
// say about it, so turning one on moves nothing.
Card {
    id: card

    readonly property var view: App.state.keys || ({})
    readonly property var groups: card.view.groups || []

    title: "Desktop keys"
    subtitle: "Volume, brightness, screenshots and recordings, your default apps, the lock screen, the bar's "
              + "panels, the window switcher and the workspace overview. Turn on the ones you want; keys you have already are left alone, and named here."

    function look() {
        if (card.visible && App.ready)
            App.run("keys.refresh", {})
    }
    onVisibleChanged: card.look()
    Component.onCompleted: card.look()

    // What there is to say about a key, in a line or two.
    function note(k) {
        if (!k)
            return ""
        if (k.needs)
            return k.needs
        // Two things on one key is the one to know about first.
        if (k.enabled && k.clash && k.clash.length > 0)
            return "This key also does: " + k.clash.join(", ")
        if (k.yours && k.yours.length > 0)
            return (k.enabled ? "You also have this on " : "You have this on ") + k.yours.join(", ")
        if (k.clash && k.clash.length > 0)
            return "You use this key for: " + k.clash.join(", ")
        return k.app ? "Opens " + k.app : ""
    }
    // Whether that is something to look at: two things on one key, or two
    // keys for one thing.
    function warns(k) {
        return !!k && !k.needs && k.enabled === true
               && ((k.clash || []).length > 0 || (k.yours || []).length > 0)
    }

    ButtonRow {
        PillButton {
            text: "Turn on the suggested keys"
            primary: true
            tooltip: "Each one that works on this machine, that no key of yours does already, "
                     + "and whose key is free"
            onClicked: App.run("keys.suggest", {})
        }
        PillButton {
            text: "Write them again"
            enabled: card.view.stale === true
            tooltip: card.view.stale === true
                     ? "What is installed has changed since these were written"
                     : "They are up to date"
            onClicked: App.run("keys.rewrite", {})
        }
    }

    Text {
        visible: !!card.view.problem
        width: parent.width
        wrapMode: Text.WordWrap
        text: "Your own keys could not be read from Hyprland, so one you have already may not be "
              + "named here. " + (card.view.problem || "")
        color: Theme.warn
        font.pixelSize: Theme.fontSizeSmall
    }

    Repeater {
        // Counts, so a change of state fills the rows in instead of making
        // them again.
        model: card.groups.length

        Column {
            id: group
            required property int index
            readonly property var it: card.groups[group.index] || ({})
            readonly property var rows: group.it.keys || []
            width: parent.width
            spacing: 6

            Text {
                topPadding: 6
                text: group.it.label || ""
                color: Theme.fg
                font.pixelSize: Theme.fontSize
                font.bold: true
            }

            Repeater {
                model: group.rows.length

                Item {
                    id: row
                    required property int index
                    readonly property var it: group.rows[row.index] || ({})
                    width: group.width
                    height: Math.max(Theme.rowHeight, Math.ceil(said.lineHeightOf * 2))

                    Toggle {
                        id: onOff
                        anchors.verticalCenter: parent.verticalCenter
                        width: 290
                        text: row.it.label || ""
                        checked: row.it.enabled === true
                        enabled: row.it.enabled === true || (!row.it.needs && !!row.it.key)
                        onToggled: {
                            App.run("keys.set", { action: row.it.action, enabled: checked })
                            // Refused: back to what it is.
                            checked = Qt.binding(function () { return row.it.enabled === true })
                        }
                    }
                    LineEdit {
                        id: combo
                        anchors { left: onOff.right; leftMargin: Theme.gap; verticalCenter: parent.verticalCenter }
                        width: Math.min(220, Math.max(120, (row.width - onOff.width) * 0.45))
                        mono: true
                        enabled: row.it.enabled === true || !row.it.needs
                        opacity: enabled ? 1 : 0.5
                        text: row.it.key || ""
                        placeholderText: row.it.suggested || "SUPER + …"
                        onCommit: function (v) {
                            if (v.trim() !== (row.it.key || ""))
                                App.run("keys.set", { action: row.it.action, key: v.trim() })
                        }
                    }
                    Text {
                        id: said
                        readonly property real lineHeightOf: metrics.height
                        anchors {
                            left: combo.right
                            leftMargin: Theme.gap
                            right: parent.right
                            verticalCenter: parent.verticalCenter
                        }
                        text: card.note(row.it)
                        textFormat: Text.PlainText
                        wrapMode: Text.WordWrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                        color: card.warns(row.it) ? Theme.warn : Theme.muted
                        font.pixelSize: Theme.fontSizeSmall
                        FontMetrics { id: metrics; font: said.font }
                    }
                }
            }
        }
    }

    FieldRow {
        width: parent.width
        label: "Screenshots folder"
        hint: "It is made when the first one is taken. Each is copied too, ready to paste."
        LineEdit {
            width: Math.min(360, parent.width)
            mono: true
            text: card.view.shots || ""
            placeholderText: card.view.shotsDefault || ""
            onCommit: function (v) {
                if (v.trim() !== (card.view.shots || ""))
                    App.run("keys.shots", { folder: v.trim() })
            }
        }
    }

    FieldRow {
        width: parent.width
        label: "Recordings folder"
        hint: card.view.recorder === false
              ? "Recording takes wf-recorder, which is not installed (the wf-recorder package)."
              : "The bar records with wf-recorder, and shows a red dot while it does: click it, or "
                + "press the key again, to stop."
        LineEdit {
            width: Math.min(360, parent.width)
            mono: true
            text: card.view.recordings || ""
            placeholderText: card.view.recordingsDefault || ""
            onCommit: function (v) {
                if (v.trim() !== (card.view.recordings || ""))
                    App.run("bar.set", { recordings: v.trim() })
            }
        }
    }
    FieldRow {
        width: parent.width
        label: "Recordings"
        Toggle {
            height: Theme.rowHeight
            text: "With the sound the computer plays"
            checked: card.view.recordAudio === true
            onToggled: App.run("bar.set", { record_audio: checked })
        }
    }

    Text {
        width: parent.width
        wrapMode: Text.WordWrap
        text: (card.view.block ? "They are in a block of their own at line " + card.view.block.line
                                 + " of your config. " : "")
              + "Keys are written as Hyprland names them: SUPER + SHIFT + S, Print, "
              + "XF86AudioPlay. The bar's notification panel lists every hotkey you have."
        color: Theme.muted
        font.pixelSize: Theme.fontSizeSmall
    }
}
