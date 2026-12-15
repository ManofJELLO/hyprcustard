import QtQuick
import dev.hyprcustard.gui

// Under an opacity that is kept in step with the others (the Themes
// page's Opacity card): says that moving it moves them too, so a
// change elsewhere is no surprise. Nothing shows while it is its own.
Text {
    id: note

    // Its id among the shared opacity's members, as session/opacity.rs
    // names them.
    property string member: ""

    readonly property var shared: App.state.opacity || ({})
    readonly property bool follows: note.shared.sync === true
        && (note.shared.members || []).some(m => m.id === note.member && m.follows === true)

    visible: note.follows
    text: "Kept in step with the other opacities: moving this moves them too. "
          + "Opacity on the Themes page sets which."
    wrapMode: Text.WordWrap
    color: Theme.muted
    font.pixelSize: Theme.fontSizeSmall
}
