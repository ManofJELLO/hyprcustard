import QtQuick
import dev.hyprcustard.gui

// Above the pages when the app has no Lua config to write into: Hyprland
// older than 0.57, a hyprland.conf not rewritten in Lua yet, nothing at
// all, or a config it cannot write (in the Nix store, or read-only). The app then saves nothing into the Hyprland config (a file with only
// its own settings would leave Hyprland without the user's keybinds), and
// this says why.
//
// Once shown, it stays until the user closes it: it going away by itself,
// say when the config turns up, would move the page under the pointer. It
// says so instead and offers Close.
Card {
    id: note

    readonly property var setup: App.state.setup || ({ state: "ready" })
    readonly property bool ready: note.setup.state === "ready"
    // Latched: shown from the first state that needed it until closed.
    property bool shown: false

    function latch() {
        if (!note.ready)
            note.shown = true
    }
    onReadyChanged: note.latch()
    Component.onCompleted: note.latch()

    visible: note.shown
    // Never shorter than it has been, so a shorter text does not pull the
    // page up under the pointer either.
    property real tallest: 0
    onImplicitHeightChanged: note.tallest = Math.max(note.tallest, note.implicitHeight)
    height: Math.max(note.implicitHeight, note.tallest)
    title: note.ready ? "Found your Lua config"
         : note.setup.state === "old" ? "This Hyprland reads hyprland.conf"
         : note.setup.state === "conf" ? "Your config is still hyprland.conf"
         : note.setup.state === "readonly" ? (note.setup.nix ? "Your config is managed by Nix"
                                                             : "Your config is read-only")
         : "No Hyprland config yet"

    Text {
        width: parent.width
        wrapMode: Text.WordWrap
        color: Theme.fg
        font.pixelSize: Theme.fontSizeSmall
        text: {
            const path = note.setup.path || "~/.config/hypr/hyprland.lua"
            switch (note.setup.state) {
            case "ready":
                return path + " is there now, so Save works. You can close this."
            case "old":
                return "The Hyprland running is " + (note.setup.version || "older than 0.57")
                    + ". This app writes Hyprland's Lua config, which only 0.57 and newer read, "
                    + "so nothing is saved into your Hyprland config here until you update "
                    + "Hyprland and move your config to Lua. Your hyprland.conf is not touched."
            case "conf":
                return "Hyprland 0.57 and newer read only " + path + ", which is not there yet: "
                    + "your config is the older hyprland.conf, which they cannot read. Rewrite it "
                    + "in Lua (the Hyprland wiki, wiki.hypr.land, shows how) and this app can add "
                    + "to it. Until then nothing is saved into your Hyprland config, as a file with "
                    + "only this app's settings in it would leave Hyprland without your keybinds."
            case "readonly":
                return (note.setup.nix
                        ? path + " is managed by Nix (Home Manager or NixOS): it is in the "
                          + "read-only Nix store, so this app saves nothing into it."
                        : path + " is read-only, or its folder is, so this app saves nothing "
                          + "into it.")
                    + " Changes still show on the desktop as you make them, until Hyprland "
                    + "reloads. To keep one, " + (note.setup.nix
                        ? "set it in your Nix configuration."
                        : "make the file writable and save again.")
            default:
                return "There is no " + path + ", so there is nothing to add this app's settings "
                    + "to. Nothing is saved into your Hyprland config until there is one: a file "
                    + "with only this app's settings in it would leave Hyprland without keybinds."
            }
        }
    }

    ButtonRow {
        spacing: Theme.gap
        PillButton {
            visible: !note.ready && note.setup.example === true
            text: "Start from Hyprland's example config"
            tooltip: "Copies Hyprland's own example, with its keybinds, to "
                + (note.setup.path || "hyprland.lua") + ". Hyprland reads it on its next reload. "
                + "A hyprland.conf is left as it is."
            onClicked: App.run("setup.startFromExample")
        }
        PillButton {
            visible: note.ready
            primary: true
            text: "Close"
            onClicked: note.shown = false
        }
    }
}
