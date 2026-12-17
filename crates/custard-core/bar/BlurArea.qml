import QtQuick
import Quickshell
import Quickshell.Wayland

// The region Hyprland blurs behind a window: its cards, set as a Region's
// item or child regions, and not their shadows, which a layer rule's
// ignore_alpha cannot tell from them (ext-background-effect-v1).
//
// Named only once `on` is: Hyprland then blurs that region and nothing
// else, blurring it even with no rule, so the app turns it on only where a
// rule already blurs the layer (Config.blur, Config.menuBlur and
// Config.notifyBlur). Until then the window is left
// without the effect, and the rules alone decide, as before. Turned off
// again, the region is emptied: no blur.
Region {
    id: area

    required property QtObject window
    property bool on: false
    property bool _named: false

    function apply() {
        if (!area.on && !area._named)
            return;
        area.window.BackgroundEffect.blurRegion = area.on ? area : null;
        area._named = true;
    }
    onOnChanged: area.apply()
    Component.onCompleted: area.apply()
}
