pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Colors from colors.json, which hyprcustard rewrites every time a color
// scheme is applied. The bar follows it at once, without restarting.
Singleton {
    id: root

    property var c: ({})

    FileView {
        path: Quickshell.shellPath("colors.json")
        // Read before the first frame, so the bar never flashes other colors.
        blockLoading: true
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            try {
                root.c = JSON.parse(text());
            } catch (e) {
                console.warn("colors.json could not be read: " + e);
            }
        }
    }

    // The scheme's own colors, or the other mode's when the Bar page asks
    // for light or dark and the scheme is the other one. A colors.json from
    // before the choice has no other set, and keeps its own.
    readonly property var colors: {
        const own = root.c;
        const want = Config.mode;
        const flip = (want === "light" && own.dark === true) || (want === "dark" && own.dark === false);
        return flip && own.other ? own.other : own;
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
    readonly property int specDepthNormal: 3
    readonly property int specDepthSmall: 2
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

    // Gruvbox Dark until a scheme is applied.
    function pick(name, fallback) { return root.colors[name] ?? fallback; }

    readonly property string font: Config.font !== "" ? Config.font : Qt.application.font.family
    readonly property int fontSize: Config.fontSize
    // The right-hand group's spacing, from the font size so it scales with
    // it: each module's room on either side, and a little more where a
    // group begins (after the tray, or beside a colored edge).
    readonly property real modulePad: Math.round(fontSize * 0.5)
    readonly property real groupPad: Math.round(fontSize * 0.85)

    readonly property color base: pick("background", "#282828")
    readonly property color background: Qt.rgba(base.r, base.g, base.b, Config.opacity)
    readonly property color hardBackground: pick("surface_container_lowest", "#1d2021")
    readonly property color foreground: pick("on_surface", "#ebdbb2")
    // In neubrutalism at full strength, as text (popText).
    readonly property color aqua: brutalText(pick("base0C", "#8ec07c"))
    readonly property color red: brutalText(pick("base08", "#fb4934"))
    readonly property color yellow: brutalText(pick("base0A", "#fabd2f"))
    readonly property color green: brutalText(pick("base0B", "#b8bb26"))
    readonly property color blue: brutalText(pick("base0D", "#83a598"))
    readonly property color shadow: pick("shadow", "#000000")
    // The launcher's and power menu's selected row, and their quieter text.
    readonly property color selection: pick("surface_container_high", "#3c3836")
    readonly property color dim: pick("on_surface_variant", "#a89984")

    // A color as see-through as the bar's background, for the shapes on it.
    function glass(c) { return Qt.rgba(c.r, c.g, c.b, Config.opacity); }

    // Neumorphic shading, worked out from the background as hyprcustard's
    // own window does: a dark shadow and a light one, and the floor of a
    // pressed-in shape.
    function mix(a, b, amount) {
        return Qt.rgba(a.r * amount + b.r * (1 - amount), a.g * amount + b.g * (1 - amount),
                       a.b * amount + b.b * (1 - amount), 1);
    }
    function shade(c, amount) {
        return amount >= 0 ? mix(Qt.rgba(1, 1, 1, 1), c, amount) : mix(Qt.rgba(0, 0, 0, 1), c, -amount);
    }
    function wash(c, a) { return Qt.rgba(c.r, c.g, c.b, a); }
    readonly property bool dark: 0.299 * base.r + 0.587 * base.g + 0.114 * base.b < 0.5
    readonly property color shadowDark: wash(shade(base, specNeuShadowDarkShade), specNeuShadowDarkAlpha)
    readonly property color shadowLight: wash(shade(base, specNeuShadowLightShade), specNeuShadowLightAlpha)
    readonly property color innerDark: wash(shade(base, specNeuInnerDarkShade), specNeuInnerDarkAlpha)
    readonly property color innerLight: wash(shade(base, specNeuInnerLightShade), specNeuInnerLightAlpha)
    readonly property color well: shade(base, specNeuWellShade)
    readonly property color floatShadow: Qt.rgba(0, 0, 0, specNeuFloatAlpha)
    // How far a small raised face curves toward the light.
    readonly property real convex: specNeuConvex
    // How far a shape stands out: the bar and the menus, and the small
    // shapes on them.
    // In neubrutalism, the hard shadow's offset: the bar and its cards,
    // small shapes, and the launcher's and power menu's cards.
    readonly property int depth: Config.brutal ? specBrutalShadow : specDepthNormal
    readonly property int depthSmall: Config.brutal ? specBrutalShadowSmall : specDepthSmall
    readonly property int depthPopup: Config.brutal ? specBrutalShadowLarge : specDepthNormal
    // How far a shadow reaches past its shape before it is under half a
    // level: room to leave around a shape, and half the space between two.
    function reach(d) { return Config.brutal ? d + 2 : d + Math.ceil(d * blurShare * 2); }
    // Between two buttons in a panel: enough plain ground that their shadows
    // do not run into each other, as in hyprcustard's window.
    readonly property int controlGap: !Config.shaped ? 8 : Config.brutal ? 10 : 14
    // Neumorphic, a shape on the wallpaper casts one plain shadow instead
    // (Neu.floating); it reaches this far, most of it to the bottom right.
    readonly property bool floats: !Config.acrylic && !Config.brutal
    function floatReach(d) {
        return floats ? Math.ceil(d * specNeuFloatOffset + d * specNeuFloatBlur * 2) : reach(d);
    }
    // The room Panel.qml leaves around a popup's card for its shadow. A
    // window holding Panels is sized with this, so the card gets all the
    // room the window means it to have.
    readonly property int panelRoom: Config.shaped ? floatReach(depthPopup) + 1 : 4
    // A raised shape's shadow blur, as a share of its depth: acrylic's
    // floating sheet has a softer, wider one.
    readonly property real blurShare: Config.acrylic ? specAcrylicDropBlur : specNeuRaisedBlur
    // Neubrutalism (after neubrutalism.com, as hyprcustard's window draws
    // it): a black outline and hard black shadow, square corners, faces
    // lighter than a dark background so the ink shows, and accents at full
    // strength, as fills with black text on them.
    readonly property color ink: shade(base, specBrutalInkShade)
    readonly property int inkWidth: specBrutalInkWidth
    readonly property color face: shade(base, specBrutalFaceShade)
    // WCAG's relative luminance, 0 (black) to 1 (white).
    function lin(v) { return v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); }
    function luminance(c) { return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b); }
    // The hue kept, saturated to at least the spec's share, at a luminance:
    // a fill's (pop), with black text on it, or text's on the background.
    function popAt(c, target) {
        const k = Qt.color(c);
        const h = Math.max(0, k.hslHue);
        const s = k.hslSaturation < 0.08 ? k.hslSaturation : Math.max(k.hslSaturation, specBrutalPopSaturation);
        let lo = 0, hi = 1;
        for (let i = 0; i < 18; i++) {
            const mid = (lo + hi) / 2;
            if (luminance(Qt.hsla(h, s, mid, 1)) < target)
                lo = mid;
            else
                hi = mid;
        }
        return Qt.hsla(h, s, (lo + hi) / 2, 1);
    }
    function pop(c) { return popAt(c, specBrutalPopFillLuminance); }
    function brutalText(c) { return Config.brutal ? popAt(c, specBrutalPopTextLuminance) : c; }

    // Acrylic, as hyprcustard's own window draws it (crates/custard-gui/qml/
    // Theme.qml). A sheet is the bar's opacity in all, a little lighter than
    // the background; a pressed-in shape is a darker coat over the sheet.
    // Their shadows are not worked out from the background, as the
    // neumorphic pair are: what is under them is the blurred desktop.
    readonly property real frost: Config.opacity
    // The alpha that takes a coat over a sheet to `a` in all.
    function coat(a) { return Math.max(0, (a - frost) / (1 - Math.min(frost, 0.99))); }
    readonly property color frostFace: wash(shade(base, specAcrylicFaceShade), frost)
    readonly property color frostWell: wash(shade(base, specAcrylicWellShade),
                                            coat(Math.min(0.95, frost + specAcrylicWellExtra)))
    readonly property color dropShadow: Qt.rgba(0, 0, 0, specAcrylicDropAlpha)
    readonly property color rim: Qt.rgba(1, 1, 1, specAcrylicRimAlpha)
    readonly property color innerShadow: Qt.rgba(0, 0, 0, specAcrylicInnerAlpha)
    // A popup's face: a tooltip's or a tray menu's. Frosted when Hyprland
    // blurs the bar's popups; the Bar page offers the rule that does.
    readonly property color popupFace: Config.acrylic ? frostFace : Config.brutal ? face : background
    // The chosen one among several is raised in acrylic, a sheet lifted
    // above the others, and pressed in otherwise (style/spec.toml).
    // Neubrutalism raises it too, filled with the accent (Neu.lit).
    readonly property bool raiseChosen: (Config.acrylic && specAcrylicChosenRaised === 1) || Config.brutal
}
