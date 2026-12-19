import QtQuick
import QtQuick.Controls.Basic
import dev.hyprcustard.gui

ComboBox {
    id: control

    implicitHeight: Theme.rowHeight
    font.pixelSize: Theme.fontSize

    delegate: ItemDelegate {
        id: item

        required property int index

        width: control.width
        highlighted: control.highlightedIndex === item.index

        contentItem: Text {
            // `textAt` is the only lookup that is right for every model shape,
            // and it is what `displayText` already uses — so the open list and
            // the closed box cannot disagree.
            //
            // Reaching into `modelData` or `model` by hand is not right:
            // assigning a JS array to `model` converts it to a QVariantList,
            // so `Array.isArray` reads back false, and a model of objects then
            // resolves to nothing at all. That looks like a list of blank rows
            // that still select the correct entry.
            text: control.textAt(item.index)
            color: item.highlighted ? Theme.accent : Theme.fg
            font.pixelSize: Theme.fontSize
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
        }
        background: Rectangle {
            color: item.highlighted ? Theme.wash(Theme.accent, 0.16) : "transparent"
            radius: 4
        }
    }

    indicator: Text {
        x: control.width - width - Theme.gap
        y: control.topPadding + (control.availableHeight - height) / 2
        text: "▾"
        color: Theme.muted
        font.pixelSize: Theme.fontSize
    }

    contentItem: Text {
        leftPadding: Theme.gap
        rightPadding: control.indicator.width + Theme.gap
        text: control.displayText
        color: control.enabled ? Theme.fg : Theme.muted
        font.pixelSize: Theme.fontSize
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }

    background: Raised {
        // Down while the list is open, too. Asking `popup.visible` instead
        // would make the list here and now.
        sunk: control.down
        radius: Theme.radiusSmall
        depth: sunk ? Theme.depthInset : Theme.depthSmall
        ring: control.visualFocus
    }

    // Made when it is first opened, as long as nothing here reads it before
    // then, and it is a file of its own: Qt makes a popup with the box if
    // anything in it has an `id`.
    popup: DropdownList {
        box: control
    }
}
