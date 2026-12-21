import QtQuick
import QtQuick.Layouts
import dev.hyprcustard.gui

// Which shaders windows and layers wear, and what that writes: everything
// HyprWindowShade does besides the shader files themselves.
Item {
    id: page

    TabRow {
        id: tabs
        anchors { left: parent.left; right: parent.right; top: parent.top }
        labels: ["Windows", "Layers", "Borders", "What gets written"]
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

            LazyPage { RulesPage {} }
            LazyPage { LayersPage {} }
            LazyPage { BordersPage {} }
            LazyPage { PreviewPage {} }
        }
    }
}
