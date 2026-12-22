use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() {
    let files = [
        "qml/Main.qml",
        "qml/components/AnimationDemo.qml",
        "qml/components/Badge.qml",
        "qml/components/ButtonRow.qml",
        "qml/components/Caret.qml",
        "qml/components/Choice.qml",
        "qml/components/Card.qml",
        "qml/components/ColorButton.qml",
        "qml/components/ConfirmDialog.qml",
        "qml/components/CurveEditor.qml",
        "qml/components/Dropdown.qml",
        "qml/components/DropdownList.qml",
        "qml/components/EmptyState.qml",
        "qml/components/FieldRow.qml",
        "qml/components/FitText.qml",
        "qml/components/Inset.qml",
        "qml/components/LabeledSlider.qml",
        "qml/components/LazyPage.qml",
        "qml/components/Mark.qml",
        "qml/components/OpacityNote.qml",
        "qml/components/LineEdit.qml",
        "qml/components/PageScroll.qml",
        "qml/components/PasswordDialog.qml",
        "qml/components/PartsDialog.qml",
        "qml/components/PillButton.qml",
        "qml/components/Raised.qml",
        "qml/components/RowFace.qml",
        "qml/components/SaveNote.qml",
        "qml/components/ShaderPicker.qml",
        "qml/components/ShaderPreview.qml",
        "qml/components/TabRow.qml",
        "qml/components/Tip.qml",
        "qml/components/ThemePreview.qml",
        "qml/components/KeepDialog.qml",
        "qml/components/LockSketch.qml",
        "qml/components/ScreenMap.qml",
        "qml/components/SetupNote.qml",
        "qml/components/Toast.qml",
        "qml/components/Toggle.qml",
        "qml/components/WhenNeeded.qml",
        "qml/pages/ActionEditor.qml",
        "qml/pages/AnimationPage.qml",
        "qml/pages/AppsPage.qml",
        "qml/pages/BarPage.qml",
        "qml/pages/BindsPage.qml",
        "qml/pages/DesktopKeysCard.qml",
        "qml/pages/ColorsPage.qml",
        "qml/pages/DisplaysPage.qml",
        "qml/pages/SoundPage.qml",
        "qml/pages/TimePage.qml",
        "qml/pages/EffectsPage.qml",
        "qml/pages/FontsCard.qml",
        "qml/pages/FscPage.qml",
        "qml/pages/IconsPage.qml",
        "qml/pages/InputPage.qml",
        "qml/pages/WallpaperPage.qml",
        "qml/pages/LayersPage.qml",
        "qml/pages/BordersPage.qml",
        "qml/pages/LockPage.qml",
        "qml/pages/LookOptionRow.qml",
        "qml/pages/LookPage.qml",
        "qml/pages/LookRulesPage.qml",
        "qml/pages/ParamEditor.qml",
        "qml/pages/PluginCard.qml",
        "qml/pages/PluginsPage.qml",
        "qml/pages/TitleBarsPage.qml",
        "qml/pages/NotificationsPage.qml",
        "qml/pages/OpacityCard.qml",
        "qml/pages/OverviewPage.qml",
        "qml/pages/PreviewPage.qml",
        "qml/pages/RulesPage.qml",
        "qml/pages/SettingsPage.qml",
        "qml/pages/ShadersPage.qml",
        "qml/pages/SavedThemesTab.qml",
        "qml/pages/ThemesPage.qml",
        "qml/pages/ToolkitsPage.qml",
        "qml/pages/YourLookTab.qml",
    ];

    let module = QmlModule::new("dev.hyprcustard.gui")
        // Theme and App are QML singletons: every component reads colors and
        // state from them rather than having them threaded down by hand.
        .qml_file(QmlFile::from("qml/Theme.qml").singleton(true))
        .qml_file(QmlFile::from("qml/App.qml").singleton(true))
        .qml_files(files);

    CxxQtBuilder::new_qml_module(module)
        .qt_module("Quick")
        .qt_module("QuickControls2")
        // Only for the Qt preview, drawn in a child process (src/render.rs).
        .qt_module("Widgets")
        .cpp_file("src/qt_preview.cpp")
        // The window's alpha channel, for the acrylic style (src/main.rs).
        .cpp_file("src/window.cpp")
        .files(["src/bridge.rs"])
        // PNGs, so the app needs no SVG support to show its own icon. `make
        // icons` renders them from the SVGs beside them. The shader is
        // compiled by `make shaders`, so building needs no qsb.
        .qrc_resources(["icons/hyprcustard.png", "icons/checker.png", "shaders/neu.frag.qsb"])
        .build();
}
