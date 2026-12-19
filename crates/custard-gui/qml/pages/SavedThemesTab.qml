import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Dialogs
import dev.hyprcustard.gui

// Saved themes: the whole desktop's look under a name — windows, style,
// colors, fonts, opacity, the bar, icons, wallpaper — put on with one click,
// all of it or the parts picked, and taken off with another.
//
// What is in the Hyprland config is live at once and written on Save, as on
// the Look page. The rest is written as it goes on, as on its own pages,
// which is what the way back is for.
Item {
    id: page

    readonly property var presets: App.state.presets || []
    readonly property string presetDir: App.state.presetDir || ""

    // A file:// URL from a dialog as a plain path.
    function localPath(url) {
        var s = String(url)
        if (s.indexOf("file://") === 0)
            s = s.substring(7)
        return decodeURIComponent(s)
    }

    // The theme an export dialog was opened for.
    property var exporting: null

    // Colors applied by a version that did not keep what they were made from:
    // building them again, before a theme is saved, is how that is known.
    Component.onCompleted: {
        if (App.backend)
            App.backend.colorsBuild()
    }

    readonly property var before: App.state.beforeTheme || null

    // The parts of `theme`, or of the desktop now without one.
    function partsOf(theme) {
        const what = theme ? { name: theme.name, file: theme.file || "" } : ({})
        const parts = App.queryJson("presetParts", what)
        return Array.isArray(parts) ? parts : []
    }

    // Save the desktop under a name, with the parts picked.
    function saveAs(name, description, replace) {
        App.pickParts("Save as " + name,
                      "Everything switched on goes into the theme, as it is on the desktop now, "
                      + "unsaved changes included.",
                      "Save theme", page.partsOf(null), function (ids) {
                          App.run("preset.save", { name: name, description: description,
                                                   replace: replace, parts: ids })
                          nameEdit.text = ""
                          descEdit.text = ""
                      })
    }

    // Overwrite one of the user's themes with what is on the desktop now,
    // keeping its name, description and file. Parts it does not have start
    // switched off.
    function update(theme) {
        const had = page.partsOf(theme).map(p => p.id)
        App.pickParts("Update " + theme.name + "?",
                      "Replaces it with what is on the desktop now, unsaved changes included: the "
                      + "parts switched on, and no others. Its name and description stay.",
                      "Update", page.partsOf(null), function (ids) {
                          App.run("preset.save", { name: theme.name, file: theme.file, parts: ids })
                      })
        for (const p of page.partsOf(null))
            if (had.indexOf(p.id) < 0)
                App.partsDialog.set(p.id, false)
    }

    // Put a theme on: the parts picked, asking first if its shaders would
    // change ones the user already has different versions of.
    function apply(theme) {
        App.pickParts("Apply " + theme.name,
                      "Each part switched on takes the place of what you have. Put it back, on this "
                      + "page, undoes it all.",
                      "Apply", page.partsOf(theme), function (ids) { page.applyParts(theme, ids) })
    }

    function applyParts(theme, ids) {
        const pick = { name: theme.name, file: theme.file || "", parts: ids }
        const conflicts = ids.indexOf("shaders") >= 0 ? App.queryJson("presetConflicts", pick) : []
        if (!Array.isArray(conflicts) || conflicts.length === 0) {
            App.run("preset.apply", pick)
            return
        }
        App.choose(
            "Change your shaders?",
            theme.name + " has its own version of " + conflicts.join(", ")
            + ", and yours is different. Replace yours (it is backed up first), or keep "
            + "yours and add the theme's beside it under a new name?",
            "Replace mine", true,
            function () {
                pick.onConflict = "replace"
                App.run("preset.apply", pick)
            },
            "Keep both",
            function () {
                pick.onConflict = "keep_both"
                App.run("preset.apply", pick)
            })
    }

    FileDialog {
        id: importDialog
        title: "Import a theme"
        fileMode: FileDialog.OpenFile
        nameFilters: ["Themes (*.json)", "All files (*)"]
        onAccepted: App.run("preset.import", { path: page.localPath(importDialog.selectedFile) })
    }

    FileDialog {
        id: exportDialog
        title: "Export a theme"
        fileMode: FileDialog.SaveFile
        nameFilters: ["Themes (*.json)"]
        defaultSuffix: "json"
        onAccepted: {
            if (page.exporting)
                App.run("preset.export", {
                    name: page.exporting.name,
                    file: page.exporting.file || "",
                    to: page.localPath(exportDialog.selectedFile)
                })
        }
    }

    PageScroll {
        id: scroll
        anchors.fill: parent

        ColumnLayout {
            width: Math.min(scroll.availableWidth, Theme.contentMax)
            x: Math.round((scroll.availableWidth - width) / 2)
            spacing: Theme.pad

            Card {
                Layout.fillWidth: true
                title: "Themes"
                subtitle: "A theme is the whole desktop's look: windows, style, colors, fonts, "
                          + "opacity, the bar, icons and wallpaper. You pick what goes in, and "
                          + "what is put on. It never holds monitors, keys or commands. Themes are "
                          + "files in " + page.presetDir + "."

                SaveNote {
                    width: parent.width
                    label: "Two ways"
                    text: "The windows' part of a theme shows at once but is kept only when you "
                          + "press Save at the top. Everything else goes on, and stays, at once."
                }

                RowLayout {
                    width: parent.width
                    spacing: Theme.gap

                    LineEdit {
                        id: nameEdit
                        Layout.preferredWidth: 220
                        placeholderText: "Name for the current look"
                        onCommit: function (v) {}
                    }
                    LineEdit {
                        id: descEdit
                        Layout.fillWidth: true
                        placeholderText: "A line about it (optional)"
                        onCommit: function (v) {}
                    }
                    PillButton {
                        text: "Save as theme"
                        primary: true
                        enabled: nameEdit.text.trim() !== ""
                        tooltip: "Save the desktop as it looks now, unsaved changes included"
                        onClicked: {
                            var name = nameEdit.text.trim()
                            var taken = false
                            for (var i = 0; i < page.presets.length; ++i)
                                if (!page.presets[i].builtin && page.presets[i].name === name)
                                    taken = true
                            const save = replace => page.saveAs(name, descEdit.text, replace)
                            if (taken)
                                App.confirm("Replace " + name + "?",
                                            "There is already a theme with that name.",
                                            "Replace", true, function () { save(true) })
                            else
                                save(false)
                        }
                    }
                }

                Flow {
                    width: parent.width
                    spacing: Theme.controlGap
                    // Always here, so nothing moves when there is something
                    // to put back.
                    PillButton {
                        text: "Put it back"
                        enabled: page.before !== null
                        tooltip: page.before
                                 ? "Undo " + page.before.theme + ": everything it replaced, as it was"
                                 : "Undoes the last theme you applied"
                        onClicked: App.run("preset.undo", {})
                    }
                    PillButton {
                        text: "Import…"
                        tooltip: "Copy a theme file into your themes."
                        onClicked: importDialog.open()
                    }
                    PillButton {
                        text: "Reload"
                        tooltip: "Read the themes folder again, after editing a file by hand."
                        onClicked: App.run("preset.rescan", {})
                    }
                }
            }

            Flow {
                Layout.fillWidth: true
                spacing: Theme.cardGap

                Repeater {
                    model: page.presets

                    Rectangle {
                        id: themeCard

                        required property var modelData

                        width: 300
                        height: cardColumn.implicitHeight + Theme.pad * 2
                        radius: Theme.radius
                        color: "transparent"

                        Raised {
                            anchors.fill: parent
                            z: -1
                            radius: parent.radius
                            sunk: themeCard.modelData.active
                        }

                        Column {
                            id: cardColumn
                            anchors.fill: parent
                            anchors.margins: Theme.pad
                            spacing: Theme.gapSmall

                            ThemePreview {
                                width: parent.width
                                height: 150
                                options: themeCard.modelData.options
                            }

                            FitText {
                                width: parent.width
                                text: themeCard.modelData.name
                                color: Theme.fg
                                font.pixelSize: Theme.fontSizeLarge
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                            }
                            Flow {
                                width: parent.width
                                spacing: Theme.gapSmall
                                visible: themeCard.modelData.active || themeCard.modelData.builtin
                                         || !!themeCard.modelData.style
                                         || themeCard.modelData.hasShaders
                                         || !!themeCard.modelData.colors
                                         || !!themeCard.modelData.wallpaper

                                Badge {
                                    visible: themeCard.modelData.active
                                    text: "In use"
                                }
                                Badge {
                                    visible: themeCard.modelData.builtin
                                    text: "Built in"
                                    tint: Theme.muted
                                }
                                Badge {
                                    visible: !!themeCard.modelData.style
                                             && themeCard.modelData.style !== themeCard.modelData.name
                                    text: themeCard.modelData.style || ""
                                    tint: Theme.accentAlt
                                }
                                Badge {
                                    visible: themeCard.modelData.hasShaders
                                    text: "Shaders"
                                    tint: Theme.accentAlt
                                }
                                Badge {
                                    visible: !!themeCard.modelData.colors
                                    text: "Colors"
                                    tint: Theme.accentAlt
                                }
                                Badge {
                                    visible: !!themeCard.modelData.wallpaper
                                    text: "Wallpaper"
                                    tint: themeCard.modelData.wallpaper
                                          && themeCard.modelData.wallpaper.missing
                                          ? Theme.warn : Theme.accentAlt
                                }
                            }

                            // The theme's colors: background, then accents.
                            Row {
                                visible: !!themeCard.modelData.colors
                                spacing: 3
                                Repeater {
                                    model: themeCard.modelData.colors
                                           ? themeCard.modelData.colors.swatches : []
                                    Rectangle {
                                        required property var modelData
                                        width: 16
                                        height: 16
                                        radius: 4
                                        color: modelData
                                        border.width: 1
                                        border.color: Theme.wash(Theme.fg, 0.15)
                                    }
                                }
                            }

                            Text {
                                width: parent.width
                                visible: text !== ""
                                text: themeCard.modelData.description
                                wrapMode: Text.WordWrap
                                color: Theme.fgDim
                                font.pixelSize: Theme.fontSizeSmall
                            }
                            Text {
                                width: parent.width
                                wrapMode: Text.WordWrap
                                text: App.plural(themeCard.modelData.partCount, "part")
                                      + " · " + App.plural(themeCard.modelData.animationCount, "animation")
                                      + (themeCard.modelData.lookRuleCount > 0
                                         ? " · " + App.plural(themeCard.modelData.lookRuleCount, "look rule")
                                         : "")
                                      + (themeCard.modelData.hasShaders
                                         ? " · " + App.plural(themeCard.modelData.ruleCount, "rule")
                                           + " · " + App.plural(themeCard.modelData.layerCount, "layer")
                                           + " · " + App.plural(themeCard.modelData.shaderFiles, "shader")
                                         : "")
                                      + (themeCard.modelData.colors
                                         ? " · colors: " + themeCard.modelData.colors.name : "")
                                color: Theme.muted
                                font.pixelSize: Theme.fontSizeSmall
                            }
                            Text {
                                width: parent.width
                                visible: !!themeCard.modelData.wallpaper
                                wrapMode: Text.WrapAnywhere
                                text: !themeCard.modelData.wallpaper ? ""
                                      : "Wallpaper: " + themeCard.modelData.wallpaper.name
                                        + (themeCard.modelData.wallpaper.missing
                                           ? " — not on this machine, so it is left out" : "")
                                color: themeCard.modelData.wallpaper
                                       && themeCard.modelData.wallpaper.missing
                                       ? Theme.warn : Theme.muted
                                font.pixelSize: Theme.fontSizeSmall
                            }

                            Flow {
                                width: parent.width
                                spacing: Theme.controlGap

                                PillButton {
                                    text: "Apply…"
                                    primary: true
                                    compact: true
                                    tooltip: "Pick what of it to put on"
                                    onClicked: page.apply(themeCard.modelData)
                                }
                                PillButton {
                                    text: "Update…"
                                    compact: true
                                    visible: !themeCard.modelData.builtin
                                    tooltip: "Overwrite this theme with what is on the desktop "
                                             + "now, keeping its name."
                                    onClicked: page.update(themeCard.modelData)
                                }
                                PillButton {
                                    text: "Export…"
                                    compact: true
                                    onClicked: {
                                        page.exporting = themeCard.modelData
                                        exportDialog.open()
                                    }
                                }
                                PillButton {
                                    text: "Delete"
                                    compact: true
                                    danger: true
                                    visible: !themeCard.modelData.builtin
                                    onClicked: App.confirm(
                                        "Delete " + themeCard.modelData.name + "?",
                                        "This removes its file. The desktop keeps whatever it "
                                        + "looks like now.",
                                        "Delete", true,
                                        function () {
                                            App.run("preset.delete", {
                                                name: themeCard.modelData.name,
                                                file: themeCard.modelData.file
                                            })
                                        })
                                }
                            }
                        }
                    }
                }
            }

            Item {
                Layout.preferredHeight: Theme.pad
            }
        }
    }
}
