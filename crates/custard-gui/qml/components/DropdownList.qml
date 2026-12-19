import QtQuick
import QtQuick.Controls.Basic
import dev.hyprcustard.gui

// The list a Dropdown opens.
Popup {
    id: list

    required property ComboBox box

    // Arrow keys move the highlight; follow it. A pointer moves it too, but
    // the row under a pointer is already in view, and scrolling then would
    // move the list under the cursor.
    Connections {
        target: list.box

        function onHighlightedIndexChanged() {
            if (!list.opened || list.box.highlightedIndex < 0)
                return
            var row = optionRows.itemAt(list.box.highlightedIndex)
            if (row && !row.hovered)
                options.reveal(list.box.highlightedIndex)
        }
    }

    y: list.box.height + 2
    width: list.box.width
    implicitHeight: Math.min(contentItem.implicitHeight + 2, 320)
    padding: 1

    // A Flickable, not a ListView, on purpose: the list must never move
    // under the pointer. QQuickComboBox looks for an item view in its
    // popup and, whenever a row is hovered, scrolls that row fully into
    // view. A pointer coming down from the button first touches a row
    // that is only partly visible at the top edge; the list jumps to
    // show it, the next row slides under the still pointer, and so on
    // until the list has run back to the top. With no item view to find,
    // Qt leaves the scrolling to us: once when the list opens, and on
    // keyboard moves. Hover only highlights.
    contentItem: Flickable {
        id: options
        clip: true
        implicitHeight: contentHeight
        contentHeight: rows.implicitHeight
        boundsBehavior: Flickable.StopAtBounds

        // Scroll just enough to show row `i`, and no further.
        function reveal(i) {
            var row = optionRows.itemAt(i)
            if (!row || height <= 0)
                return
            if (row.y < contentY)
                contentY = row.y
            else if (row.y + row.height > contentY + height)
                contentY = row.y + row.height - height
        }

        Column {
            id: rows
            width: options.width
            Repeater {
                id: optionRows
                model: list.visible ? list.box.delegateModel : null
            }
        }

        // Always drawn when the list is longer than the popup, so it is
        // plain there is more to scroll to before anyone tries.
        ScrollBar.vertical: ScrollBar {
            policy: options.contentHeight > options.height ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
        }
    }

    // Open with the chosen row at the top of the list, or as near the
    // top as the end of the list allows.
    onOpened: {
        // The rows are not placed yet when `opened` fires; every one
        // would report y = 0.
        rows.forceLayout()
        var row = optionRows.itemAt(list.box.currentIndex)
        options.contentY = row ? Math.max(0, Math.min(row.y, options.contentHeight - options.height)) : 0
    }

    background: Raised {
        radius: Theme.radiusSmall
        depth: Theme.depthSmall
        edge: Theme.brutal ? "transparent" : Theme.wash(Theme.accent, 0.5)
        fill: Theme.brutal ? Theme.face : Theme.popupFill
    }
}
