import QtQuick
import QtQuick.Layouts
import dev.hyprcustard.gui

// The look the whole desktop shares, and looks saved to come back to.
Item {
    id: page

    TabRow {
        id: tabs
        anchors { left: parent.left; right: parent.right; top: parent.top }
        labels: ["Your look", "Saved themes"]
    }

    // A tab's cards scroll under the buttons, so they are cut there. The cut
    // reaches out to the page's other edges, to leave the shadows whole.
    Item {
        anchors {
            fill: parent
            topMargin: tabs.height + Theme.gap
            leftMargin: -Theme.pageMargin
            rightMargin: -Theme.pageMargin
            bottomMargin: -Theme.pageMargin
        }
        clip: true

        StackLayout {
            anchors {
                fill: parent
                topMargin: Theme.gap
                leftMargin: Theme.pageMargin
                rightMargin: Theme.pageMargin
                bottomMargin: Theme.pageMargin
            }
            currentIndex: tabs.current

            LazyPage { YourLookTab {} }
            LazyPage { SavedThemesTab {} }
        }
    }
}
