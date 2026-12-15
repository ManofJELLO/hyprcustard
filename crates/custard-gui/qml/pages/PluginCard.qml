import QtQuick
import QtQuick.Layouts
import dev.hyprcustard.gui

// One plugin hyprpm manages: what state it is in, and what can be done
// about it alone. What works on all of them is the Plugins page's.
Card {
    id: card

    // What `hyprpm list` last said.
    property var pluginStatus: ({ installed: false, plugins: [] })
    property string pluginName: ""
    property string repoUrl: ""
    // The repository the plugin comes in, when it holds others too. Added
    // before the plugin was in it, hyprpm has not built the plugin yet, and
    // Update does.
    property string repoName: ""
    // Whether Remove is offered. hyprpm removes a whole repository, and
    // CustardBars shares its with the shader plugin.
    property bool canRemove: true
    property string removeNote: ""
    // Whether the running compositor has it loaded.
    property bool loadedNow: false
    // Said under the buttons, when there is more to say.
    property string note: ""

    readonly property bool hyprpmPresent: card.pluginStatus.installed === true

    // This plugin, among everything hyprpm has: by its own name, else by
    // its repository's, which can hold several.
    readonly property var entry: {
        const list = card.pluginStatus.plugins || []
        for (let i = 0; i < list.length; ++i)
            if (list[i].name === card.pluginName)
                return list[i]
        if (card.repoName !== "")
            return null
        for (let j = 0; j < list.length; ++j)
            if (list[j].repository === card.pluginName)
                return list[j]
        return null
    }
    readonly property bool repoInstalled: {
        if (card.repoName === "")
            return false
        const list = card.pluginStatus.plugins || []
        for (let i = 0; i < list.length; ++i)
            if (list[i].repository === card.repoName)
                return true
        return false
    }
    readonly property bool installed: card.entry !== null
    readonly property bool pluginEnabled: card.entry !== null && card.entry.enabled === true
    readonly property bool free: card.hyprpmPresent && !App.hyprpmBusy
    readonly property bool installable: !card.installed && !card.repoInstalled && card.repoUrl !== ""

    title: card.pluginName

    Flow {
        width: parent.width
        spacing: Theme.gapSmall

        Badge {
            text: card.installed ? "installed" : "not installed"
            tint: card.installed ? Theme.ok : Theme.muted
        }
        Badge {
            visible: card.installed
            text: card.pluginEnabled ? "enabled" : "disabled"
            tint: card.pluginEnabled ? Theme.ok : Theme.warn
        }
        Badge {
            visible: App.hyprlandRunning
            text: card.loadedNow ? "loaded" : "not loaded"
            tint: card.loadedNow ? Theme.ok : card.installed ? Theme.warn : Theme.muted
        }
    }

    Text {
        width: parent.width
        visible: card.entry !== null && card.entry.author !== ""
        text: "From " + (card.entry ? card.entry.repository : "")
              + " by " + (card.entry ? card.entry.author : "")
        color: Theme.muted
        font.pixelSize: Theme.fontSizeSmall
    }

    // Every button keeps its place: one that does not apply now is disabled
    // rather than hidden, so none slides under the pointer when a job ends.
    ButtonRow {
        PillButton {
            text: "Install"
            primary: card.installable
            enabled: card.free && card.installable
            tooltip: "hyprpm add " + card.repoUrl
            onClicked: App.hyprpm("add", card.repoUrl)
        }
        PillButton {
            text: "Install in a terminal"
            enabled: card.free && card.installable
            tooltip: "Runs hyprpm add in a terminal window instead, where sudo asks for the "
                     + "password the way it always has"
            onClicked: App.hyprpmInTerminal("add", card.repoUrl)
        }
        PillButton {
            labels: ["Enable", "Disable"]
            text: card.pluginEnabled ? "Disable" : "Enable"
            primary: card.installed && !card.pluginEnabled
            enabled: card.free && card.installed
            tooltip: (card.pluginEnabled ? "hyprpm disable " : "hyprpm enable ") + card.pluginName
            onClicked: App.hyprpm(card.pluginEnabled ? "disable" : "enable", card.pluginName)
        }
        // Kept apart from the others, so it is not hit by mistake.
        Item { visible: card.canRemove; width: Theme.gap * 2; height: 1 }
        PillButton {
            text: "Remove"
            danger: true
            visible: card.canRemove
            enabled: card.free && card.installed
            onClicked: App.confirm(
                "Remove " + card.pluginName + "?",
                "hyprpm will uninstall the plugin, and any other that comes in its repository. "
                + "Your rules, shaders and config are not touched, and it can be installed again "
                + "from here.",
                "Remove", true,
                function () {
                    App.hyprpm("remove", card.pluginName)
                })
        }
    }

    Text {
        width: parent.width
        visible: card.repoInstalled && !card.installed
        text: card.repoName + " is installed, but from before it held " + card.pluginName
              + ". Update all fetches it and builds " + card.pluginName + "; then Enable it."
        color: Theme.warn
        font.pixelSize: Theme.fontSizeSmall
        wrapMode: Text.WordWrap
    }

    Text {
        width: parent.width
        visible: card.note !== ""
        text: card.note
        color: Theme.fgDim
        font.pixelSize: Theme.fontSizeSmall
        wrapMode: Text.WordWrap
    }

    Text {
        width: parent.width
        visible: card.installed && !card.canRemove && card.removeNote !== ""
        text: card.removeNote
        color: Theme.muted
        font.pixelSize: Theme.fontSizeSmall
        wrapMode: Text.WordWrap
    }
}
