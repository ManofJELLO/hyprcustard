//! hyprcustard — a desktop you assemble on Hyprland, in Qt Quick.

#![deny(missing_docs)]

pub mod bridge;
pub mod instance;
pub mod render;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

extern "C" {
    /// Gives windows an alpha channel (src/window.cpp).
    fn custard_window_alpha();
}

const HELP: &str = "\
hyprcustard - a desktop you assemble on Hyprland

Usage:
  hyprcustard                 open the app, or the window of the one running
  hyprcustard --print-state   print the whole state document as JSON
  hyprcustard --print-block   print the Lua that would be written
  hyprcustard --update-bar [folder]
                              give the bar this version's files if they are
                              older, and restart it on them; the bar runs
                              this as it starts, naming its folder, and a
                              folder other than the bar's is left alone
  hyprcustard --version       print the version
  hyprcustard --help          print this

custard-watch, installed beside it, keeps the desktop's colors matching the
wallpaper; it is started from the Colors page.
";

fn main() {
    // sudo re-runs this program with `--askpass` when a hyprpm operation needs
    // a password: it asks the window that started the operation, prints the
    // answer, and exits. It must come before anything that would put a second
    // copy of the interface on screen.
    // The socket variable is set only on the process a hyprpm job runs, so
    // anything started underneath one that is us is an askpass call, whether
    // or not the flag survived. Without this, sudo running this executable
    // directly would put a second interface on screen instead of answering.
    let args: Vec<String> = std::env::args().collect();
    let flagged = args.iter().position(|a| a == "--askpass");
    if flagged.is_some() || std::env::var_os("CUSTARD_ASKPASS_SOCKET").is_some() {
        let prompt = match flagged {
            Some(index) => args.get(index + 1).map(String::as_str),
            // sudo passes the prompt as the only argument.
            None => args.get(1).map(String::as_str),
        };
        std::process::exit(custard_core::hyprpm::askpass(prompt.unwrap_or("Password:")));
    }

    // The GTK and Qt page's previews: this program again, started by the app
    // to draw one offscreen and exit. See custard_core::toolkit_themes.
    use custard_core::toolkit_themes::{GTK_PREVIEW_FLAG, QT_PREVIEW_FLAG};
    if let Some(i) = args.iter().position(|a| a == GTK_PREVIEW_FLAG || a == QT_PREVIEW_FLAG) {
        let arg = |n: usize| args.get(i + n).map(String::as_str).unwrap_or("");
        let out = std::path::Path::new(arg(1));
        let done = if args[i] == GTK_PREVIEW_FLAG {
            render::render_gtk(out)
        } else {
            render::render_qt(out, arg(2), arg(3))
        };
        if let Err(e) = done {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }

    // Answered without opening a window, as a packaged binary should: a
    // `--version` that put the interface on screen would be a surprise. An
    // option this does not know is refused for the same reason; Qt's own
    // (`-platform`, `-style`) take one dash and pass through.
    for a in args.iter().skip(1) {
        match a.as_str() {
            "--version" | "-V" => {
                println!("hyprcustard {}", custard_core::VERSION);
                return;
            }
            "--help" | "-h" => {
                print!("{HELP}");
                return;
            }
            // Up to 0.35 this started the app in the tray. A config still has
            // it at login until the window next opens and takes it out, so it
            // leaves quietly rather than putting a window on screen.
            "--tray" => return,
            "--print-state" | "--print-block" | "--update-bar" => {}
            other if other.starts_with("--") => {
                eprintln!("hyprcustard: unknown option {other}; see --help");
                std::process::exit(2);
            }
            _ => {}
        }
    }

    // Someone coming from hyprwindowshade-gui keeps their settings and themes.
    for path in custard_core::paths::adopt_legacy_config() {
        eprintln!(
            "hyprcustard: carried over {} from hyprwindowshade-gui",
            custard_core::paths::contract(&path)
        );
    }

    // `--print-state` loads everything and dumps the state document without
    // starting Qt. Useful for checking what the app sees on a machine where the
    // GUI will not start, and for testing in CI.
    if std::env::args().any(|a| a == "--print-state") {
        let session = custard_core::Session::load();
        println!("{:#}", session.state());
        return;
    }
    // The bar runs this as it starts, so an update reaches it without the
    // window being opened. Only a bar older than this version costs more
    // than a look at its stamp.
    if let Some(i) = args.iter().position(|a| a == "--update-bar") {
        let home = custard_core::paths::apps_config_home();
        // A copy of the bar, or one a test runs, is not this one.
        let ours = |folder: &String| {
            let canon = |p: &std::path::Path| std::fs::canonicalize(p).ok();
            let theirs = canon(std::path::Path::new(folder.trim_end_matches('/')));
            theirs.is_some() && theirs == canon(&custard_core::bar::dir(&home))
        };
        if !args.get(i + 1).is_none_or(ours) || !custard_core::bar::stale(&home) {
            return;
        }
        let mut session = custard_core::Session::load();
        let restart = session.update_bar_files();
        let mut failed = false;
        if restart {
            let done = session.bar_control("bar.restart").and_then(|job| job.run());
            if let Err(e) = done {
                eprintln!("hyprcustard: the bar could not be restarted: {e}");
                failed = true;
            }
        }
        for problem in session.messages() {
            eprintln!("hyprcustard: {problem}");
        }
        if failed {
            std::process::exit(1);
        }
        return;
    }
    if std::env::args().any(|a| a == "--print-block") {
        let session = custard_core::Session::load();
        match session.preview() {
            Ok(text) => println!("{text}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }

    // Every control in this app draws its own background and contents, so the
    // Qt Quick Controls style only decides the few parts Qt still draws — and
    // Basic is the one that does not impose colors of its own on them.
    //
    // This does not stand between the app and the desktop's colors: the
    // palette comes from the platform theme regardless of the style, and the
    // default theme reads it. Overriding this variable changes how those
    // remaining parts are drawn, not what color anything is.
    if std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none() {
        std::env::set_var("QT_QUICK_CONTROLS_STYLE", "Basic");
    }

    // Qt's Wayland text input logs a warning every time focus leaves a text
    // field ("Trying to disable … but 0x0 is focused") — a known Qt quirk,
    // harmless, and noise in the terminal. Off unless the user asks for
    // logging rules of their own.
    if std::env::var_os("QT_LOGGING_RULES").is_none() {
        std::env::set_var("QT_LOGGING_RULES", "qt.qpa.wayland.textinput=false");
    }

    // One copy at a time: a second launch shows the first one's window.
    // Offscreen runs are not the user's copy, and are left out.
    if !instance::offscreen() && instance::another_is_running() {
        return;
    }

    let mut app = QGuiApplication::new();
    if let Some(mut app) = app.as_mut() {
        app.as_mut().set_application_name(&QString::from("hyprcustard"));
        app.set_organization_name(&QString::from("hyprcustard"));
    }

    // The font chosen in Settings. Text items take their family from the
    // application font when they are made and do not follow a later change,
    // so it is set once, here, before the interface is built.
    let (settings, _) = custard_core::settings::Settings::load();
    bridge::qobject::apply_app_font(&QString::from(settings.font.as_str()));

    // Before any window is made: see src/window.cpp.
    // SAFETY: a plain C function with no arguments, called on the GUI
    // thread once the QGuiApplication exists.
    unsafe { custard_window_alpha() };

    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        // Qt 6.5 added `:/qt/qml` to the default import path; on 6.4 the module's
        // own qmldir is never found there, so its QML components resolve as
        // "not a type" while its C++ types still work. Adding it explicitly is a
        // no-op on newer Qt.
        engine.as_mut().add_import_path(&QString::from("qrc:/qt/qml"));

        // Without this, a QML failure leaves an empty process with no window and
        // no explanation.
        engine
            .as_mut()
            .on_object_creation_failed(|_, url| {
                eprintln!(
                    "hyprcustard: the interface failed to load ({}). \
                     Qt Quick Controls may be missing — on Arch that is the \
                     qt6-declarative package.",
                    url
                );
                std::process::exit(1);
            })
            .release();

        let root = std::env::var("CUSTARD_ROOT_QML")
            .unwrap_or_else(|_| "qrc:/qt/qml/dev/hyprcustard/gui/qml/Main.qml".to_string());
        engine.load(&QUrl::from(&root));
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
