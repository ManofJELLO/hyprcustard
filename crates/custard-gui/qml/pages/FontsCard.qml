import QtQuick
import QtQuick.Layouts
import dev.hyprcustard.gui

// The desktop's interface and monospace fonts, and what follows them. What
// is set now is read by `toolkits.refresh`, which the page this is on runs
// as it is shown.
Card {
    id: fontsCard
    readonly property var view: App.state.toolkits || ({})
    title: "Fonts"
    subtitle: "The desktop's fonts for Qt and GTK apps: set in qt6ct and qt5ct, GTK 3's and "
              + "GTK 4's settings.ini and gsettings, wherever those are. GTK apps follow at once; "
              + "Qt apps when they next start."

    readonly property var fonts: fontsCard.view.fonts || ({})
    readonly property var sizes: fontsCard.view.fontSizes || [6, 32]
    readonly property var families: Qt.fontFamilies()
    readonly property var monoFamilies: String(Backend.monoFamilies()).split("\n").filter(f => f !== "")
    // What is set now, or the font Qt started with where nothing is.
    readonly property var ui: fontsCard.fonts.interface
                              || ({ family: Backend.systemFontFamily(), size: 10 })
    readonly property var mono: fontsCard.fonts.mono || ({ family: "monospace", size: 10 })

    // The style's font: the first in both lists. Picked, it changes with
    // the style.
    readonly property string styleFont: fontsCard.view.styleFont || ""
    readonly property var byStyle: fontsCard.view.fontByStyle || []
    readonly property bool styleFontHere: fontsCard.families.indexOf(fontsCard.styleFont) >= 0
    readonly property string styleChoice: "Follow the style — " + fontsCard.styleFont
                                          + (fontsCard.styleFontHere ? "" : " (not installed)")

    // Pick from a list: the style's font, or the family at `index` after it.
    function pick(key, families, index, size) {
        const by = fontsCard.byStyle.filter(k => k !== key)
        if (index === 0)
            by.push(key)
        const changes = { byStyle: by }
        changes[key] = { family: index === 0 ? fontsCard.styleFont : families[index - 1],
                         size: size }
        fontsCard.apply(changes)
    }
    function shown(key, families, family) {
        return fontsCard.byStyle.indexOf(key) >= 0 ? 0 : families.indexOf(family) + 1
    }

    function apply(changes) {
        const next = {
            byStyle: fontsCard.byStyle,
            interface: { family: fontsCard.ui.family, size: fontsCard.ui.size },
            mono: { family: fontsCard.mono.family, size: fontsCard.mono.size },
            desktop: fontsCard.fonts.desktop === true
        }
        for (const k in changes)
            next[k] = changes[k]
        App.run("toolkits.fonts", next)
    }
    // A size typed in, if it is one; otherwise the one there was.
    function size(text, was) {
        const n = parseInt(text, 10)
        return n >= fontsCard.sizes[0] && n <= fontsCard.sizes[1] ? n : was
    }

    FieldRow {
        width: parent.width
        label: "Interface"
        hint: "Window text: menus, buttons, labels. Size in points."

        RowLayout {
            width: parent.width
            spacing: Theme.gapSmall
            Dropdown {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                model: [fontsCard.styleChoice].concat(fontsCard.families)
                currentIndex: fontsCard.shown("interface", fontsCard.families, fontsCard.ui.family)
                onActivated: function (index) {
                    fontsCard.pick("interface", fontsCard.families, index, fontsCard.ui.size)
                    // Back to what is so, should it not have taken.
                    currentIndex = Qt.binding(() => fontsCard.shown(
                        "interface", fontsCard.families, fontsCard.ui.family))
                }
            }
            LineEdit {
                Layout.preferredWidth: 56
                text: String(fontsCard.ui.size)
                onCommit: function (value) {
                    const s = fontsCard.size(value, fontsCard.ui.size)
                    if (s !== fontsCard.ui.size)
                        fontsCard.apply({ interface: { family: fontsCard.ui.family, size: s } })
                    else
                        text = String(fontsCard.ui.size)
                }
            }
        }
    }

    FieldRow {
        width: parent.width
        label: "Monospace"
        hint: "Code, terminals that follow the desktop, and fixed-width text in apps. Only "
              + "monospaced fonts are listed."

        RowLayout {
            width: parent.width
            spacing: Theme.gapSmall
            Dropdown {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                model: [fontsCard.styleChoice].concat(fontsCard.monoFamilies)
                currentIndex: fontsCard.shown("mono", fontsCard.monoFamilies, fontsCard.mono.family)
                onActivated: function (index) {
                    fontsCard.pick("mono", fontsCard.monoFamilies, index, fontsCard.mono.size)
                    // Back to what is so, should it not have taken.
                    currentIndex = Qt.binding(() => fontsCard.shown(
                        "mono", fontsCard.monoFamilies, fontsCard.mono.family))
                }
            }
            LineEdit {
                Layout.preferredWidth: 56
                text: String(fontsCard.mono.size)
                onCommit: function (value) {
                    const s = fontsCard.size(value, fontsCard.mono.size)
                    if (s !== fontsCard.mono.size)
                        fontsCard.apply({ mono: { family: fontsCard.mono.family, size: s } })
                    else
                        text = String(fontsCard.mono.size)
                }
            }
        }
    }

    Text {
        width: parent.width
        text: "Follow the style: MonaspiceAr Nerd Font in Neubrutalism, 0xProto Nerd Font in "
              + "Neumorphic and Frosted acrylic."
              + (fontsCard.styleFontHere || fontsCard.styleFont === "" ? ""
                 : " " + fontsCard.styleFont + " is not installed; on Arch it is in "
                   + fontsCard.view.stylePackage + ".")
        color: Theme.muted
        font.pixelSize: Theme.fontSizeSmall
        wrapMode: Text.WordWrap
    }

    Toggle {
        width: Math.min(implicitWidth, parent.width)
        text: "Make these the desktop's default sans-serif and monospace fonts"
        checked: fontsCard.fonts.desktop === true
        onToggled: fontsCard.apply({ desktop: checked })
    }

    Text {
        width: parent.width
        text: "Off unless you turn it on. It reaches further than Qt and GTK: terminals, "
              + "browsers and anything that asks fontconfig for a sans-serif or monospace "
              + "font. It is a marked block at the end of ~/.config/fontconfig/fonts.conf, "
              + "after any rules of your own, and turning it off takes it out again."
        color: Theme.muted
        font.pixelSize: Theme.fontSizeSmall
        wrapMode: Text.WordWrap
    }

    Text {
        width: parent.width
        topPadding: Theme.gap
        text: "Apps that follow"
        color: Theme.fg
        font.pixelSize: Theme.fontSize
        font.weight: Font.DemiBold
    }

    Repeater {
        model: (fontsCard.view.fontOwn || []).filter(f => f.installed)

        Toggle {
            required property var modelData
            width: Math.min(implicitWidth, parent.width)
            text: modelData.name + ": the interface font"
                  + (modelData.font === "" ? "" : " (keeps " + modelData.font + ")")
            checked: modelData.font === ""
            onToggled: App.run("toolkits.fontFollow", { id: modelData.id, on: checked })
        }
    }

    Repeater {
        model: (fontsCard.view.fontFollowers || []).filter(f => f.installed)

        Toggle {
            required property var modelData
            width: Math.min(implicitWidth, parent.width)
            text: modelData.id === "hyprland"
                  ? "Hyprland: its own text in the interface font (written on Save)"
                  : modelData.name + ": the monospace font, over the one its config names"
            checked: modelData.on === true
            onToggled: App.run("toolkits.fontFollow", { id: modelData.id, on: checked })
        }
    }

    Text {
        width: parent.width
        text: "A terminal loads a file of hyprcustard's last, as for the Colors page, and "
              + "Hyprland takes it in hyprcustard's block, so your own config is left as it is; "
              + "turning one off hands the font back to it. This window and the bar take a "
              + "new font when they next start."
        color: Theme.muted
        font.pixelSize: Theme.fontSizeSmall
        wrapMode: Text.WordWrap
    }
}
