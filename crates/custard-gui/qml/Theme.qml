pragma Singleton

import QtQuick

// This file is part of the dev.hyprcustard.gui module, so the module's own
// types (Backend) are available without importing it. Importing it here would
// make the two singletons depend on each other through the module.

// Colors and metrics for the whole app.
//
// The engine decides *which* theme is in use and, for its own themes, what the
// colors are. The one it cannot answer is `system`, because reading a Qt
// palette needs Qt: those colors are derived here instead, from SystemPalette.
QtObject {
    id: theme

    // Main.qml keeps this in step with the backend. The singleton does not reach
    // for Backend itself: a singleton that imports its own module makes the
    // module's singletons depend on each other, which QML refuses to load.
    property string rawState: "{}"

    readonly property var _state: {
        try {
            return JSON.parse(theme.rawState)
        } catch (e) {
            return ({})
        }
    }
    readonly property var _theme: _state.theme || ({})
    readonly property var _c: _theme.colors || ({})

    // Follows the Qt palette, including a change of it while the app is open.
    readonly property SystemPalette _sys: SystemPalette {
        colorGroup: SystemPalette.Active
    }

    // True when the engine picked the theme that defers to Qt.
    readonly property bool _useSystem: _theme.system === true

    readonly property string name: _theme.name || "System (Qt)"
    readonly property real windowOpacity: _theme.opacity === undefined ? 1.0 : _theme.opacity

    // Qt has no "is this a dark theme" flag, so it is read off the window
    // color. Everything derived below leans on this to know which way to
    // push a shade.
    readonly property bool dark: _useSystem
                                 ? _luma(_sys.window) < 0.5
                                 : (_theme.dark === undefined ? true : _theme.dark)

    // --- the roles the rest of the app uses --------------------------------
    //
    // Mapped from the Qt roles that are dependable. SystemPalette does not
    // expose brightText, link or the toolTip pair at all, and `mid` is a light
    // gray even under a dark theme on at least one widely used style — so
    // hairlines and shades are mixed from window and windowText, which are
    // always present and always in the right relationship to each other.

    readonly property color bg: _useSystem ? _sys.window
                                           : (_c.bg || "#282828")
    readonly property color _bgAltSolid: _useSystem ? _shade(_sys.window, dark ? -0.30 : -0.05)
                                                    : (_c.bg_alt || "#1d2021")
    // A darker box: a preview, a code view. See-through in acrylic, so it
    // does not sit on the frosted window as a solid patch; a popup that
    // uses it takes opaque(bgAlt).
    readonly property color bgAlt: acrylic ? wash(_bgAltSolid, 0.45) : _bgAltSolid
    readonly property color surface: _useSystem ? _sys.base
                                                : (_c.surface || "#32302f")
    readonly property color surfaceHi: _useSystem ? _shade(_sys.base, dark ? 0.09 : -0.07)
                                                  : (_c.surface_hi || "#3c3836")
    readonly property color border: _useSystem ? _mix(_sys.windowText, _sys.window, 0.22)
                                               : (_c.border || "#504945")
    readonly property color fg: _useSystem ? _sys.windowText
                                           : (_c.fg || "#ebdbb2")
    readonly property color fgDim: _useSystem ? _mix(_sys.windowText, _sys.window, 0.75)
                                              : (_c.fg_dim || "#d5c4a1")
    readonly property color muted: _useSystem ? _mix(_sys.windowText, _sys.window, 0.50)
                                              : (_c.muted || "#928374")

    // The desktop's accent if the platform reports one (Qt 6.6+), otherwise
    // the selection color, which every theme sets.
    readonly property color _accent: _useSystem ? _opaque(_sys.accent || _sys.highlight)
                                                : (_c.accent || "#83a598")
    readonly property color _accentAlt: _useSystem ? _opaque(_sys.highlight)
                                                   : (_c.accent_alt || "#d3869b")
    // In neubrutalism at full strength (popText), as everything is there.
    readonly property color accent: brutal ? popText(_accent) : _accent
    readonly property color accentAlt: brutal ? popText(_accentAlt) : _accentAlt
    readonly property color selection: _useSystem ? _mix(_opaque(_sys.highlight), _sys.window, 0.55)
                                                  : (_c.selection || "#3c3836")
    // highlightedText pairs with `highlight`, which is not necessarily what
    // `accent` ended up being, so this is chosen against the accent itself.
    readonly property color onAccent: brutal ? ink
                                      : _useSystem ? (_luma(accent) > 0.55 ? "#101010" : "#ffffff")
                                      : (_c.on_accent || "#1d2021")

    // Qt has no palette role that means "this went well" or "this is wrong",
    // so these stay fixed, in a light and a dark variant that both read
    // against the background they land on.
    readonly property color _ok: _useSystem ? (dark ? "#8fbf5f" : "#3f6f20")
                                            : (_c.ok || "#b8bb26")
    readonly property color _warn: _useSystem ? (dark ? "#e0a93b" : "#8a5a00")
                                              : (_c.warn || "#fabd2f")
    readonly property color _error: _useSystem ? (dark ? "#e56b5c" : "#a11")
                                               : (_c.error || "#fb4934")
    readonly property color ok: brutal ? popText(_ok) : _ok
    readonly property color warn: brutal ? popText(_warn) : _warn
    readonly property color error: brutal ? popText(_error) : _error

    // --- color helpers -----------------------------------------------------

    // Perceived brightness, 0 to 1.
    function _luma(c) {
        return 0.299 * c.r + 0.587 * c.g + 0.114 * c.b
    }

    // `amount` of `a` against `b`: 0 is all `b`, 1 is all `a`.
    function _mix(a, b, amount) {
        return Qt.rgba(a.r * amount + b.r * (1 - amount),
                       a.g * amount + b.g * (1 - amount),
                       a.b * amount + b.b * (1 - amount),
                       1)
    }

    // Push a color towards white (positive) or black (negative).
    function _shade(c, amount) {
        return amount >= 0 ? _mix(Qt.rgba(1, 1, 1, 1), c, amount)
                           : _mix(Qt.rgba(0, 0, 0, 1), c, -amount)
    }

    // WCAG's relative luminance, 0 (black) to 1 (white).
    function _lin(v) {
        return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)
    }
    function luminance(c) {
        return 0.2126 * _lin(c.r) + 0.7152 * _lin(c.g) + 0.0722 * _lin(c.b)
    }
    // Neubrutalism's accents at full strength: the hue kept, saturated to at
    // least the spec's share, at the luminance of a fill with black text on
    // it (pop), or of text on the background (popText). A gray stays gray.
    function _pop(c, target) {
        let k = Qt.color(c)
        let h = Math.max(0, k.hslHue)
        let sat = k.hslSaturation < 0.08 ? k.hslSaturation : Math.max(k.hslSaturation, specBrutalPopSaturation)
        let lo = 0, hi = 1
        for (let i = 0; i < 18; i++) {
            let mid = (lo + hi) / 2
            if (luminance(Qt.hsla(h, sat, mid, 1)) < target)
                lo = mid
            else
                hi = mid
        }
        return Qt.hsla(h, sat, (lo + hi) / 2, 1)
    }
    function pop(c) {
        return brutal ? _pop(c, specBrutalPopFillLuminance) : c
    }
    function popText(c) {
        return _pop(c, specBrutalPopTextLuminance)
    }

    // Drop any alpha. Some themes set a translucent highlight, which would
    // let whatever is behind a slider or a selected row show through it.
    function _opaque(c) {
        return Qt.rgba(c.r, c.g, c.b, 1)
    }

    // BEGIN style-spec: written from style/spec.toml by `make style-spec`. Do not edit
    // here: change the spec, which the window, the bar and Qt share.
    readonly property real specAcrylicCardCoat: dark ? 0.4 : 0.2
    readonly property int specAcrylicChosenRaised: 1
    readonly property real specAcrylicDropAlpha: dark ? 0.55 : 0.22
    readonly property real specAcrylicDropBlur: 1.6
    readonly property real specAcrylicDropOffset: 0.8
    readonly property real specAcrylicFaceShade: dark ? 0.07 : 0.5
    readonly property real specAcrylicInnerAlpha: dark ? 0.6 : 0.2
    readonly property real specAcrylicRimAlpha: dark ? 0.11 : 0.6
    readonly property real specAcrylicWellExtra: 0.05
    readonly property real specAcrylicWellShade: dark ? -0.45 : -0.12
    readonly property real specBrutalFaceShade: dark ? 0.2 : 0.75
    readonly property real specBrutalInkShade: -1.0
    readonly property int specBrutalInkWidth: 3
    readonly property int specBrutalLift: 2
    readonly property real specBrutalPopFillLuminance: 0.42
    readonly property real specBrutalPopSaturation: 0.8
    readonly property real specBrutalPopTextLuminance: dark ? 0.36 : 0.1
    readonly property int specBrutalRadius: 0
    readonly property int specBrutalShadow: 5
    readonly property int specBrutalShadowLarge: 8
    readonly property int specBrutalShadowSmall: 3
    readonly property int specDepthInset: 4
    readonly property int specDepthNormal: 4
    readonly property int specDepthSmall: 3
    readonly property real specNeuConvex: dark ? 0.05 : 0.035
    readonly property real specNeuFloatAlpha: dark ? 0.8 : 0.35
    readonly property real specNeuFloatBlur: 2.5
    readonly property real specNeuFloatOffset: 1.0
    readonly property real specNeuInnerDarkAlpha: dark ? 0.9 : 0.6
    readonly property real specNeuInnerDarkShade: dark ? -0.75 : -0.32
    readonly property real specNeuInnerLightAlpha: dark ? 0.55 : 0.8
    readonly property real specNeuInnerLightShade: dark ? 0.2 : 1.0
    readonly property real specNeuPopupShade: 0.07
    readonly property real specNeuRaisedBlur: 0.9
    readonly property real specNeuShadowDarkAlpha: dark ? 1.0 : 1.0
    readonly property real specNeuShadowDarkShade: dark ? -0.75 : -0.28
    readonly property real specNeuShadowLightAlpha: dark ? 0.85 : 0.95
    readonly property real specNeuShadowLightShade: dark ? 0.22 : 1.0
    readonly property real specNeuSunkBlur: 1.1
    readonly property real specNeuSunkOffset: 0.6
    readonly property real specNeuWellShade: dark ? -0.16 : -0.05
    // END style-spec

    // --- style ---------------------------------------------------------------
    //
    // Neumorphic (the default) or neubrutalism, from the app's settings.
    // Neubrutalism, after neubrutalism.com (style/spec.toml [brutal]): square
    // faces with a thick black outline over a hard black shadow, offset to
    // the bottom right and not blurred, and saturated accents as solid fills
    // with black text. A button under the pointer lifts toward the top left
    // and, held, sits down into its shadow (the user allowed this small move
    // for this style); a pressed-in shape keeps its outline and has no
    // shadow.

    readonly property bool brutal: (_state.settings || {}).style === "neubrutalism"
    // Text fields draw their caret in the style (Caret.qml), from Settings.
    readonly property bool styledCaret: (_state.settings || {}).caret === true

    // Frosted acrylic: the desktop shows through the window, which Hyprland
    // blurs when its blur is on, and the cards float over it like the bar
    // does. The window itself is only a light tint; a raised card is a
    // panel of frost `frost` opaque in all, with one soft shadow under it
    // and a faint lit rim, brightest along its top; a pressed-in card is a
    // darker panel with the shadow inside its top edge. Popups, dialogs and
    // tooltips stay solid: nothing blurs what is under them inside the
    // window, and a see-through popup over the page would be a muddle of
    // both.
    readonly property bool acrylic: (_state.settings || {}).style === "acrylic"
    // The chosen one among several (the page on show) is raised in acrylic,
    // a sheet lifted above the others, and pressed in otherwise
    // (style/spec.toml; the bar and the Qt style follow the same rule).
    readonly property bool raiseChosen: acrylic && specAcrylicChosenRaised === 1
    // How opaque the window's own tint is, from Settings (0.3 to 0.95):
    // the opacity the bar, the title bars and the terminals have too, so
    // one value looks the same everywhere.
    readonly property real _tint: {
        var o = (_state.settings || {}).acrylic_opacity
        return typeof o === "number" ? Math.max(0.3, Math.min(0.95, o)) : 0.65
    }
    // How opaque a card is in all: its coat over the window's tint, so the
    // cards stand apart from it.
    readonly property real frost: _tint + (1 - _tint) * specAcrylicCardCoat
    // The alpha that takes a coat over the window's tint to `a` in all.
    function _coat(a) {
        return Math.max(0, (a - _tint) / (1 - _tint))
    }
    // The window's own color.
    readonly property color windowFill: acrylic ? wash(bg, _tint) : bg
    // A raised shape's face: the window color, a surface in neubrutalism,
    // and in acrylic a frosted panel, a little lighter than the window.
    readonly property color face: brutal ? _shade(bg, specBrutalFaceShade)
                                         : (acrylic ? wash(_shade(bg, specAcrylicFaceShade), _coat(frost)) : bg)
    // Acrylic's shadows: a floating card's one shadow, cast straight down,
    // and its rim. They are not drawn from the background as the
    // neumorphic pair are: what is under them is the blurred desktop.
    readonly property color dropShadow: Qt.rgba(0, 0, 0, specAcrylicDropAlpha)
    readonly property color rim: Qt.rgba(1, 1, 1, specAcrylicRimAlpha)
    readonly property color innerShadow: Qt.rgba(0, 0, 0, specAcrylicInnerAlpha)
    // The outline, and the hard shadow under it, in one ink: black, on any
    // background. On a dark one the faces are lifted (face) so it shows.
    readonly property color ink: _shade(bg, specBrutalInkShade)
    readonly property color drop: ink
    readonly property int inkWidth: specBrutalInkWidth

    // Black or white, whichever reads on `c`.
    function onColor(c) {
        return _luma(c) > 0.55 ? "#101010" : "#ffffff"
    }
    function opaque(c) {
        return _opaque(c)
    }

    // --- depth ---------------------------------------------------------------
    //
    // Shapes are raised out of the background or pressed into it: lit at the
    // top left, shadowed at the bottom right. Both shades come from the
    // background itself, so the look holds under any theme, light or dark.

    // The same values as the Custard Qt style (qtstyle/neu.cpp), so Qt apps
    // and this one look alike. On a very dark background the dark shadow can
    // hardly be darker than the ground, so the lit edge carries the depth.
    readonly property color shadowDark: wash(_shade(bg, specNeuShadowDarkShade), specNeuShadowDarkAlpha)
    readonly property color shadowLight: wash(_shade(bg, specNeuShadowLightShade), specNeuShadowLightAlpha)
    // The same pair, for the inner edges of a pressed-in shape.
    readonly property color innerDark: wash(_shade(bg, specNeuInnerDarkShade), specNeuInnerDarkAlpha)
    readonly property color innerLight: wash(_shade(bg, specNeuInnerLightShade), specNeuInnerLightAlpha)
    // How far a raised face curves toward the light: lighter at the top
    // left, darker at the bottom right, by this share at the corners.
    readonly property real convex: specNeuConvex
    // The face of a popup, a dialog or a toast. Raised over the page with no
    // outline; on a dark background a little lighter, so it stands apart
    // where its dark shadow cannot show.
    readonly property color popupFill: dark ? _shade(bg, specNeuPopupShade) : bg
    // The floor of a pressed-in shape.
    readonly property color well: acrylic ? wash(_shade(bg, specAcrylicWellShade),
                                                 _coat(Math.min(0.98, frost + specAcrylicWellExtra)))
                                          : _shade(bg, specNeuWellShade)
    // How far a raised shape stands out, and how deep a pressed one goes.
    // In neubrutalism, the hard shadow's offset: cards and buttons, small
    // controls, and popups and dialogs.
    readonly property int depth: brutal ? specBrutalShadow : specDepthNormal
    readonly property int depthSmall: brutal ? specBrutalShadowSmall : specDepthSmall
    readonly property int depthInset: specDepthInset
    readonly property int depthPopup: brutal ? specBrutalShadowLarge : specDepthNormal
    // Neubrutalism only: how far a button under the pointer lifts.
    readonly property int lift: brutal ? specBrutalLift : 0
    // A raised shape's shadow blur, as a share of its depth. A floating
    // card's shadow is softer and wider.
    readonly property real raisedBlur: acrylic ? specAcrylicDropBlur : specNeuRaisedBlur
    // How far a raised shape's shadow reaches past its edge before it is
    // under half a level: the offset plus two blur widths.
    function shadowReach(d) {
        return brutal ? d : d + Math.ceil(d * raisedBlur * 2)
    }
    // Room around a page for its cards' shadows to fade out in before the
    // sidebar, the header or the window's edge cuts them off.
    readonly property int pageMargin: Math.max(pad, shadowReach(depth) + 2)
    // The least space between two cards: room for both their shadows, so
    // one card's shadow never falls on the next card.
    readonly property int cardGap: shadowReach(depth) * 2
    // Between the columns of a page, and between a pinned pane and what
    // scrolls beside or under it.
    readonly property int paneGap: Math.max(pad, cardGap)
    // The same for small raised tiles laid out in a section.
    readonly property int tileGap: shadowReach(depthSmall) * 2

    // Between two buttons, dropdowns or other small raised controls, side by
    // side or stacked: enough plain ground that their shadows do not run
    // into each other. The last of a shadow is too faint to see, so it is a
    // little less than tileGap. Neubrutalism's hard shadows need less.
    readonly property int controlGap: brutal ? gap : 14

    // Metrics. One place, so spacing stays consistent across pages.
    readonly property int pad: 16
    readonly property int gap: 10
    readonly property int gapSmall: 6
    readonly property int radius: brutal ? specBrutalRadius : 12
    readonly property int radiusSmall: brutal ? specBrutalRadius : 8
    readonly property int rowHeight: 34
    readonly property int sidebarWidth: 188
    readonly property int listWidth: 300
    // How narrow a list may get in a small window.
    readonly property int listMinWidth: 220
    // The page beside a list keeps this much before the list is narrowed.
    readonly property int detailMinWidth: 360

    // The widest a page's column of cards is allowed to get, centered in
    // whatever is left over. Past this a wider window only stretches the
    // fields inside it, and a dropdown reading "Toggle on the focused window"
    // two thousand pixels wide is not easier to use, only stranger.
    readonly property int contentMax: 1100

    readonly property int fontSize: 13
    readonly property int fontSizeSmall: 11
    readonly property int fontSizeLarge: 16
    readonly property int fontSizeTitle: 19

    // Code, paths and values: the app's font when it is itself monospaced,
    // otherwise the desktop's monospace. Main.qml sets it from
    // Backend.monoFamily(); fixed for the run, as the app's font is.
    property string monoFamily: "monospace"

    // A list row's text color `c`, on RowFace: neubrutalism's chosen row is a
    // block of the accent, so its text is black there, softer for a quiet one.
    function onRow(chosen, c) {
        if (!brutal || !chosen)
            return c
        return Qt.colorEqual(c, muted) || Qt.colorEqual(c, fgDim) ? wash(ink, 0.72) : ink
    }

    // A translucent wash of a color, for badges and hover states.
    function wash(c, amount) {
        return Qt.rgba(c.r, c.g, c.b, amount === undefined ? 0.18 : amount)
    }
}
