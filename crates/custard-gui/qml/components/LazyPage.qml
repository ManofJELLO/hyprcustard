import QtQuick
import QtQuick.Layouts

// One page of a StackLayout, built the first time it is shown and kept from
// then on, so it comes back as it was left.
//
// Every page together is most of the app's memory and its start, and each one
// built follows every change of the state, seen or not. So a page must not
// count on another having been built: what it shows, it asks for itself, in
// Component.onCompleted as well as in onVisibleChanged, since it is visible
// from the start and does not change to it. Nor may it ask for an answer from a
// change handler that runs while it is still being built: its Connections are
// not listening yet, and an answer that comes at once is lost.
Item {
    id: slot

    default property Component page
    property real margins: 0
    // Build it unseen, for a page that has to hear something from the start.
    property bool needed: false

    // Both: a StackLayout's pages are all visible for a moment while it is
    // made, before it hides the ones not on show.
    readonly property bool shown: slot.StackLayout.isCurrentItem && slot.visible
    property bool seen: false
    onShownChanged: if (slot.shown) slot.seen = true
    onNeededChanged: if (slot.needed) slot.seen = true

    Loader {
        anchors.fill: parent
        anchors.margins: slot.margins
        active: slot.seen
        sourceComponent: slot.page
    }
}
