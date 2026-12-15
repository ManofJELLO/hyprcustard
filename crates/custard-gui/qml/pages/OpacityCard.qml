import QtQuick
import dev.hyprcustard.gui

// One opacity for every see-through background, and who keeps their own.
Card {
    id: card

    readonly property var shared: App.state.opacity || ({})

    title: "Opacity"
    subtitle: "Keeps every see-through background at one opacity: change any of "
              + "them, here or on its own page, and the rest follow. Hyprland's "
              + "window opacity, which fades a window's text too, stays on the Look "
              + "page."
    spacing: Theme.gap

    Toggle {
        width: Math.min(implicitWidth, parent.width)
        text: "Keep them in step"
        checked: card.shared.sync === true
        onToggled: App.run("opacity.set", { sync: checked })
    }

    Toggle {
        width: Math.min(implicitWidth, parent.width)
        visible: card.shared.sync === true
        text: "Follow the style — " + Math.round((card.shared.styleValue || 1) * 100)
              + "% in this one"
        checked: card.shared.byStyle === true
        onToggled: {
            App.run("opacity.set", { byStyle: checked })
            checked = Qt.binding(() => card.shared.byStyle === true)
        }
    }

    Text {
        width: parent.width
        visible: card.shared.sync === true
        text: "65% in Frosted acrylic, 100% in Neumorphic and Neubrutalism. Set one of your "
              + "own, here or on another page, and it stays through a change of style."
        wrapMode: Text.WordWrap
        color: Theme.muted
        font.pixelSize: Theme.fontSizeSmall
    }

    LabeledSlider {
        width: parent.width
        visible: card.shared.sync === true
        label: "Opacity"
        from: 0.3
        to: 1
        stepSize: 0.05
        value: card.shared.value || 1
        onSettled: function (v) { App.run("opacity.set", { value: Math.round(v * 100) / 100 }) }
    }

    Text {
        width: parent.width
        text: card.shared.sync
              ? "Each one switched off keeps its own opacity:"
              : "Switched on, these take one opacity; any you switch off below keep "
                + "their own."
        wrapMode: Text.WordWrap
        color: Theme.fgDim
        font.pixelSize: Theme.fontSize
    }

    Repeater {
        model: card.shared.members || []

        Toggle {
            id: member
            required property var modelData
            width: Math.min(implicitWidth, parent.width)
            text: member.modelData.label + " — "
                  + (member.modelData.value === null || member.modelData.value === undefined
                     ? "its own config's"
                     : Math.round(member.modelData.value * 100) + "%")
            checked: member.modelData.follows === true
            onToggled: {
                const follow = {}
                follow[member.modelData.id] = member.checked
                App.run("opacity.set", { follow: follow })
            }
        }
    }
}
