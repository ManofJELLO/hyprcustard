import QtQuick

// The keyboard layout's short name, only while there is more than one to
// switch between. A click goes to the next, a right-click back.
Module {
    id: kb

    visible: shown && Keyboard.several
    text: Keyboard.code
    tooltip: Keyboard.name + "\nClick for the next layout, right-click for the one before"

    buttons: Qt.LeftButton | Qt.RightButton
    onClicked: mouse => Keyboard.next(mouse.button === Qt.RightButton)
}
