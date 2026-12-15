import QtQuick
import QtQuick.Layouts
import dev.hyprcustard.gui

// What the whole desktop shares: its colors, the style its shapes are drawn
// in, its fonts and its opacity. Each reaches every part that follows it;
// a part given its own, here or on its own page, is left alone.
Item {
    id: tab

    readonly property var colors: App.state.colors || ({})
    readonly property var applied: tab.colors.applied || null
    readonly property var choice: tab.colors.settings || ({})
    readonly property var follow: tab.colors.follow || ({})
    readonly property var style: App.state.style || ({})
    readonly property var parts: tab.style.parts || []

    // The fonts are read as the tab is shown.
    Component.onCompleted: if (visible) App.run("toolkits.refresh")
    onVisibleChanged: if (visible) App.run("toolkits.refresh")

    function from() {
        if (!tab.applied)
            return "No colors have been put on your apps yet."
        var source = String(tab.choice.source || "")
        var name = tab.applied.name + (tab.applied.dark ? ", dark" : ", light")
        if (source !== "wallpaper")
            return name + "."
        return name + ". " + (tab.follow.on
            ? "From the wallpaper, and they change with it."
            : "From the wallpaper; a new one changes them once you press Apply on the Colors page.")
    }

    PageScroll {
        id: scroll
        anchors.fill: parent

        ColumnLayout {
            width: Math.min(scroll.availableWidth, Theme.contentMax)
            x: Math.round((scroll.availableWidth - width) / 2)
            spacing: Theme.pad

            SaveNote {
                Layout.fillWidth: true
                label: "Two ways"
                text: "These reach every part of the desktop that follows them, at once. Title bars "
                      + "and Hyprland's own font are in your Hyprland config, so those wait for the "
                      + "Save button at the top."
            }

            Card {
                Layout.fillWidth: true
                title: "Colors"
                subtitle: tab.from()

                RowLayout {
                    width: parent.width
                    spacing: Theme.gap

                    Row {
                        spacing: 4
                        Repeater {
                            // The background, the text, then the accents.
                            model: [0, 5, 8, 9, 10, 11, 12, 13, 14]
                            Rectangle {
                                required property int modelData
                                width: 22
                                height: 22
                                radius: Theme.brutal ? 0 : 6
                                color: tab.applied ? tab.applied.base16[modelData] : Theme.well
                                border.width: 1
                                border.color: Theme.border
                            }
                        }
                    }
                    Item { Layout.fillWidth: true }
                    PillButton {
                        text: "Change colors"
                        tooltip: "Where they come from, how they are shaped, and which apps take them"
                        onClicked: App.openPage("colors")
                    }
                }
            }

            Card {
                Layout.fillWidth: true
                title: "Style"
                subtitle: "How shapes are drawn, here and in everything switched on below. "
                          + "hyprtoolkit apps in hyprcustard's look take it too."

                ButtonRow {
                    Repeater {
                        model: (tab.style.styles || []).length

                        PillButton {
                            required property int index
                            readonly property var it: (tab.style.styles || [])[index] || ({})
                            text: it.label || ""
                            checked: tab.style.now === it.id
                            onClicked: if (!checked) App.run("style.set", { style: it.id })
                        }
                    }
                }

                Repeater {
                    // A count, so a refresh changes the rows' words and not
                    // the rows.
                    model: tab.parts.length

                    RowLayout {
                        id: part
                        required property int index
                        readonly property var it: tab.parts[index] || ({})
                        width: parent.width
                        spacing: Theme.gap

                        Toggle {
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            text: (part.it.label || "") + " — " + (part.it.value || "")
                            checked: part.it.follows === true
                            onToggled: {
                                const follow = {}
                                follow[part.it.id] = checked
                                App.run("style.set", { follow: follow })
                                // Back to what is so, should it not have taken.
                                checked = Qt.binding(() => part.it.follows === true)
                            }
                        }
                        PillButton {
                            text: "Open"
                            compact: true
                            tooltip: "Its own page"
                            onClicked: App.openPage(part.it.page)
                        }
                    }
                }

                Text {
                    width: parent.width
                    text: "One switched off keeps the style it has when you pick another here. GTK apps "
                          + "take the colors, the fonts and the opacity, but their shapes are their "
                          + "theme's own."
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    wrapMode: Text.WordWrap
                }
            }

            FontsCard {
                Layout.fillWidth: true
            }

            OpacityCard {
                Layout.fillWidth: true
            }

            Item {
                Layout.preferredHeight: Theme.pad
            }
        }
    }
}
