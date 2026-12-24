import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import dev.hyprcustard.gui

// GTK 3 and Kvantum themes, and Custard, hyprcustard's own Qt style, each
// shown first as a preview drawn by the toolkit itself, offscreen, then set
// with one button. Only what is installed gets a card.
Item {
    id: page

    readonly property var view: App.state.toolkits || ({})
    readonly property var found: App.state.toolkitsFound || ({})
    readonly property var gtk: page.view.gtk || ({ themes: [], pins: [] })
    readonly property var qt: page.view.qt || ({ themes: [], styles: [] })
    readonly property var custard: page.view.custard || ({ swatches: [] })
    readonly property var custardGtk: page.view.custardGtk || ({})
    readonly property var adwaita: page.view.adwaita || ({})
    readonly property var custardLook: page.custard.look || ({ look: "neumorphic", opacity: 70, skip: [] })

    // The theme on show in each preview: picked by a click, the one in use
    // until then.
    property string gtkPick: ""
    property string qtPick: ""
    // Recolor the Kvantum theme with the scheme: what is in use now, until
    // the switch is moved.
    property var recolorChoice: null
    readonly property bool recolor: page.qt.scheme ? (page.recolorChoice === null
                                                      ? page.qt.recolored === true
                                                      : page.recolorChoice)
                                                   : false

    // The Kvantum theme in use, by the name the list has: a recolored copy
    // counts as the theme it was made from.
    readonly property string qtNow: page.qt.recolored ? (page.qt.base || "") : (page.qt.now || "")
    // Only while Qt apps draw with Kvantum: with Custard the style, Kvantum's
    // own theme can be used again, which is the way back to Kvantum.
    readonly property bool qtInUse: page.qt.usesKvantum === true
                                    && page.qtPick !== "" && page.qtPick === page.qtNow
                                    && page.recolor === (page.qt.recolored === true)

    // The last request for each preview, and what came back for it.
    property string gtkRequest: ""
    property string qtRequest: ""
    property var gtkShown: ({ path: "", error: "", busy: false })
    property var qtShown: ({ path: "", error: "", busy: false })
    property string custardRequest: ""
    property var custardShown: ({ path: "", error: "", busy: false })
    // What Custard's preview was last drawn for: its palette, and whether
    // it is in use. A new scheme from the Colors page draws it again.
    property string custardFor: ""
    // Custard for GTK's, drawn again when the app's look changes.
    property string custardGtkRequest: ""
    property var custardGtkShown: ({ path: "", error: "", busy: false })
    property string custardGtkFor: ""
    readonly property string custardGtkKey: JSON.stringify([
        page.custardGtk.style || "", page.custardGtk.theme || "", String(Theme.bg), String(Theme.accent),
        (App.state.settings || {}).acrylic_opacity || 0, Theme.windowOpacity])
    onCustardGtkKeyChanged: page.showCurrent()

    // Set once the Connections below are listening: a preview drawn before is
    // answered at once, and one asked for while the page is being built would
    // be waited for forever.
    property bool built: false
    Component.onCompleted: {
        App.run("toolkits.refresh")
        page.built = true
        page.showCurrent()
    }
    onVisibleChanged: if (visible) App.run("toolkits.refresh")

    // Once the lists are in, show what is in use.
    onViewChanged: page.showCurrent()
    function showCurrent() {
        if (!page.built || !page.view.scanned)
            return
        if (page.gtkPick === "" && page.found.gtk && page.gtk.now)
            page.previewGtk(page.gtk.now)
        if (page.qtPick === "" && page.found.kvantum && page.qtNow !== "")
            page.previewQt(page.qtNow)
        if (page.found.gtk && page.custardGtk.base && page.custardGtkKey !== page.custardGtkFor) {
            page.custardGtkFor = page.custardGtkKey
            page.custardGtkRequest = JSON.stringify({ kind: "custardGtk", at: page.custardGtkFor })
            page.custardGtkShown = { path: page.custardGtkShown.path, error: "", busy: true }
            App.backend.toolkitPreview(page.custardGtkRequest)
        }
        var key = JSON.stringify([page.custard.palette || "", page.custard.swatches || []])
        if (page.found.custard && key !== page.custardFor) {
            page.custardFor = key
            page.previewCustard()
        }
    }

    function previewCustard() {
        page.custardRequest = JSON.stringify({ kind: "custard", at: page.custardFor })
        page.custardShown = { path: page.custardShown.path, error: "", busy: true }
        App.backend.toolkitPreview(page.custardRequest)
    }

    function previewGtk(id) {
        page.gtkPick = id
        page.gtkRequest = JSON.stringify({ kind: "gtk", theme: id })
        page.gtkShown = { path: page.gtkShown.path, error: "", busy: true }
        App.backend.toolkitPreview(page.gtkRequest)
    }

    function previewQt(id) {
        page.qtPick = id
        page.qtRequest = JSON.stringify({ kind: "qt", theme: id, recolor: page.recolor })
        page.qtShown = { path: page.qtShown.path, error: "", busy: true }
        App.backend.toolkitPreview(page.qtRequest)
    }

    function find(list, id) {
        for (var i = 0; i < (list || []).length; ++i)
            if (list[i].id === id)
                return list[i]
        return null
    }

    Connections {
        target: App.backend

        // Only the newest request for each counts; an older one finishing
        // late must not replace it.
        function onToolkitPreviewReady(request, path, error) {
            if (request === page.gtkRequest)
                page.gtkShown = { path: path, error: error, busy: false }
            else if (request === page.qtRequest)
                page.qtShown = { path: path, error: error, busy: false }
            else if (request === page.custardRequest)
                page.custardShown = { path: path, error: error, busy: false }
            else if (request === page.custardGtkRequest)
                page.custardGtkShown = { path: path, error: error, busy: false }
        }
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
                label: "Saves at once"
                text: "Clicking a theme only previews it. Use it, and it is written to your apps' "
                      + "settings at once. The Save button at the top is only for the Hyprland pages."
            }

            EmptyState {
                Layout.fillWidth: true
                visible: !page.found.any
                title: "Nothing to theme here"
                body: "This page shows when GTK 3 (the gtk3 package), libadwaita, Kvantum (the kvantum package) "
                      + "or hyprcustard's own Qt style, Custard, is installed."
            }

            // ---------------------------------------------------------------
            // GTK: Custard
            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                visible: page.found.gtk === true
                title: "GTK apps: Custard"
                subtitle: "hyprcustard's own GTK 3 and GTK 4 theme, in this app's look: its theme, its "
                          + "style and its colors, which it follows from then on. Built on adw-gtk3. GTK "
                          + "apps read it as they start."

                Text {
                    width: parent.width
                    visible: page.view.scanned === true && page.custardGtk.base === false
                    text: "Custard for GTK is built on the adw-gtk3 theme, which is not installed. On "
                          + "Arch it is the adw-gtk-theme package."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSize
                    wrapMode: Text.WordWrap
                }

                PreviewRow {
                    width: parent.width
                    visible: page.custardGtk.base === true
                    shown: page.custardGtkShown
                    theme: ({ id: "Custard", name: "Custard",
                              swatches: [String(Theme.bg), String(Theme.fg), String(Theme.surface),
                                         String(Theme.accent)] })
                    inUse: page.custardGtk.inUse === true
                    notes: {
                        var out = ["In " + (page.custardGtk.theme || "this app's theme") + ", "
                                   + (page.custardGtk.style || "Neumorphic") + "."]
                        if (page.custardGtk.style === "Frosted acrylic")
                            out.push("GTK windows are see-through, as this one is, and Hyprland blurs "
                                     + "what is behind them when its blur is on.")
                        if (page.custardGtk.style === "Neubrutalism")
                            out.push("GTK 4 buttons lift under the pointer; GTK 3 cannot move them.")
                        return out
                    }
                    onUse: App.run("toolkits.useCustardGtk")
                }
            }

            // ---------------------------------------------------------------
            // GTK: Custard for libadwaita
            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                visible: page.found.adwaita === true
                title: "libadwaita apps: Custard"
                subtitle: "Most newer GNOME apps are built on libadwaita, which takes no theme, only "
                          + "colors. This gives them this app's shapes too, through GTK 4's own "
                          + "gtk.css, and follows this app's look from then on."

                RowLayout {
                    width: parent.width
                    spacing: Theme.gap

                    Toggle {
                        id: adwaitaToggle
                        enabled: page.view.scanned === true
                        checked: page.adwaita.on === true
                        onToggled: {
                            App.run("toolkits.adwaita", { on: checked })
                            // What was done, not what was clicked.
                            checked = Qt.binding(function () { return page.adwaita.on === true })
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Give libadwaita apps this app's look. Other GTK 4 apps load the same file, "
                              + "so they take it too."
                        color: Theme.fgDim
                        font.pixelSize: Theme.fontSize
                        wrapMode: Text.WordWrap
                    }
                }

                Text {
                    width: parent.width
                    text: "libadwaita does not support being restyled, so an app may have a part that "
                          + "looks out of place, and an update of libadwaita may bring more. Turn this "
                          + "off and its own shapes are back the next time an app starts."
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSizeSmall
                    wrapMode: Text.WordWrap
                }
            }

            // ---------------------------------------------------------------
            // GTK
            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                visible: page.found.gtk === true
                title: "GTK 3 apps"
                subtitle: "Set in gsettings and GTK's settings.ini. GTK 4 apps built on libadwaita "
                          + "take no theme; they have a card of their own."

                Text {
                    width: parent.width
                    text: "Now: " + (page.gtk.now || "Adwaita")
                          + (page.gtk.preferDark ? ", its dark version where it has one" : "")
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                    wrapMode: Text.WordWrap
                }

                Column {
                    width: parent.width
                    visible: (page.gtk.pins || []).length > 0
                    spacing: Theme.gapSmall

                    Text {
                        width: parent.width
                        text: "Your Hyprland config sets the GTK theme with gsettings each time "
                              + "Hyprland starts or reloads, so a theme used here goes back to its "
                              + "value then. Take it out and the line is commented out with a note."
                        color: Theme.warn
                        font.pixelSize: Theme.fontSize
                        wrapMode: Text.WordWrap
                    }
                    Repeater {
                        model: page.gtk.pins || []

                        Text {
                            required property var modelData
                            width: parent.width
                            text: modelData.place + ":  gtk-theme = " + modelData.value
                            color: Theme.fgDim
                            font.family: Theme.monoFamily
                            font.pixelSize: Theme.fontSizeSmall
                            elide: Text.ElideMiddle
                        }
                    }
                    PillButton {
                        text: "Take it out"
                        primary: true
                        onClicked: App.run("toolkits.takePins", { theme: page.gtk.now })
                    }
                }

                PreviewRow {
                    width: parent.width
                    shown: page.gtkShown
                    theme: page.find(page.gtk.themes, page.gtkPick)
                    inUse: page.gtkPick !== "" && page.gtkPick === page.gtk.now
                    notes: {
                        var t = page.find(page.gtk.themes, page.gtkPick)
                        if (!t)
                            return []
                        var out = []
                        if (t.calls_itself)
                            out.push("Calls itself " + t.calls_itself + ".")
                        if (t.dark_version)
                            out.push(page.gtk.preferDark ? "Shown in its dark version, as you prefer dark."
                                                         : "Has a dark version too.")
                        if (t.follows)
                            out.push("Draws with GTK's color names, so your color scheme reaches GTK 3 apps under it.")
                        else if (page.gtk.colorsOn)
                            out.push("Has colors of its own: GTK 3 apps keep them whatever your color "
                                     + "scheme is. libadwaita apps still follow the scheme.")
                        if (t.gtk4)
                            out.push("Has GTK 4 files, which this page does not set up.")
                        return out
                    }
                    onUse: App.run("toolkits.useGtk", { theme: page.gtkPick })
                }

                EmptyState {
                    width: parent.width
                    visible: page.view.scanned && (page.gtk.themes || []).length === 0
                    title: "No GTK 3 themes found"
                    body: "GTK themes are installed in ~/.local/share/themes, ~/.themes or /usr/share/themes."
                }

                ThemeTiles {
                    width: parent.width
                    themes: page.gtk.themes || []
                    current: page.gtk.now || ""
                    picked: page.gtkPick
                    onPick: function (id) { page.previewGtk(id) }
                }
            }

            // ---------------------------------------------------------------
            // Qt: Custard
            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                visible: page.found.custard === true
                title: "Qt apps: Custard"
                subtitle: "hyprcustard's own Qt style, in this app's Neumorphic, Frosted acrylic or Neubrutalism look, "
                          + "drawn in your color scheme. Made the style in qt6ct. Qt 6 apps only; "
                          + "Qt apps that are open keep their look until they restart."

                Text {
                    width: parent.width
                    visible: page.view.scanned === true && page.custard.inUse === false
                             && (!!page.qt.styleOverride || (page.qt.platform !== "qt6ct"
                                                              && page.qt.platform !== "qt5ct"))
                    text: page.qt.styleOverride
                          ? "QT_STYLE_OVERRIDE is set to " + page.qt.styleOverride + ", which Qt follows "
                            + "over qt6ct, so Qt apps do not draw with Custard. The Colors page can take it out."
                          : "Qt apps are not reading qt6ct's settings (QT_QPA_PLATFORMTHEME is "
                            + (page.qt.platform ? page.qt.platform : "not set") + "), so they will not "
                            + "draw with Custard until it is set to qt6ct in your Hyprland environment."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSize
                    wrapMode: Text.WordWrap
                }

                PreviewRow {
                    width: parent.width
                    shown: page.custardShown
                    theme: ({ id: "Custard", name: "Custard", swatches: page.custard.swatches || [] })
                    inUse: page.custard.inUse === true
                    notes: {
                        if (!page.custard.palette)
                            return ["In Qt's default colors: no color scheme has been applied on the "
                                    + "Colors page yet."]
                        if (!page.custard.ours)
                            return ["In qt6ct's color scheme, " + page.custard.palette + ". The Colors "
                                    + "page's Qt 6 row puts your scheme there instead."]
                        return ["In your color scheme, from " + page.custard.palette + "."]
                    }
                    onUse: App.run("toolkits.useCustard")
                }

                FieldRow {
                    width: parent.width
                    label: "Look"
                    hint: "Neumorphic raises and presses shapes out of the window. Frosted acrylic makes "
                          + "Qt windows see-through, blurred by Hyprland, with frosted cards floating over "
                          + "them, as this app's own Frosted acrylic style. Neubrutalism draws square shapes "
                          + "with black outlines, hard shadows and the accent at full strength. Qt apps take "
                          + "a change when they next start."

                    Dropdown {
                        // In the order of toolkit_themes::CUSTARD_LOOKS.
                        readonly property var looks: ["neumorphic", "acrylic", "neubrutalism"]
                        width: parent.width
                        model: ["Neumorphic", "Frosted acrylic", "Neubrutalism"]
                        currentIndex: Math.max(0, looks.indexOf(page.custardLook.look || "neumorphic"))
                        onActivated: function (index) {
                            App.run("toolkits.custardLook", { look: looks[index] })
                        }
                    }
                }

                LabeledSlider {
                    width: parent.width
                    visible: page.custardLook.look === "acrylic"
                    label: "Window opacity (%): lower shows more of the desktop"
                    from: 30
                    to: 95
                    stepSize: 1
                    integer: true
                    value: page.custardLook.opacity || 70
                    markValue: 70
                    onSettled: function (v) { App.run("toolkits.custardLook", { opacity: Math.round(v) }) }
                }
                OpacityNote {
                    width: parent.width
                    visible: page.custardLook.look === "acrylic" && follows
                    member: "qt"
                }

                FieldRow {
                    width: parent.width
                    visible: page.custardLook.look === "acrylic"
                    label: "Keep solid"
                    hint: "Apps that stay opaque, by app or program name, separated by commas. Video "
                          + "players and painting apps (VLC, SMPlayer, OBS, Krita, Kdenlive, Shotcut) "
                          + "already do. Needs Hyprland's blur on; apps running through XWayland stay solid."

                    LineEdit {
                        width: parent.width
                        text: (page.custardLook.skip || []).join(", ")
                        placeholderText: "for example: octopi, qbittorrent"
                        onCommit: function (value) {
                            if (value !== (page.custardLook.skip || []).join(", "))
                                App.run("toolkits.custardLook", { skip: value })
                        }
                    }
                }

                // Frosted acrylic menus are as see-through as its cards.
                LabeledSlider {
                    width: parent.width
                    visible: page.custardLook.look !== "acrylic"
                    label: "Menus and tooltips: opacity (%)"
                    from: 30
                    to: 100
                    stepSize: 1
                    integer: true
                    value: page.custard.popupOpacity || 100
                    markValue: (page.custard.popupOpacity || 100) !== 100 ? 100 : null
                    onSettled: function (v) { App.run("toolkits.custardPopups", { opacity: Math.round(v) }) }
                }
                OpacityNote {
                    width: parent.width
                    visible: page.custardLook.look !== "acrylic" && follows
                    member: "qt_menus"
                }

                Text {
                    width: parent.width
                    text: page.custardLook.look === "acrylic"
                          ? "Menus and drop-down lists are frosted cards, as see-through as the rest. "
                            + "Hyprland blurs what is behind them while \"Blur popups\" is on, on the Look page."
                          : "Under 100%, what is behind a menu shows through, and Hyprland blurs it while "
                            + "\"Blur popups\" is on, on the Look page. Open Qt apps use it from their next "
                            + "menu. Qt apps running through XWayland keep opaque, square menus."
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    wrapMode: Text.WordWrap
                }
            }

            // ---------------------------------------------------------------
            // Qt: Kvantum
            // ---------------------------------------------------------------
            Card {
                Layout.fillWidth: true
                visible: page.found.kvantum === true
                title: "Qt apps: Kvantum themes"
                subtitle: "Set in Kvantum's settings, with Kvantum made the style in qt6ct and qt5ct. "
                          + "Qt apps that are open keep their look until they restart."

                Text {
                    width: parent.width
                    readonly property string theme: page.qt.now === "" || page.qt.now === undefined
                                                    ? "Kvantum's built-in theme"
                                                    : page.qt.recolored ? (page.qt.base || "?") + ", recolored with your color scheme"
                                                                        : page.qt.now
                    text: page.custard.inUse === true
                          ? "Qt apps draw with Custard now. To go back to Kvantum, pick a theme here and use it; "
                            + "Kvantum's own setting is " + theme + "."
                          : "Now: " + theme
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                    wrapMode: Text.WordWrap
                }

                Text {
                    width: parent.width
                    visible: page.view.scanned === true && page.qt.usesKvantum === false
                             && page.custard.inUse !== true
                    text: page.qt.styleOverride
                          ? "QT_STYLE_OVERRIDE is set to " + page.qt.styleOverride + ", which Qt follows "
                            + "over qt6ct, so Qt apps do not draw with Kvantum. The Colors page can take it out."
                          : page.qt.platform === "qt6ct" || page.qt.platform === "qt5ct"
                            ? "Qt apps are not drawing with Kvantum yet: using a theme here makes it qt6ct's style."
                            : "Qt apps are not reading qt6ct's settings (QT_QPA_PLATFORMTHEME is "
                              + (page.qt.platform ? page.qt.platform : "not set") + "), so they will not "
                              + "draw with Kvantum until it is set to qt6ct in your Hyprland environment."
                    color: Theme.warn
                    font.pixelSize: Theme.fontSize
                    wrapMode: Text.WordWrap
                }

                RowLayout {
                    width: parent.width
                    visible: !!page.qt.scheme
                    spacing: Theme.gap

                    Toggle {
                        checked: page.recolor
                        onToggled: {
                            page.recolorChoice = checked
                            if (page.qtPick !== "")
                                page.previewQt(page.qtPick)
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Recolor it with your color scheme, " + page.qt.scheme
                              + ". The theme's shapes and shading stay; its colors follow the Colors page."
                        color: Theme.fgDim
                        font.pixelSize: Theme.fontSize
                        wrapMode: Text.WordWrap
                    }
                }

                PreviewRow {
                    width: parent.width
                    shown: page.qtShown
                    theme: page.find(page.qt.themes, page.qtPick)
                    inUse: page.qtInUse
                    notes: {
                        var t = page.find(page.qt.themes, page.qtPick)
                        if (!t)
                            return []
                        var out = []
                        if (page.recolor)
                            out.push("Shown recolored with " + page.qt.scheme + ".")
                        out.push(t.mine ? "One of your own, in " + t.dir + "." : "Installed in " + t.dir + ".")
                        return out
                    }
                    onUse: App.run("toolkits.useKvantum", { theme: page.qtPick, recolor: page.recolor })
                }

                EmptyState {
                    width: parent.width
                    visible: page.view.scanned && (page.qt.themes || []).length === 0
                    title: "No Kvantum themes found"
                    body: "Kvantum themes are installed in ~/.config/Kvantum or /usr/share/Kvantum."
                }

                ThemeTiles {
                    width: parent.width
                    themes: page.qt.themes || []
                    current: page.qtNow
                    picked: page.qtPick
                    onPick: function (id) { page.previewQt(id) }
                }
            }

            Card {
                Layout.fillWidth: true
                title: "Fonts"
                subtitle: "The interface and monospace fonts, with the apps that follow them, are "
                          + "on the Themes page, beside the style and the opacity."
                PillButton {
                    text: "Open Themes"
                    onClicked: App.openPage("themes")
                }
            }
        }
    }

    // The preview, a fixed size so nothing below it moves while one is
    // drawn, beside the picked theme's name, colors and Use button.
    component PreviewRow: GridLayout {
        id: row

        property var shown: ({ path: "", error: "", busy: false })
        property var theme: null
        property bool inUse: false
        property var notes: []
        signal use()

        columns: width >= 820 ? 2 : 1
        columnSpacing: Theme.pad
        rowSpacing: Theme.gap

        Item {
            Layout.preferredWidth: 520
            Layout.preferredHeight: 300
            Layout.maximumWidth: row.width
            Layout.alignment: Qt.AlignTop

            Inset {
                anchors.fill: parent
                radius: Theme.radiusSmall
            }
            Image {
                id: shot
                anchors.fill: parent
                anchors.margins: 4
                fillMode: Image.PreserveAspectFit
                asynchronous: true
                cache: false
                smooth: true
                source: row.shown.path ? "file://" + row.shown.path : ""
                opacity: row.shown.busy ? 0.4 : 1
            }
            Text {
                anchors.centerIn: parent
                width: parent.width - 2 * Theme.pad
                horizontalAlignment: Text.AlignHCenter
                visible: text !== ""
                text: row.shown.error ? row.shown.error
                      : row.shown.busy ? "Drawing the preview…"
                      : shot.status !== Image.Ready ? "Click a theme below to see it here" : ""
                color: row.shown.error ? Theme.error : Theme.muted
                font.pixelSize: Theme.fontSize
                wrapMode: Text.WordWrap
            }
        }

        // A fixed height, so a theme with more to say does not push the
        // tiles below down under the pointer. Cut off there, but the cut
        // reaches a shadow's width past the text's left edge and below, so
        // the Use button's raised shadow is not cut with it.
        Item {
            id: about
            readonly property int room: Theme.shadowReach(Theme.depthSmall + 1)
            Layout.fillWidth: true
            Layout.preferredHeight: (row.columns === 1 ? 180 : 300) + about.room
            Layout.leftMargin: -about.room
            Layout.bottomMargin: -about.room
            Layout.alignment: Qt.AlignTop
            clip: true

        Column {
            x: about.room
            width: about.width - about.room
            height: about.height - about.room
            spacing: Theme.gap

            Text {
                width: parent.width
                text: row.theme ? (row.theme.name || row.theme.id) : ""
                color: Theme.fg
                font.pixelSize: Theme.fontSizeLarge
                font.weight: Font.DemiBold
                elide: Text.ElideRight
            }
            Swatches {
                colors: row.theme ? row.theme.swatches : []
                size: 22
            }
            Repeater {
                model: row.notes

                Text {
                    required property string modelData
                    width: parent.width
                    text: modelData
                    color: Theme.fgDim
                    font.pixelSize: Theme.fontSize
                    wrapMode: Text.WordWrap
                }
            }
            PillButton {
                visible: row.theme !== null
                primary: !row.inUse
                enabled: !row.inUse
                text: row.inUse ? "In use" : "Use " + (row.theme ? (row.theme.name || row.theme.id) : "")
                onClicked: row.use()
            }
        }
        }
    }

    // One tile per theme. The one in use is pressed in; the one previewed
    // stands further out (or sinks further in) and is tinted.
    component ThemeTiles: Flow {
        id: tiles

        property var themes: []
        property string current: ""
        property string picked: ""
        signal pick(string id)

        spacing: Theme.tileGap

        Repeater {
            model: tiles.themes

            Item {
                id: tile

                required property var modelData
                readonly property bool chosen: tile.modelData.id === tiles.current
                readonly property bool shownNow: tile.modelData.id === tiles.picked

                width: 200
                height: 68

                Raised {
                    anchors.fill: parent
                    radius: Theme.radiusSmall
                    depth: Theme.depthSmall
                    sunk: tile.chosen || mouse.pressed
                    ring: tile.shownNow
                }
                Rectangle {
                    anchors.fill: parent
                    radius: Theme.radiusSmall
                    color: Theme.wash(Theme.accent, 0.10)
                    visible: tile.shownNow && !Theme.brutal
                }

                Column {
                    anchors.fill: parent
                    anchors.margins: Theme.gap
                    spacing: Theme.gapSmall

                    Text {
                        width: parent.width
                        text: tile.modelData.name || tile.modelData.id
                        color: tile.chosen ? Theme.accent : Theme.fg
                        font.pixelSize: Theme.fontSize
                        font.weight: tile.chosen ? Font.DemiBold : Font.Normal
                        elide: Text.ElideRight
                    }
                    Swatches {
                        colors: tile.modelData.swatches
                        size: 14
                    }
                }

                MouseArea {
                    id: mouse
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: tiles.pick(tile.modelData.id)
                }
            }
        }
    }

    component Swatches: Row {
        id: sw

        property var colors: []
        property int size: 14

        spacing: 4
        height: sw.size

        Repeater {
            model: sw.colors || []

            Rectangle {
                required property string modelData
                width: sw.size
                height: sw.size
                radius: sw.size / 4
                color: modelData
                border.width: 1
                border.color: Theme.border
            }
        }
    }
}
