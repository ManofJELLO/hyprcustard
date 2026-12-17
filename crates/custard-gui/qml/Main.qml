import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtQuick.Effects
import Qt.labs.platform as Platform
import dev.hyprcustard.gui

ApplicationWindow {
    id: window

    width: 1180
    height: 780
    // Low enough to sit in a tile on a short screen. Every page scrolls, so
    // a small window loses nothing but the amount visible at once.
    minimumWidth: 720
    minimumHeight: 400
    // Started with --tray, the window waits for the icon to be clicked.
    visible: !Backend.startInTray
    title: "HyprCustard"
           + (App.anyUnsaved ? " — unsaved changes" : "")
    // Always clear, in every style: the background is painted by the first
    // rectangle inside `shot`. The window has an alpha channel
    // (src/window.cpp), but an opaque color here tells Qt to drop it, and
    // on Wayland Qt then marks the whole window opaque at its next resize and
    // never takes that back. Hyprland does not blur behind an opaque window,
    // so after one switch to a solid style and back, Frosted acrylic showed
    // the desktop sharp instead of blurred.
    color: "transparent"
    opacity: Theme.windowOpacity

    // Everything in this app styles its own background and contentItem, with
    // two exceptions, both of them things Qt builds for itself where there is
    // no handle to style: the scrollbar inside each ScrollView, and — since Qt
    // 6.9 — the cut/copy/paste menu on every text field and text area. Both
    // draw from the palette, so the roles they read are set once here rather
    // than by giving eight ScrollViews a ScrollBar apiece and every text
    // control a menu of its own.
    //
    // The menu roles are `window` and `windowText` for the popup itself,
    // `light` and `midlight` for an item hovered and pressed, `dark` for its
    // border, `mid` for the separators and `shadow` for the drop shadow.
    palette.mid: Theme.border
    palette.dark: Theme.border
    palette.text: Theme.fg
    palette.window: Theme.opaque(Theme.bgAlt)
    palette.windowText: Theme.fg
    palette.light: Theme.surfaceHi
    palette.midlight: Theme.selection
    palette.shadow: "#000000"
    palette.highlight: Theme.accent
    palette.highlightedText: Theme.onAccent

    // `section` groups the sidebar by what a page is for: how the desktop
    // looks, the parts it is made of, then how it behaves and the app itself.
    // A heading is drawn wherever the section changes, so the order here is
    // the order on screen, and the pages in the StackLayout below follow it.
    // `key` is what App.openPage takes.
    readonly property var pages: [
        { key: "overview", label: "Overview", hint: "Your desktop", section: "", saves: "" },
        { key: "themes", label: "Themes", hint: "The whole look", section: "Appearance", saves: "mixed" },
        { key: "wallpaper", label: "Wallpaper", hint: "Pick and put up", section: "Appearance", saves: "now" },
        { key: "colors", label: "Colors", hint: "One scheme, every app", section: "Appearance", saves: "now" },
        { key: "look", label: "Look", hint: "Borders, blur, gaps", section: "Appearance", saves: "save" },
        { key: "animation", label: "Animation", hint: "Curves and speeds", section: "Appearance", saves: "save" },
        { key: "rules", label: "Window rules", hint: "Per app and workspace", section: "Appearance", saves: "save" },
        { key: "titlebars", label: "Title bars", hint: "Bars and buttons", section: "Appearance", saves: "save" },
        { key: "effects", label: "Effects", hint: "Shaders on windows", section: "Appearance", saves: "save" },
        { key: "shaders", label: "Shaders", hint: "Files and settings", section: "Appearance", saves: "own" },
        { key: "icons", label: "Icons", hint: "Icons and cursors", section: "Appearance", saves: "now" },
        // Shown only where GTK 3 or Kvantum is installed.
        { key: "toolkits", label: "GTK and Qt", hint: "App themes and fonts", section: "Appearance", saves: "now", needs: "toolkitsFound" },
        { key: "bar", label: "Bar", hint: "A Quickshell bar", section: "Desktop", saves: "now" },
        { key: "notifications", label: "Notifications", hint: "Popups and their list", section: "Desktop", saves: "now" },
        { key: "lock", label: "Lock and idle", hint: "While you are away", section: "Desktop", saves: "now" },
        { key: "keys", label: "Keys", hint: "Hotkeys, startup", section: "Desktop", saves: "mixed" },
        { key: "apps", label: "Default apps", hint: "What opens what", section: "Desktop", saves: "now" },
        { key: "fishsticks", label: "Fishsticks", hint: "Voice assistant", section: "Desktop", saves: "mixed" },
        { key: "displays", label: "Displays", hint: "Screens and scale", section: "System", saves: "apply" },
        { key: "behavior", label: "Behavior", hint: "Layouts, focus, keys", section: "System", saves: "save" },
        { key: "input", label: "Input", hint: "Keyboard and mouse", section: "System", saves: "save" },
        { key: "plugins", label: "Plugins", hint: "Install, update", section: "System", saves: "" },
        { key: "settings", label: "Settings", hint: "This app", section: "System", saves: "now" }
    ]

    // Asked for by a button on another page, so the sidebar, which the
    // pointer is not on, brings the page's entry into view.
    function showPage(key) {
        for (let i = 0; i < window.pages.length; ++i) {
            if (window.pages[i].key !== key)
                continue
            window.currentPage = i
            const item = navItems.itemAt(i)
            if (item && item.y < navScroll.contentY)
                navScroll.contentY = item.y
            else if (item && item.y + item.height > navScroll.contentY + navScroll.height)
                navScroll.contentY = item.y + item.height - navScroll.height
        }
    }

    Connections {
        target: App
        function onPageAsked(key) {
            window.showPage(key)
        }
    }

    // How the page showing keeps its changes, for the line by the header's
    // Save: pages differ, and nothing else on screen says which is which.
    readonly property var savesText: ({
        save: "Changes here wait for Save",
        now: "Changes here save at once",
        own: "This page has its own Save",
        apply: "Changes here wait for Apply",
        mixed: "This page saves two ways — see the note"
    })

    property int currentPage: 0

    // The two QML singletons are fed from here rather than reading Backend
    // themselves, which keeps the module free of circular dependencies.
    Component.onCompleted: {
        App.backend = Backend
        App.confirmDialog = confirm
        App.partsDialog = themeParts
        window.syncState()
    }

    function syncState() {
        App.rawState = Backend.stateJson
        Theme.rawState = Backend.stateJson
        Theme.monoFamily = Backend.monoFamily()
    }

    Connections {
        target: Backend

        function onStateJsonChanged() {
            window.syncState()
        }

        function onNotify(message, isError) {
            toast.show(message, isError)
        }

        // Launched again while running: show this window instead.
        function onShowRequested() {
            window.bringUp()
        }

        // hyprpm escalates by itself and, with no terminal to read from, sudo
        // asks this app for the password. See components/PasswordDialog.qml.
        function onHyprpmPasswordRequested(prompt, retry) {
            password.ask(prompt, retry)
        }
    }

    // The compositor's window list changes while the app is open, so the
    // pickers are refreshed periodically rather than only at startup.
    //
    // The probe runs on a background thread, so this costs the interface
    // nothing; it is still paused while the window is in the background,
    // because three hyprctl processes every five seconds for a list nobody is
    // looking at is rude. Firing on start means switching back refreshes at
    // once rather than showing a stale list until the next tick.
    Timer {
        interval: 5000
        running: window.active
        repeat: true
        triggeredOnStart: true
        onTriggered: App.refreshLive()
    }

    // Nothing here is written to disk until Save, so closing with unsaved work
    // loses it silently. The title bar says so; that is not enough.
    //
    // A running hyprpm operation is the other thing worth stopping for: it
    // carries on in a session of its own, but with this window gone there is
    // nobody left to answer sudo if it asks again.
    onClosing: function (close) {
        // The preview is a whole compositor; it does not get to stay behind.
        // Its own watchdog would reap it within a couple of seconds anyway,
        // but not before the user has watched the window vanish and wondered.
        App.previewStop()

        // With the icon in the tray, closing only hides the window: the app,
        // and any unsaved work in it, stays. Quit is on the icon's menu.
        if (window.inTray && !window.quitting) {
            close.accepted = false
            window.hide()
            return
        }

        if (App.hyprpmBusy && !window.hyprpmCloseConfirmed) {
            close.accepted = false
            confirm.ask("Close while it is working?",
                        App.hyprpmLabel + " is still running. It will carry on without this "
                        + "window, but if it needs your password again it will fail.",
                        "Close anyway", true,
                        function () {
                            window.hyprpmCloseConfirmed = true
                            window.close()
                        })
            return
        }
        if (App.anyUnsaved && !window.quitConfirmed) {
            close.accepted = false
            confirm.ask("Close without saving?",
                        window.unsavedSummary(),
                        "Discard and close", true,
                        function () {
                            window.quitConfirmed = true
                            window.close()
                        })
        }
    }

    property bool quitConfirmed: false
    // Quit was chosen on the tray icon, so closing really closes.
    property bool quitting: false

    // ---------------------------------------------------------------
    // The tray icon: on in Settings, or for this run with --tray.
    readonly property bool trayWanted: Backend.startInTray || App.settings.tray === true
    // Whether the bar has a tray to show it in. Known only by asking, and at
    // login the bar may start after this, so it is asked again for a while.
    property bool trayFound: false
    readonly property bool inTray: trayWanted && trayFound

    function bringUp() {
        window.show()
        window.raise()
        window.requestActivate()
    }

    function quitApp() {
        window.quitting = true
        // Unsaved work, or hyprpm still running, are asked about on the way
        // out, in the window, as when it is closed.
        if (App.anyUnsaved || App.hyprpmBusy) {
            window.bringUp()
            window.close()
            return
        }
        App.previewStop()
        Qt.quit()
    }

    Platform.SystemTrayIcon {
        id: tray
        visible: window.inTray
        icon.source: "qrc:/qt/qml/dev/hyprcustard/gui/icons/hyprcustard-tray.png"
        tooltip: "HyprCustard"
        onActivated: function (reason) {
            if (reason === Platform.SystemTrayIcon.Trigger
                    || reason === Platform.SystemTrayIcon.DoubleClick)
                window.visible && window.active ? window.hide() : window.bringUp()
        }
        menu: Platform.Menu {
            Platform.MenuItem {
                text: "Open HyprCustard"
                onTriggered: window.bringUp()
            }
            Platform.MenuSeparator {}
            Platform.MenuItem {
                text: "Quit"
                onTriggered: window.quitApp()
            }
        }
    }

    // Look for the bar's tray once a second for a minute. Started with
    // --tray and none turns up, the window is shown after all, so the app is
    // never running with no way to reach it.
    Timer {
        id: trayLook
        property int tries: 0
        interval: 1000
        repeat: true
        triggeredOnStart: true
        running: window.trayWanted && !window.trayFound && Backend.shotDir === ""
        onTriggered: {
            if (tray.available) {
                window.trayFound = true
                return
            }
            tries++
            if (tries >= 60) {
                stop()
                if (!window.visible) {
                    window.bringUp()
                    toast.show("No tray was found in your bar, so hyprcustard opened its window.", true)
                }
            }
        }
    }
    property bool hyprpmCloseConfirmed: false

    // Three kinds of unsaved work, written by three different buttons to
    // three different places, so the warning has to name whichever apply.
    function unsavedSummary() {
        var parts = []
        if (App.dirty)
            parts.push("Your look, rules, layers and keybinds have not been written to "
                       + App.configPathDisplay + ".")
        if (App.dirtyShaders > 0)
            parts.push(App.plural(App.dirtyShaders, "shader")
                       + (App.dirtyShaders === 1 ? " has" : " have")
                       + " changes that were never written to the file.")
        if (App.dirtyFsc > 0)
            parts.push("Fishsticks has " + App.plural(App.dirtyFsc, "setting")
                       + " not saved to its config.")
        if (App.dirtyDisplays > 0)
            parts.push("The Displays page has changes to " + App.plural(App.dirtyDisplays, "screen")
                       + " that were not applied.")
        return parts.join(" ")
    }

    Shortcut {
        sequences: [StandardKey.Save]
        onActivated: App.run("config.save", {})
    }
    Shortcut {
        sequences: [StandardKey.Refresh]
        onActivated: App.refresh()
    }

    // Everything is drawn inside `shot`, so the screenshot aid below can
    // grab the whole interface as one image, background included.
    Item {
        id: shot
        anchors.fill: parent

        // The window's background: see-through in Frosted acrylic, where
        // Hyprland blurs the desktop behind it, solid otherwise. Painted here
        // rather than as the window's color; see `color` above.
        Rectangle {
            anchors.fill: parent
            color: Theme.windowFill
        }

    ColumnLayout {
        id: shell
        anchors.fill: parent
        spacing: 0

    // -----------------------------------------------------------------------
    // Header
    // -----------------------------------------------------------------------
    // Drawn over the pages, which do not clip their content: the well they
    // lie in clips them, under its rim (see "pages" below).
    Rectangle {
        Layout.fillWidth: true
        Layout.preferredHeight: 58
        implicitHeight: 58
        z: 1
        // On the window's own color; in acrylic that is see-through, and a
        // second coat would make the header darker than the rest.
        color: Theme.acrylic ? "transparent" : Theme.bg

        // Clicks and scrolls on the header stay on it rather than reaching
        // a page scrolled underneath.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            onWheel: function (wheel) { wheel.accepted = true }
        }

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: Theme.pad
            anchors.rightMargin: Theme.pageMargin
            spacing: Theme.controlGap

            ColumnLayout {
                spacing: 0
                Layout.maximumWidth: Math.ceil(implicitWidth)

                Text {
                    Layout.minimumWidth: Math.ceil(implicitWidth)
                    text: "hypr<font color='" + Theme.accent + "'>custard</font>"
                    textFormat: Text.StyledText
                    color: Theme.fg
                    font.pixelSize: Theme.fontSizeTitle
                    font.weight: Font.Bold
                }
                Text {
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    elide: Text.ElideMiddle
                    text: App.configPathDisplay
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    font.family: Theme.monoFamily
                }
            }

            // Live status, at the right; the page note beside it shortens
            // rather than push the buttons out of a narrow window.
            Item {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
            }
            Row {
                spacing: Theme.gapSmall

                Badge {
                    text: App.hyprlandRunning ? "Hyprland up" : "Hyprland not running"
                    tint: App.hyprlandRunning ? Theme.ok : Theme.muted
                }
                Badge {
                    visible: App.hyprlandRunning
                    text: App.pluginLoaded ? "plugin loaded" : "plugin not loaded"
                    tint: App.pluginLoaded ? Theme.ok : Theme.warn
                }
                Badge {
                    visible: App.dirty
                    text: "unsaved"
                    tint: Theme.warn
                }
                Badge {
                    visible: App.dirtyShaders > 0
                    text: App.plural(App.dirtyShaders, "shader") + " edited"
                    tint: Theme.warn
                }
                Badge {
                    visible: App.dirtyFsc > 0
                    text: "Fishsticks " + App.plural(App.dirtyFsc, "setting") + " unsaved"
                    tint: Theme.warn
                }
                Badge {
                    visible: App.dirtyDisplays > 0
                    text: App.plural(App.dirtyDisplays, "screen") + " not applied"
                    tint: Theme.warn
                }
            }

            Text {
                readonly property string saves: window.pages[window.currentPage].saves || ""
                Layout.fillWidth: true
                Layout.minimumWidth: 0
                // Rounded up: the layout rounds widths down, and a text a
                // fraction of a pixel short of its own width elides.
                Layout.maximumWidth: Math.ceil(implicitWidth)
                elide: Text.ElideRight
                visible: text !== ""
                text: window.savesText[saves] || ""
                color: saves === "save" && App.dirty ? Theme.warn : Theme.muted
                font.pixelSize: Theme.fontSizeSmall
            }

            PillButton {
                text: "Refresh"
                tooltip: "Re-read the shader folder and ask Hyprland what is on screen"
                onClicked: App.refresh()
            }

            PillButton {
                text: "Save"
                primary: true
                enabled: App.dirty
                tooltip: "Write the managed block into your Hyprland config"
                onClicked: App.run("config.save", {})
            }
        }
    }

    // -----------------------------------------------------------------------
    // Body
    // -----------------------------------------------------------------------
    RowLayout {
        Layout.fillWidth: true
        Layout.fillHeight: true
        spacing: 0

        // --- navigation ---
        Rectangle {
            Layout.preferredWidth: Theme.sidebarWidth
            Layout.fillHeight: true
            // Over the pages, as the header is.
            z: 1
            color: Theme.acrylic ? "transparent" : Theme.bg

            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onWheel: function (wheel) { wheel.accepted = true }
            }

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: Theme.gap
                spacing: 2

                // The pages, scrolling when the window is too short for
                // all of them.
                Flickable {
                    id: navScroll
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    // It clips, so it reaches out to the sidebar's edges and
                    // the pages are brought back in: a raised page's shadow
                    // (acrylic) has room at its sides instead of being cut.
                    Layout.leftMargin: -Theme.gap
                    Layout.rightMargin: -Theme.gap
                    clip: true
                    contentHeight: navList.implicitHeight
                    boundsBehavior: Flickable.StopAtBounds
                    interactive: contentHeight > height
                    ScrollBar.vertical: ScrollBar {
                        policy: navScroll.interactive ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
                    }

                    ColumnLayout {
                        id: navList
                        x: Theme.gap
                        width: navScroll.width - 2 * Theme.gap
                        spacing: 2

                        Repeater {
                            id: navItems
                            model: window.pages

                            Rectangle {
                                id: navItem

                                required property var modelData
                                required property int index

                                readonly property string section: navItem.modelData.section || ""
                                readonly property bool startsSection: navItem.index === 0
                                    || (window.pages[navItem.index - 1].section || "") !== navItem.section

                                visible: !navItem.modelData.needs
                                         || (App.state[navItem.modelData.needs] || {}).any === true
                                Layout.fillWidth: true
                                Layout.preferredHeight: 40
                                // Room for the section's heading. The first page
                                // belongs to no section and has none.
                                Layout.topMargin: navItem.startsSection && navItem.index > 0 ? 30 : 0

                                Text {
                                    visible: navItem.startsSection && navItem.section !== ""
                                    text: navItem.section
                                    x: 8
                                    y: -18
                                    color: Theme.muted
                                    font.pixelSize: Theme.fontSizeSmall
                                    font.weight: Font.DemiBold
                                }
                                radius: Theme.radiusSmall
                                // The page on show is pressed in, or raised in acrylic;
                                // another one under the pointer is washed with the accent.
                                color: window.currentPage !== navItem.index && navHover.hovered
                                       ? Theme.wash(Theme.accent, 0.07) : "transparent"

                                // Neubrutalism: a block of the accent, black text on it.
                                Raised {
                                    anchors.fill: parent
                                    visible: window.currentPage === navItem.index
                                    sunk: !Theme.raiseChosen && !Theme.brutal
                                    depth: Theme.brutal ? Theme.depthSmall
                                           : Theme.raiseChosen ? Theme.depthSmall : Theme.depthInset
                                    radius: Theme.radiusSmall
                                    fill: Theme.brutal ? Theme.pop(Theme.accent) : (sunk ? Theme.well : Theme.face)
                                }

                                HoverHandler {
                                    id: navHover
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: window.currentPage = navItem.index
                                }

                                Column {
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.left: parent.left
                                    anchors.leftMargin: Theme.pad
                                    anchors.right: parent.right
                                    anchors.rightMargin: Theme.gapSmall
                                    spacing: 0

                                    Text {
                                        text: navItem.modelData.label
                                        color: window.currentPage !== navItem.index ? Theme.fgDim
                                               : Theme.brutal ? Theme.ink : Theme.accent
                                        font.pixelSize: Theme.fontSize
                                        font.weight: window.currentPage === navItem.index
                                                     ? Font.DemiBold : Font.Normal
                                    }
                                    Text {
                                        text: navItem.modelData.hint
                                        visible: text !== ""
                                        color: Theme.brutal && window.currentPage === navItem.index
                                               ? Theme.wash(Theme.ink, 0.72) : Theme.muted
                                        font.pixelSize: Theme.fontSizeSmall
                                        elide: Text.ElideRight
                                        width: parent.width
                                    }
                                }
                            }
                        }
                    }
                }

                Text {
                    Layout.fillWidth: true
                    text: App.shaders.length + " shader" + (App.shaders.length === 1 ? "" : "s")
                          + "  ·  " + App.rules.length + " rule"
                          + (App.rules.length === 1 ? "" : "s")
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    wrapMode: Text.WordWrap
                }

                Text {
                    Layout.fillWidth: true
                    text: Theme.name
                    color: Theme.muted
                    font.pixelSize: Theme.fontSizeSmall
                    elide: Text.ElideRight
                }
            }
        }

        // --- pages ---
        // The pages lie in a shallow well pressed into the window, so the
        // header and the sidebar stand around them as its rim. A page
        // scrolls under that rim: its shaded top and left edges are where
        // the cards go out of sight, and the well is clipped there, rounded
        // corners included. The floor is the window's own color, so the
        // cards on it look as they do anywhere else.
        Item {
            id: pageWell
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.rightMargin: Theme.gap
            Layout.bottomMargin: Theme.gap
            // Above the pages: the setup note, then anything worth saying
            // once (a newer Hyprland, a pre-built setup). The notices are
            // taken once, as the window opens, and each goes only when
            // closed, so nothing here turns up or goes by itself.
            Column {
                id: topNotes
                anchors { left: parent.left; right: parent.right; top: parent.top }
                z: 1
                spacing: Theme.gap

                property var notices: []
                property bool taken: false
                readonly property var offered: App.state.notices
                function take() {
                    if (!topNotes.taken && topNotes.offered !== undefined) {
                        topNotes.notices = topNotes.offered
                        topNotes.taken = true
                    }
                }
                onOfferedChanged: topNotes.take()
                Component.onCompleted: topNotes.take()

                SetupNote {
                    id: setupNote
                    width: topNotes.width
                }
                Repeater {
                    model: topNotes.notices

                    Card {
                        id: noticeCard
                        required property var modelData
                        width: topNotes.width
                        title: noticeCard.modelData.title

                        Text {
                            width: parent.width
                            wrapMode: Text.WordWrap
                            color: Theme.fg
                            font.pixelSize: Theme.fontSizeSmall
                            text: noticeCard.modelData.text
                        }
                        ButtonRow {
                            PillButton {
                                text: "Close"
                                tooltip: "It is not shown again"
                                onClicked: {
                                    const id = noticeCard.modelData.id
                                    topNotes.notices = topNotes.notices.filter(function (n) {
                                        return n.id !== id
                                    })
                                    App.run("notice.dismiss", { id: id })
                                }
                            }
                        }
                    }
                }
            }
            StackLayout {
                anchors.fill: parent
                // Under the notes while any shows; they show from the first
                // frame and go only when closed, so this never moves by
                // itself.
                anchors.topMargin: topNotes.height > 0 ? topNotes.height + Theme.gap : 0
                // The well's edge is where a scrolled page goes under.
                clip: true
                // In acrylic the rim cannot paint the window's color over
                // the well's corners, as that color is see-through: the
                // pages are cut to the well's rounded shape instead.
                layer.enabled: Theme.acrylic
                layer.effect: MultiEffect {
                    maskEnabled: true
                    maskSource: wellMask
                    maskThresholdMin: 0.5
                    maskSpreadAtMin: 1.0
                }
                currentIndex: window.currentPage

                Item {
                    OverviewPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    ThemesPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    WallpaperPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    ColorsPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    LookPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    AnimationPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    LookRulesPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    TitleBarsPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    EffectsPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    ShadersPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    IconsPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    ToolkitsPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    BarPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    NotificationsPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    LockPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    BindsPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    AppsPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    FscPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    DisplaysPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    LookPage {
                        section: "behavior"
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    InputPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    PluginsPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
                Item {
                    SettingsPage {
                        anchors.fill: parent
                        anchors.margins: Theme.pageMargin
                    }
                }
            }

            Item {
                id: wellMask
                anchors.fill: parent
                visible: false
                layer.enabled: Theme.acrylic
                Rectangle {
                    anchors.fill: parent
                    radius: Theme.radius
                    color: "black"
                }
            }

            // The rim, over the pages: a clear floor, so only its shading
            // shows, and the window's color in its corners.
            Raised {
                anchors.fill: parent
                sunk: true
                framed: !Theme.acrylic
                fill: "transparent"
                radius: Theme.radius
                depth: Theme.depth + 2
            }
        }
    }

    }
    }

    Toast {
        id: toast
        anchors.fill: parent
    }

    // Above the toast: a question has to be answerable even while one is up.
    PartsDialog {
        id: themeParts
    }

    ConfirmDialog {
        id: confirm
    }

    // Above a question: an input change that could lock someone out is
    // put back unless kept, whatever else is open.
    KeepDialog {
    }

    // Above everything: sudo is waiting for this one.
    PasswordDialog {
        id: password
        onAnswered: function (value) {
            Backend.hyprpmAnswerPassword(value)
        }
        onRefused: Backend.hyprpmCancelPassword()
    }

    // Development aid: with CUSTARD_SHOT_DIR set, render each page to a PNG there
    // and quit. Lets the layout be checked without a compositor.
    Loader {
        active: Backend.shotDir !== ""
        sourceComponent: Timer {
            interval: 700
            running: true
            repeat: true
            onTriggered: {
                shot.grabToImage(function (result) {
                    result.saveToFile(Backend.shotDir + "/" + window.currentPage + "-"
                                      + window.pages[window.currentPage].label.toLowerCase()
                                      + ".png")
                    if (window.currentPage + 1 < window.pages.length)
                        window.currentPage = window.currentPage + 1
                    else
                        Qt.quit()
                })
            }
        }
    }
}
