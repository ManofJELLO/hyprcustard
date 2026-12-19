import QtQuick

// Part of a page that is often not on show: built the first time `when` is
// true, and kept from then on, hidden while it is not.
//
// `visible: false` alone does not save anything. A hidden button, field or
// list is still made, and still follows every change of the state, and on a
// page with a row per setting the hidden ones are most of the page.
Loader {
    id: part

    default property Component body
    property bool when: false
    property bool seen: false

    onWhenChanged: if (part.when) part.seen = true

    active: part.seen
    visible: part.when
    sourceComponent: part.body
}
