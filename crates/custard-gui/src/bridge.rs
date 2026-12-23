//! The only bridge between QML and the engine.
//!
//! QML sees one singleton, `Backend`, with:
//!
//! * `stateJson` — the whole application state, re-emitted after every change.
//! * `run(command, payloadJson)` — perform a change.
//! * `query(what, payloadJson)` — read something that is not part of the state,
//!   such as the generated Lua preview.
//! * `notify(message, isError)` — a signal for the toast.
//! * a small group of `hyprpm*` members, which are the one thing here that is
//!   not part of the configuration: a long-running external command, its
//!   output, and the password it asks for.
//!
//! Keeping the surface this small means the UI holds no configuration logic,
//! and the engine stays testable without Qt.

/// The CXX-Qt bridge definition.
#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        /// An alias to the QString type.
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "C++" {
        include!("custard-gui/cpp/appfont.h");

        /// Set the application font's family; empty for the system's.
        #[namespace = "hyprcustard"]
        #[rust_name = "apply_app_font"]
        fn set_app_font(family: &QString);

        /// The family of the font Qt started with.
        #[namespace = "hyprcustard"]
        #[rust_name = "startup_font_family"]
        fn system_font_family() -> QString;

        /// The family chosen in Settings when the app started.
        #[namespace = "hyprcustard"]
        #[rust_name = "startup_app_font_family"]
        fn startup_app_font() -> QString;

        /// The family for code-like text.
        #[namespace = "hyprcustard"]
        #[rust_name = "mono_family"]
        fn app_mono_family() -> QString;

        /// The installed monospaced families, one per line.
        #[namespace = "hyprcustard"]
        #[rust_name = "fixed_pitch_families"]
        fn fixed_families() -> QString;
    }

    extern "RustQt" {
        /// The singleton QML talks to.
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(QString, state_json, cxx_name = "stateJson")]
        #[qproperty(bool, ready)]
        #[qproperty(QString, shot_dir, cxx_name = "shotDir")]
        #[qproperty(bool, hyprpm_busy, cxx_name = "hyprpmBusy")]
        #[qproperty(QString, hyprpm_label, cxx_name = "hyprpmLabel")]
        #[qproperty(QString, job_owner, cxx_name = "jobOwner")]
        #[qproperty(bool, preview_busy, cxx_name = "previewBusy")]
        #[qproperty(bool, preview_running, cxx_name = "previewRunning")]
        #[qproperty(QString, preview_shader, cxx_name = "previewShader")]
        type Backend = super::BackendRust;
    }

    extern "RustQt" {
        /// Emitted after a command, for the status toast.
        #[qsignal]
        #[cxx_name = "notify"]
        fn notify(self: Pin<&mut Backend>, message: &QString, is_error: bool);

        /// A later launch asked for the window.
        #[qsignal]
        #[cxx_name = "showRequested"]
        fn show_requested(self: Pin<&mut Backend>);

        /// A wallpaper's preview has been made.
        #[qsignal]
        #[cxx_name = "wallpaperThumbReady"]
        fn wallpaper_thumb_ready(self: Pin<&mut Backend>, file: &QString, thumb: &QString);

        /// A GTK or Qt theme's preview is drawn: `request` is the payload
        /// `toolkitPreview` was given, `path` the PNG, or `error` why not.
        #[qsignal]
        #[cxx_name = "toolkitPreviewReady"]
        fn toolkit_preview_ready(
            self: Pin<&mut Backend>,
            request: &QString,
            path: &QString,
            error: &QString,
        );

        /// A frame of the running preview is grabbed, at `url`, which is
        /// another each time so QML can defeat its own image cache.
        #[qsignal]
        #[cxx_name = "previewFrameReady"]
        fn preview_frame_ready(self: Pin<&mut Backend>, url: &QString);

        /// One line of output from the running hyprpm operation.
        ///
        /// `transient` marks a progress bar redrawn in place: it should
        /// replace the line before it rather than pile up under it.
        #[qsignal]
        #[cxx_name = "hyprpmOutput"]
        fn hyprpm_output(self: Pin<&mut Backend>, line: &QString, transient: bool);

        /// An operation has started; the argument is what to call it.
        #[qsignal]
        #[cxx_name = "hyprpmStarted"]
        fn hyprpm_started(self: Pin<&mut Backend>, label: &QString);

        /// An operation has ended.
        #[qsignal]
        #[cxx_name = "hyprpmFinished"]
        fn hyprpm_finished(self: Pin<&mut Backend>, ok: bool, message: &QString);

        /// sudo is asking for the password. `retry` means the last one was wrong.
        #[qsignal]
        #[cxx_name = "hyprpmPasswordRequested"]
        fn hyprpm_password_requested(self: Pin<&mut Backend>, prompt: &QString, retry: bool);
    }

    extern "RustQt" {
        /// Run a command. `payload` is a JSON object, or empty for none.
        #[qinvokable]
        #[cxx_name = "run"]
        fn run(self: Pin<&mut Backend>, command: &QString, payload: &QString);

        /// Read something that is not part of `stateJson`.
        ///
        /// `what` is one of `preview`, `importPreview`, `shaderSource`,
        /// `state`. Returns JSON, or plain text for `preview` and
        /// `shaderSource`. An error comes back as `{"error": "..."}`.
        #[qinvokable]
        #[cxx_name = "query"]
        fn query(self: &Backend, what: &QString, payload: &QString) -> QString;

        /// Re-read the shader directory and the live compositor state.
        #[qinvokable]
        #[cxx_name = "refresh"]
        fn refresh(self: Pin<&mut Backend>);

        /// The system's font family: the one Qt started with.
        #[qinvokable]
        #[cxx_name = "systemFontFamily"]
        fn system_font_family(self: &Backend) -> QString;

        /// The font chosen in Settings when the app started; empty for the
        /// system's. A different one now needs a restart to show.
        #[qinvokable]
        #[cxx_name = "startupAppFont"]
        fn startup_app_font(self: &Backend) -> QString;

        /// The family code, paths and values are drawn in.
        #[qinvokable]
        #[cxx_name = "monoFamily"]
        fn mono_family(self: &Backend) -> QString;

        /// The installed monospaced families, one per line.
        #[qinvokable]
        #[cxx_name = "monoFamilies"]
        fn mono_families(self: &Backend) -> QString;

        /// Start a new copy of the app once this one has exited. The caller
        /// quits.
        #[qinvokable]
        #[cxx_name = "restartAfterExit"]
        fn restart_after_exit(self: &Backend) -> bool;

        #[qinvokable]
        #[cxx_name = "lookTry"]
        fn look_try(self: &Backend, key: &QString, value: &QString) -> QString;

        /// Ask the compositor what is on screen, on a background thread.
        ///
        /// Returns immediately; `stateJson` updates when the answer arrives.
        #[qinvokable]
        #[cxx_name = "refreshLive"]
        fn refresh_live(self: Pin<&mut Backend>);

        /// Build the Colors page's scheme on a background thread, if it
        /// needs building. Reading a wallpaper runs ffmpeg, which takes a
        /// moment; the state says `building` meanwhile.
        #[qinvokable]
        #[cxx_name = "colorsBuild"]
        fn colors_build(self: Pin<&mut Backend>);

        /// Look at what is on the desktop's background, on a thread. The
        /// Wallpaper page's state fills in when it is done.
        #[qinvokable]
        #[cxx_name = "wallpaperScan"]
        fn wallpaper_scan(self: Pin<&mut Backend>);

        /// Make the still of the wallpaper the lock screen shows, if the
        /// wallpaper changed, on a thread. The state has it when it is done.
        #[qinvokable]
        #[cxx_name = "lockPicture"]
        fn lock_picture(self: Pin<&mut Backend>);

        /// Change the time zone, network time, the hardware clock or the
        /// time: one of `{"timezone"}`, `{"ntp"}`, `{"localRtc"}` or
        /// `{"time"}`. Runs on a thread, as the polkit agent asks for a
        /// password meanwhile; the state says `time.busy` until it is done.
        #[qinvokable]
        #[cxx_name = "timeSet"]
        fn time_set(self: Pin<&mut Backend>, payload: &QString);

        /// Put a wallpaper up: `{"path": ..., "monitor": ...}`, an empty
        /// monitor meaning all of them. Returns at once; the toast says how
        /// it went.
        #[qinvokable]
        #[cxx_name = "wallpaperSet"]
        fn wallpaper_set(self: Pin<&mut Backend>, payload: &QString);

        /// Start, stop, restart or remove hyprcustard's bar: `start`,
        /// `stop`, `restart` or `remove`. Returns at once; the bar's state
        /// says `busy` until it has really started or stopped, then the
        /// toast says how it went.
        #[qinvokable]
        #[cxx_name = "barControl"]
        fn bar_control(self: Pin<&mut Backend>, op: &QString);

        /// Draw a GTK or Qt theme's preview, `{"kind": "gtk"|"qt", "theme":
        /// ..., "recolor": bool}`, on a thread. `toolkitPreviewReady` comes
        /// with the same payload when it is done, at once if it was drawn
        /// before.
        #[qinvokable]
        #[cxx_name = "toolkitPreview"]
        fn toolkit_preview(self: Pin<&mut Backend>, payload: &QString);

        /// Make the previews missing for these files (a JSON array of
        /// paths), in order, replacing any previous request.
        /// `wallpaperThumbReady` comes for each one.
        #[qinvokable]
        #[cxx_name = "wallpaperThumbs"]
        fn wallpaper_thumbs(self: Pin<&mut Backend>, files: &QString);

        /// Start a hyprpm operation: `add`, `remove`, `enable`, `disable`,
        /// `update` or `reload`. `argument` is the URL or plugin name the
        /// first four need, and is ignored by the others.
        ///
        /// Returns at once. Everything it does arrives as `hyprpmOutput`,
        /// `hyprpmPasswordRequested` and `hyprpmFinished`.
        #[qinvokable]
        #[cxx_name = "hyprpmRun"]
        fn hyprpm_run(self: Pin<&mut Backend>, op: &QString, argument: &QString);

        /// Answer the password prompt.
        #[qinvokable]
        #[cxx_name = "hyprpmAnswerPassword"]
        fn hyprpm_answer_password(self: Pin<&mut Backend>, password: &QString);

        /// Refuse the password prompt, which ends the operation.
        #[qinvokable]
        #[cxx_name = "hyprpmCancelPassword"]
        fn hyprpm_cancel_password(self: Pin<&mut Backend>);

        /// Stop the running operation.
        #[qinvokable]
        #[cxx_name = "hyprpmCancel"]
        fn hyprpm_cancel(self: Pin<&mut Backend>);

        /// What hyprpm has installed, as JSON.
        #[qinvokable]
        #[cxx_name = "hyprpmStatus"]
        fn hyprpm_status(self: &Backend) -> QString;

        /// Run the operation in a terminal emulator instead of in this window.
        #[qinvokable]
        #[cxx_name = "hyprpmOpenTerminal"]
        fn hyprpm_open_terminal(self: Pin<&mut Backend>, op: &QString, argument: &QString);

        /// Start a Fishsticks & Custard job: `install`, `remove`, `models` or
        /// `selftest`. It reports through the same signals as a hyprpm
        /// operation, with `jobOwner` set to `fsc`.
        #[qinvokable]
        #[cxx_name = "fscRun"]
        fn fsc_run(self: Pin<&mut Backend>, op: &QString);
    }

    extern "RustQt" {
        /// Start previewing one shader at the given pane size.
        ///
        /// Returns at once: a compositor takes a few seconds to come up, so the
        /// work is on a thread and `previewRunning` says when it is ready.
        ///
        /// `background` is the pane's own color, as `#rrggbb`: the preview
        /// clears to it so the window appears to float on the app rather than
        /// on a desktop of its own. It comes from QML because under the system
        /// theme the real palette is Qt's, not the engine's.
        #[qinvokable]
        #[cxx_name = "previewStart"]
        fn preview_start(
            self: Pin<&mut Backend>,
            path: &QString,
            width: i32,
            height: i32,
            background: &QString,
            desktop_backdrop: bool,
        );

        /// Tear the preview down.
        #[qinvokable]
        #[cxx_name = "previewStop"]
        fn preview_stop(self: Pin<&mut Backend>);

        /// Push the shader's staged source into the running preview.
        ///
        /// Cheap — one file write — because the plugin notices the mtime and
        /// reloads by itself. This is what makes a slider live.
        #[qinvokable]
        #[cxx_name = "previewUpdate"]
        fn preview_update(self: Pin<&mut Backend>, path: &QString);

        /// Grab the current frame. Returns at once; `previewFrameReady`
        /// comes with it. Asking again before then does nothing.
        #[qinvokable]
        #[cxx_name = "previewFrame"]
        fn preview_frame(self: Pin<&mut Backend>);
    }

    impl cxx_qt::Initialize for Backend {}

    // Lets `qt_thread()` hand a background thread a way back onto the Qt event
    // loop, which is the only thread allowed to touch the session or the
    // properties QML is bound to.
    impl cxx_qt::Threading for Backend {}
}

use core::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use custard_core::hyprpm;
use custard_core::preview::Preview;
use custard_core::Session;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use serde_json::{json, Value};

/// A `#rrggbb` from QML as a plain 24-bit number.
///
/// Anything unreadable falls back to a dark gray, which is wrong but visible —
/// the alternative is refusing to preview over a color.
fn parse_hex_rgb(text: &str) -> u32 {
    u32::from_str_radix(text.trim().trim_start_matches('#'), 16)
        .map(|v| v & 0x00ff_ffff)
        .unwrap_or(0x1e_1e1e)
}

/// How long the demo window stays open before closing again.
///
/// Long enough to look at the steady state, short enough that the open and
/// close — which is all an animation shader ever is — come round again soon.
const HOLD_SECS: f32 = 10.0;

/// How long the preview may go without a frame before it is given up.
const PREVIEW_PATIENCE: Duration = Duration::from_secs(3);

/// The Rust side of the singleton.
#[derive(Default)]
pub struct BackendRust {
    state_json: QString,
    /// Set from CUSTARD_SHOT_DIR. When non-empty the UI renders each page to a PNG
    /// there and quits — a development aid for checking layout without a
    /// compositor, and the only thing in this file that is not about the config.
    shot_dir: QString,
    ready: bool,
    session: Option<Session>,
    /// True while a background probe is out.
    ///
    /// The timer fires every five seconds; if `hyprctl` ever takes longer than
    /// that, threads would pile up behind it.
    probing: bool,
    /// True while a hyprpm operation is running.
    hyprpm_busy: bool,
    /// What that operation is called, for the header.
    hyprpm_label: QString,
    /// Which page started it: `hyprpm` or `fsc`. Each shows only its own.
    job_owner: QString,
    /// The running operation, kept so it can be answered and canceled.
    hyprpm_job: Option<hyprpm::Job>,

    /// The preview compositor, if one is up.
    ///
    /// Behind a mutex because starting one takes seconds and so happens on a
    /// thread, while frames are grabbed from the Qt thread in between.
    preview: Arc<Mutex<Preview>>,
    /// True while a preview is starting or stopping.
    preview_busy: bool,
    /// True once it is up.
    preview_running: bool,
    /// Which shader it is showing.
    preview_shader: QString,
    /// Bumped per frame, so QML sees a new URL each time.
    preview_frames: u64,
    /// Bumped by each start and stop, so what comes back late from the one
    /// before, a frame or the start itself, is dropped.
    preview_run: Arc<AtomicU64>,
    /// True while a frame is being grabbed.
    preview_grabbing: bool,
    /// When frames stopped coming, while they do not.
    preview_missing: Option<Instant>,

    /// True while the Wallpaper page's scan is out.
    wall_scanning: bool,
    /// Set to stop the running preview maker, when a new list replaces it.
    thumbs_stop: Arc<AtomicBool>,
}

impl cxx_qt::Initialize for qobject::Backend {
    /// Load everything once the QObject exists.
    fn initialize(mut self: Pin<&mut Self>) {
        let shot_dir = std::env::var("CUSTARD_SHOT_DIR").unwrap_or_default();
        self.as_mut().set_shot_dir(QString::from(&shot_dir));

        let thread = self.qt_thread();
        crate::instance::serve(move || thread.queue(|backend| backend.show_requested()).is_ok());

        let mut session = Session::load();
        session.update_titlebar_style();
        // Edits to the Hyprland config, so not from a screenshot run.
        let mut restart_bar = false;
        if !crate::instance::offscreen() {
            restart_bar = session.update_bar_files();
            session.retire_autostart();
            session.update_own_blocks();
        }
        let problems = session.messages();
        self.as_mut().rust_mut().session = Some(session);
        self.as_mut().push_state();
        self.as_mut().set_ready(true);
        // A bar running the files just replaced starts again on them, without
        // a word unless it fails.
        if restart_bar {
            self.as_mut().run_bar_control("restart", true);
        }

        for problem in problems {
            let msg = QString::from(&problem);
            self.as_mut().notify(&msg, true);
        }
    }
}

impl qobject::Backend {
    fn system_font_family(&self) -> QString {
        qobject::startup_font_family()
    }

    fn startup_app_font(&self) -> QString {
        qobject::startup_app_font_family()
    }

    fn mono_family(&self) -> QString {
        qobject::mono_family()
    }

    fn mono_families(&self) -> QString {
        qobject::fixed_pitch_families()
    }

    fn restart_after_exit(&self) -> bool {
        crate::instance::restart_after_exit()
    }

    /// Run a command and push the new state.
    pub fn run(mut self: Pin<&mut Self>, command: &QString, payload: &QString) {
        let command = command.to_string();
        let payload = parse_payload(&payload.to_string());

        let outcome = match self.as_mut().rust_mut().session.as_mut() {
            Some(session) => session.command(&command, &payload),
            None => Err(custard_core::Error::other("the backend is still starting up")),
        };

        self.as_mut().push_state();

        // A change of color choices leaves the page's scheme out of date.
        if command.starts_with("colors.") {
            self.as_mut().colors_build();
        }

        match outcome {
            Ok(Some(message)) => {
                let m = QString::from(&message);
                self.as_mut().notify(&m, false);
            }
            Ok(None) => {}
            Err(e) => {
                let m = QString::from(&e.to_string());
                self.as_mut().notify(&m, true);
            }
        }

        // A theme with a wallpaper: putting it up is a job of its own.
        let wall = self.as_mut().rust_mut().session.as_mut().and_then(|s| s.take_theme_wallpaper());
        if let Some(wall) = wall {
            self.as_mut().wallpaper_set(&QString::from(&wall.to_string()));
        }
    }

    /// Answer a read-only question.
    pub fn query(&self, what: &QString, payload: &QString) -> QString {
        let Some(session) = self.rust().session.as_ref() else {
            return QString::from("{}");
        };
        let what = what.to_string();
        let payload = parse_payload(&payload.to_string());

        let answer: Result<String, String> = match what.as_str() {
            "state" => Ok(session.state().to_string()),
            "preview" => session.preview().map_err(|e| e.to_string()),
            "presetConflicts" => session
                .preset_conflicts(&payload)
                .map(|v| json!(v).to_string())
                .map_err(|e| e.to_string()),
            "presetParts" => {
                session.preset_parts(&payload).map(|v| v.to_string()).map_err(|e| e.to_string())
            }
            "importPreview" => {
                session.import_preview().map(|v| v.to_string()).map_err(|e| e.to_string())
            }
            "displayLanding" => Ok(session.display_landing(&payload).to_string()),
            "wallpaperLibrary" => Ok(session.wall_library().to_string()),
            // The system's keyboard layouts: large and fixed, so asked for
            // once by the Input page rather than sent with every state.
            "xkb" => Ok(json!(custard_core::xkb::catalog()).to_string()),
            "shaderSource" => payload
                .get("path")
                .and_then(Value::as_str)
                .ok_or_else(|| "no shader path given".to_string())
                .and_then(|p| {
                    custard_core::paths::read_to_string(&custard_core::paths::expand(p))
                        .map_err(|e| e.to_string())
                }),
            other => Err(format!("unknown query `{other}`")),
        };

        match answer {
            Ok(text) => QString::from(&text),
            Err(e) => QString::from(&json!({ "error": e }).to_string()),
        }
    }

    /// Show a look value on the desktop while a control is still moving.
    ///
    /// Stores nothing and pushes no state — it runs for every step of a drag,
    /// and the whole state document is far too much to rebuild that often.
    /// Returns an empty string, or the reason it did not take.
    pub fn look_try(&self, key: &QString, value: &QString) -> QString {
        let Some(session) = self.rust().session.as_ref() else {
            return QString::from("");
        };
        let value: Value = serde_json::from_str(&value.to_string()).unwrap_or(Value::Null);
        match session.try_look(&key.to_string(), &value) {
            Ok(()) => QString::from(""),
            Err(e) => QString::from(&e.to_string()),
        }
    }

    /// Re-read the shader directory and the compositor state.
    ///
    /// The directory scan is local and quick, so it happens here; the
    /// compositor probe is not, so it goes to a thread.
    pub fn refresh(mut self: Pin<&mut Self>) {
        if let Some(session) = self.as_mut().rust_mut().session.as_mut() {
            session.rescan_shaders();
            session.rescan_desktop();
            session.refresh_desk();
        }
        self.as_mut().push_state();
        self.refresh_live();
    }

    /// Probe the compositor on a background thread.
    pub fn refresh_live(mut self: Pin<&mut Self>) {
        if self.as_ref().rust().probing {
            return;
        }
        self.as_mut().rust_mut().probing = true;

        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let live = custard_core::session::probe_live();
            // The queue fails only if the QObject is already gone, which on
            // the way out is exactly the right time to drop the answer.
            let _ = thread.queue(move |mut backend| {
                backend.as_mut().rust_mut().probing = false;
                if let Some(session) = backend.as_mut().rust_mut().session.as_mut() {
                    session.set_live(live);
                }
                backend.push_state();
            });
        });
    }

    /// Build the Colors page's scheme away from the Qt thread.
    pub fn colors_build(mut self: Pin<&mut Self>) {
        let job = {
            let mut rust = self.as_mut().rust_mut();
            match rust.session.as_mut() {
                Some(session) if session.colors_need_build() => {
                    session.colors_building = true;
                    Some(session.colors_job())
                }
                _ => None,
            }
        };
        let Some((settings, palettes)) = job else { return };
        self.as_mut().push_state();

        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let result =
                custard_core::colors::build(&settings, &palettes).map_err(|e| e.to_string());
            let _ = thread.queue(move |mut backend| {
                if let Some(session) = backend.as_mut().rust_mut().session.as_mut() {
                    session.set_colors_built(&settings, result);
                }
                backend.as_mut().push_state();
                // The choices changed while it ran, so it was dropped: go
                // again for what is asked for now.
                backend.colors_build();
            });
        });
    }

    /// Scan the desktop's background away from the Qt thread.
    pub fn wallpaper_scan(mut self: Pin<&mut Self>) {
        if self.as_ref().rust().wall_scanning {
            return;
        }
        self.as_mut().rust_mut().wall_scanning = true;
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let scan = custard_core::walls::scan();
            let _ = thread.queue(move |mut backend| {
                backend.as_mut().rust_mut().wall_scanning = false;
                if let Some(session) = backend.as_mut().rust_mut().session.as_mut() {
                    session.set_wall_scan(scan);
                }
                backend.push_state();
            });
        });
    }

    /// Make the lock screen's picture on a thread: ffmpeg reads the
    /// wallpaper.
    pub fn lock_picture(self: Pin<&mut Self>) {
        let Some(main) = self.as_ref().rust().session.as_ref().map(|s| s.lock_monitor()) else {
            return;
        };
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            // Without one the page shows the color, as the lock screen does.
            if custard_core::lock::make_pictures(&main).unwrap_or(false) {
                let _ = thread.queue(move |mut backend| {
                    if let Some(session) = backend.as_mut().rust_mut().session.as_mut() {
                        session.refresh_desk();
                    }
                    backend.push_state();
                });
            }
        });
    }

    /// Make a Date and time change on a thread, then read timedated again.
    pub fn time_set(mut self: Pin<&mut Self>, payload: &QString) {
        let payload = parse_payload(&payload.to_string());
        let change = match self.as_mut().rust_mut().session.as_mut() {
            Some(session) => session.time_change(&payload),
            None => Err(custard_core::Error::other("the backend is still starting up")),
        };
        let change = match change {
            Ok(change) => change,
            Err(e) => {
                self.as_mut().notify(&QString::from(&e.to_string()), true);
                return;
            }
        };
        self.as_mut().push_state();
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let outcome = custard_core::datetime::apply(&change);
            let _ = thread.queue(move |mut backend| {
                let result = match backend.as_mut().rust_mut().session.as_mut() {
                    Some(session) => session.time_done(outcome),
                    None => Ok(None),
                };
                backend.as_mut().push_state();
                match result {
                    Ok(Some(m)) => backend.as_mut().notify(&QString::from(&m), false),
                    Ok(None) => {}
                    Err(e) => backend.as_mut().notify(&QString::from(&e.to_string()), true),
                }
            });
        });
    }

    /// Put a wallpaper up on a thread, then hand the result back.
    pub fn wallpaper_set(mut self: Pin<&mut Self>, payload: &QString) {
        let payload = parse_payload(&payload.to_string());
        let job = match self.as_mut().rust_mut().session.as_mut() {
            Some(session) => session.wall_job(&payload),
            None => Err(custard_core::Error::other("the backend is still starting up")),
        };
        let job = match job {
            Ok(job) => job,
            Err(e) => {
                let m = QString::from(&e.to_string());
                self.as_mut().notify(&m, true);
                return;
            }
        };
        self.as_mut().push_state();
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let outcome = job.run();
            let _ = thread.queue(move |mut backend| {
                let result = match backend.as_mut().rust_mut().session.as_mut() {
                    Some(session) => session.wall_done(&job, outcome),
                    None => Ok(None),
                };
                backend.as_mut().push_state();
                match result {
                    Ok(Some(m)) => backend.as_mut().notify(&QString::from(&m), false),
                    Ok(None) => {}
                    Err(e) => backend.as_mut().notify(&QString::from(&e.to_string()), true),
                }
            });
        });
    }

    /// Make the bar start or stop away from the Qt thread: each waits for
    /// Quickshell to really appear or go.
    pub fn bar_control(self: Pin<&mut Self>, op: &QString) {
        self.run_bar_control(&op.to_string(), false);
    }

    /// Start, stop, restart or remove the bar on a thread. `quiet` keeps
    /// back the message that it worked; a failure is always told.
    fn run_bar_control(mut self: Pin<&mut Self>, op: &str, quiet: bool) {
        let name = format!("bar.{op}");
        let job = match self.as_mut().rust_mut().session.as_mut() {
            Some(session) => session.bar_control(&name),
            None => Err(custard_core::Error::other("the backend is still starting up")),
        };
        let job = match job {
            Ok(job) => job,
            Err(e) => {
                let m = QString::from(&e.to_string());
                self.as_mut().notify(&m, true);
                return;
            }
        };
        // The page shows it is busy.
        self.as_mut().push_state();
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let outcome = job.run();
            let _ = thread.queue(move |mut backend| {
                let result = match backend.as_mut().rust_mut().session.as_mut() {
                    Some(session) => session.bar_control_done(&job, outcome),
                    None => Ok(None),
                };
                backend.as_mut().push_state();
                match result {
                    Ok(Some(m)) if !quiet => backend.as_mut().notify(&QString::from(&m), false),
                    Ok(_) => {}
                    Err(e) => backend.as_mut().notify(&QString::from(&e.to_string()), true),
                }
            });
        });
    }

    /// Draw a theme's preview away from the Qt thread: in a child process
    /// of this program, which is the renderer as well as the app.
    pub fn toolkit_preview(mut self: Pin<&mut Self>, payload: &QString) {
        let request = payload.clone();
        let job = match self.rust().session.as_ref() {
            Some(s) => s.toolkit_preview_job(&parse_payload(&payload.to_string())),
            None => Err(custard_core::Error::other("the backend is still starting up")),
        };
        let job = match job {
            Ok(job) if job.ready() => {
                let path = QString::from(&job.out.to_string_lossy().into_owned());
                self.as_mut().toolkit_preview_ready(&request, &path, &QString::default());
                return;
            }
            Ok(job) => job,
            Err(e) => {
                let e = QString::from(&e.to_string());
                self.as_mut().toolkit_preview_ready(&request, &QString::default(), &e);
                return;
            }
        };
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let program = std::env::current_exe().unwrap_or_else(|_| "hyprcustard".into());
            let (path, error) = match job.run(&program) {
                Ok(p) => (p.to_string_lossy().into_owned(), String::new()),
                Err(e) => (String::new(), e.to_string()),
            };
            let _ = thread.queue(move |backend| {
                backend.toolkit_preview_ready(
                    &request,
                    &QString::from(&path),
                    &QString::from(&error),
                );
            });
        });
    }

    /// Make previews on a thread pool, one signal per finished file.
    pub fn wallpaper_thumbs(mut self: Pin<&mut Self>, files: &QString) {
        let files: Vec<std::path::PathBuf> =
            serde_json::from_str::<Vec<String>>(&files.to_string())
                .unwrap_or_default()
                .into_iter()
                .map(std::path::PathBuf::from)
                .collect();
        // Stop the last batch; it is for a list no longer on screen.
        self.as_ref().rust().thumbs_stop.store(true, Ordering::Relaxed);
        let stop = Arc::new(AtomicBool::new(false));
        self.as_mut().rust_mut().thumbs_stop = Arc::clone(&stop);
        if files.is_empty() || !custard_core::colors::extract::have_ffmpeg() {
            return;
        }
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            custard_core::walls::thumbs::make_all(&files, &stop, |file, thumb| {
                let file = QString::from(&file.to_string_lossy().into_owned());
                let thumb = QString::from(&thumb.to_string_lossy().into_owned());
                let _ = thread.queue(move |backend| {
                    backend.wallpaper_thumb_ready(&file, &thumb);
                });
            });
        });
    }

    // -----------------------------------------------------------------------
    // Preview
    //
    // A second Hyprland with the plugin loaded in it. Like hyprpm this is a
    // child process rather than a Session command, but unlike hyprpm it is
    // long-lived and answers questions while it runs, so the handle lives here
    // behind a mutex.
    // -----------------------------------------------------------------------

    /// Start previewing a shader.
    pub fn preview_start(
        mut self: Pin<&mut Self>,
        path: &QString,
        width: i32,
        height: i32,
        background: &QString,
        desktop_backdrop: bool,
    ) {
        if self.as_ref().rust().preview_busy {
            return;
        }

        let path = path.to_string();
        let size = (width.max(1) as u32, height.max(1) as u32);
        let background = parse_hex_rgb(&background.to_string());

        // Built here, on the Qt thread, because only the session knows what is
        // staged — and the session must not be touched from the worker.
        let request = match self.as_mut().rust_mut().session.as_ref() {
            Some(session) => {
                session.preview_request(&path, size, HOLD_SECS, background, desktop_backdrop)
            }
            None => Err(custard_core::Error::other("the backend is still starting up")),
        };
        let request = match request {
            Ok(request) => request,
            Err(e) => {
                let m = QString::from(&e.to_string());
                self.as_mut().notify(&m, true);
                return;
            }
        };

        self.as_mut().set_preview_busy(true);
        let latest = Arc::clone(&self.as_ref().rust().preview_run);
        let run = latest.fetch_add(1, Ordering::SeqCst) + 1;
        let preview = Arc::clone(&self.as_ref().rust().preview);
        let thread = self.qt_thread();

        std::thread::spawn(move || {
            let outcome = preview.lock().map_err(|_| "the preview is wedged".to_string()).and_then(
                |mut preview| {
                    // Stopped while this waited or while it was starting: the
                    // stop may have had its turn before this one, so it is
                    // not left to it.
                    let wanted = || run == latest.load(Ordering::SeqCst);
                    if !wanted() {
                        return Ok(());
                    }
                    let started = preview.start(&request).map_err(|e| e.to_string());
                    if !wanted() {
                        preview.stop();
                    }
                    started
                },
            );

            let _ = thread.queue(move |mut backend| {
                backend.as_mut().set_preview_busy(false);
                // Stopped while it was starting, so it is gone: calling it
                // running would leave the page with a preview that is not
                // there.
                if run != latest.load(Ordering::SeqCst) {
                    return;
                }
                match outcome {
                    Ok(()) => {
                        backend.as_mut().rust_mut().preview_missing = None;
                        backend.as_mut().set_preview_running(true);
                        backend.as_mut().set_preview_shader(QString::from(&path));
                    }
                    Err(e) => {
                        backend.as_mut().set_preview_running(false);
                        backend.as_mut().set_preview_shader(QString::from(""));
                        let m = QString::from(&e);
                        backend.as_mut().notify(&m, true);
                    }
                }
            });
        });
    }

    /// Stop the preview.
    pub fn preview_stop(mut self: Pin<&mut Self>) {
        self.as_mut().set_preview_running(false);
        self.as_mut().set_preview_shader(QString::from(""));
        let latest = Arc::clone(&self.as_ref().rust().preview_run);
        let run = latest.fetch_add(1, Ordering::SeqCst) + 1;

        let preview = Arc::clone(&self.as_ref().rust().preview);
        // Killing a compositor and joining the demo loop is quick but not
        // instant, and the window must not freeze on the way out.
        std::thread::spawn(move || {
            if let Ok(mut preview) = preview.lock() {
                // One started since, while this waited, has taken the old one
                // down itself, and is not this stop's to touch.
                if run == latest.load(Ordering::SeqCst) {
                    preview.stop();
                }
            }
        });
    }

    /// Write the shader's staged source into the running preview.
    pub fn preview_update(mut self: Pin<&mut Self>, path: &QString) {
        if !self.as_ref().rust().preview_running {
            return;
        }
        let path = path.to_string();
        let source = match self.as_mut().rust_mut().session.as_ref() {
            Some(session) => session.shader_preview_source(&path),
            None => return,
        };
        let Ok(source) = source else {
            return;
        };

        let preview = Arc::clone(&self.as_ref().rust().preview);
        // try_lock, not lock: this runs on every slider move, and a start still
        // in progress holds the mutex for seconds. A dropped update is nothing
        // — the next one carries the same value.
        let guard = preview.try_lock();
        if let Ok(mut preview) = guard {
            let _ = preview.set_source(&source);
        }
    }

    /// Grab a frame for the pane, away from the Qt thread: a grab is a whole
    /// program run, and one that gets stuck must not take the window with it.
    ///
    /// Asked for on a timer, so with one still out, or the preview busy
    /// starting or stopping, this does nothing; the next tick asks again.
    pub fn preview_frame(mut self: Pin<&mut Self>) {
        let rust = self.as_ref();
        let rust = rust.rust();
        if !rust.preview_running || rust.preview_busy || rust.preview_grabbing {
            return;
        }
        let preview = Arc::clone(&rust.preview);
        let grab = match preview.try_lock() {
            Ok(mut preview) => preview.grab(),
            Err(_) => return,
        };
        let grab = match grab {
            Ok(grab) => grab,
            Err(e) => {
                self.as_mut().preview_stop();
                self.as_mut().notify(&QString::from(&e.to_string()), true);
                return;
            }
        };

        self.as_mut().rust_mut().preview_grabbing = true;
        let run = self.as_ref().rust().preview_run.load(Ordering::SeqCst);
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let grabbed = grab.run();
            let _ = thread.queue(move |mut backend| {
                backend.as_mut().rust_mut().preview_grabbing = false;
                if run != backend.as_ref().rust().preview_run.load(Ordering::SeqCst) {
                    return;
                }
                let path = match grabbed {
                    Ok(path) => path,
                    // One missed frame is nothing. Seconds of them is a
                    // preview that shows no picture, or an old one.
                    Err(e) => {
                        let since = *backend
                            .as_mut()
                            .rust_mut()
                            .preview_missing
                            .get_or_insert_with(Instant::now);
                        if since.elapsed() >= PREVIEW_PATIENCE {
                            backend.as_mut().preview_stop();
                            backend.as_mut().notify(&QString::from(&e.to_string()), true);
                        }
                        return;
                    }
                };
                backend.as_mut().rust_mut().preview_missing = None;
                let n = backend.as_ref().rust().preview_frames.wrapping_add(1);
                backend.as_mut().rust_mut().preview_frames = n;
                let url = QString::from(&format!("file://{}?{n}", path.display()));
                backend.as_mut().preview_frame_ready(&url);
            });
        });
    }

    // -----------------------------------------------------------------------
    // hyprpm
    //
    // The only part of the app that drives something long-running and outside
    // itself. It is deliberately not a `Session` command: it takes minutes,
    // produces output as it goes, and stops halfway to ask for a password.
    // -----------------------------------------------------------------------

    /// Start a hyprpm operation, and report it back through the signals.
    pub fn hyprpm_run(mut self: Pin<&mut Self>, op: &QString, argument: &QString) {
        if self.as_ref().rust().hyprpm_busy {
            let m = QString::from("hyprpm is already busy — wait for it, or cancel it");
            self.as_mut().notify(&m, true);
            return;
        }

        let op = match hyprpm::Op::parse(&op.to_string(), &argument.to_string()) {
            Ok(op) => op,
            Err(e) => {
                let m = QString::from(&e.to_string());
                self.as_mut().notify(&m, true);
                return;
            }
        };
        self.start_job(op.run(), "hyprpm");
    }

    /// Start a Fishsticks & Custard job.
    pub fn fsc_run(mut self: Pin<&mut Self>, op: &QString) {
        if self.as_ref().rust().hyprpm_busy {
            let m = QString::from(&format!(
                "{} is still running — wait for it, or cancel it",
                self.as_ref().rust().hyprpm_label
            ));
            self.as_mut().notify(&m, true);
            return;
        }
        match custard_core::fsc::job(&op.to_string()) {
            Ok(run) => self.start_job(run, "fsc"),
            Err(e) => {
                let m = QString::from(&e.to_string());
                self.as_mut().notify(&m, true);
            }
        }
    }

    /// Start a job, and report it back through the signals.
    fn start_job(mut self: Pin<&mut Self>, run: hyprpm::Run, owner: &str) {
        // sudo runs this executable again, with --askpass, to ask the window
        // for the password.
        let askpass = match std::env::current_exe() {
            Ok(path) => path,
            Err(e) => {
                let m = QString::from(&format!("could not find this program on disk: {e}"));
                self.as_mut().notify(&m, true);
                return;
            }
        };

        let label = run.label.clone();
        let thread = self.as_mut().qt_thread();
        let started = hyprpm::Job::start(run, &askpass, move |event| {
            // Fails only once the QObject is gone, and an operation whose
            // window has closed has nowhere to report to anyway.
            let _ = thread.queue(move |backend| deliver(backend, event));
        });

        match started {
            Ok(job) => {
                self.as_mut().rust_mut().hyprpm_job = Some(job);
                self.as_mut().set_job_owner(QString::from(owner));
                self.as_mut().set_hyprpm_busy(true);
                self.as_mut().set_hyprpm_label(QString::from(&label));
                let l = QString::from(&label);
                self.as_mut().hyprpm_started(&l);
            }
            Err(e) => {
                let m = QString::from(&e.to_string());
                self.as_mut().notify(&m, true);
            }
        }
    }

    /// Hand the running operation the password sudo asked for.
    pub fn hyprpm_answer_password(self: Pin<&mut Self>, password: &QString) {
        if let Some(job) = self.rust().hyprpm_job.as_ref() {
            job.answer_password(&password.to_string());
        }
    }

    /// Tell sudo there is no password, which ends the operation.
    pub fn hyprpm_cancel_password(self: Pin<&mut Self>) {
        if let Some(job) = self.rust().hyprpm_job.as_ref() {
            job.deny_password();
        }
    }

    /// Stop the running operation.
    pub fn hyprpm_cancel(self: Pin<&mut Self>) {
        if let Some(job) = self.rust().hyprpm_job.as_ref() {
            job.cancel();
        }
    }

    /// What hyprpm has installed.
    pub fn hyprpm_status(&self) -> QString {
        QString::from(&hyprpm::status().to_string())
    }

    /// Run the operation in a terminal emulator instead.
    pub fn hyprpm_open_terminal(mut self: Pin<&mut Self>, op: &QString, argument: &QString) {
        let op = match hyprpm::Op::parse(&op.to_string(), &argument.to_string()) {
            Ok(op) => op,
            Err(e) => {
                let m = QString::from(&e.to_string());
                self.as_mut().notify(&m, true);
                return;
            }
        };
        let message = match hyprpm::open_in_terminal(&op) {
            Ok(()) => (format!("Running `hyprpm {}` in a terminal", op.args().join(" ")), false),
            Err(e) => (e.to_string(), true),
        };
        let m = QString::from(&message.0);
        self.as_mut().notify(&m, message.1);
    }

    /// Serialize the session and hand it to QML.
    fn push_state(mut self: Pin<&mut Self>) {
        let json = match self.as_ref().rust().session.as_ref() {
            Some(session) => session.state().to_string(),
            None => "{}".to_string(),
        };
        self.as_mut().set_state_json(QString::from(&json));
    }
}

/// Turn a payload string into a JSON object, tolerating an empty string.
fn parse_payload(text: &str) -> Value {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return json!({});
    }
    serde_json::from_str(trimmed).unwrap_or_else(|_| json!({}))
}

/// Turn one thing that happened in a hyprpm job into signals, on the Qt thread.
fn deliver(mut backend: Pin<&mut qobject::Backend>, event: hyprpm::Event) {
    match event {
        hyprpm::Event::Line { text, transient } => {
            let line = QString::from(&text);
            backend.as_mut().hyprpm_output(&line, transient);
        }
        hyprpm::Event::Password { prompt, retry } => {
            let prompt = QString::from(&prompt);
            backend.as_mut().hyprpm_password_requested(&prompt, retry);
        }
        hyprpm::Event::Finished { ok, message } => {
            backend.as_mut().rust_mut().hyprpm_job = None;
            backend.as_mut().set_hyprpm_busy(false);
            backend.as_mut().set_hyprpm_label(QString::from(""));

            let text = QString::from(&message);
            backend.as_mut().hyprpm_finished(ok, &text);
            backend.as_mut().notify(&text, !ok);

            // Installing, enabling or reloading changes what the compositor
            // has loaded, which the header badge is showing.
            backend.refresh_live();
        }
    }
}
