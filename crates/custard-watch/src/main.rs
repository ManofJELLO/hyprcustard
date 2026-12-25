//! custard-watch: keeps the desktop's colors matching the wallpaper.
//!
//! Started at login when "Follow the wallpaper" is on in hyprcustard's
//! Colors page, and stopped when it is turned off. It does nothing on a
//! timer that it does not have to: it sleeps until one of these wakes it —
//!
//! * Hyprland's event socket: a wallpaper program starting, stopping or
//!   restarting puts up or takes down a background layer, and monitors come
//!   and go. Fullscreen and workspace events matter only while a change is
//!   waiting.
//! * inotify, on the folders the wallpaper comes from: every wallpaper
//!   program has to open a file to show it, so a new clip or image wakes it.
//! * The snapshot of what to follow changing, or being removed (stop).
//! * A slow fallback check, for anything the two above miss.
//!
//! When the wallpaper has changed it builds a scheme exactly as the Colors
//! page does and applies it — unless something is fullscreen, in which case
//! it waits until nothing is, or the last change was too recent, in which
//! case it waits out the minimum gap.
//!
//! It also starts the default app a hotkey asks for, and the apps that ask
//! to start at login ([`login_apps`]), and has a few errands
//! of the bar's, which have nothing to do with
//! wallpapers but need a program that is installed and small: joining a
//! Wi-Fi network ([`wifi`]), telling what every key does ([`hotkeys`]),
//! taking notifications over from another daemon ([`notify::take`]), and
//! following the user's print jobs ([`print`]). And it keeps the clipboard
//! ([`keep`]): it feeds cliphist, and keeps the last copy when its app
//! closes.

use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

mod dbus;
mod ipp;
mod keep;
mod print;
mod wifi;

use custard_core::colors::follow::{self, Follower, Next, Status};
use custard_core::colors::{self, named, targets, wallpaper, ColorSettings};
use custard_core::settings::Settings;
use custard_core::{
    config_tree, default_apps, desktop, hotkeys, hyprctl, login_apps, notify, paths, uwsm,
};
use inotify::{Inotify, WatchDescriptor, WatchMask};

/// What wakes the main loop.
enum Wake {
    /// A Hyprland event that could mean a new wallpaper.
    Wallpaper,
    /// A Hyprland event that could end a fullscreen.
    Screen,
    /// A file in a wallpaper folder was opened.
    Opened,
    /// The snapshot of what to follow changed.
    Snapshot,
    /// Hyprland went away.
    Gone,
}

const HELP: &str = "\
custard-watch — keeps the desktop's colors matching the wallpaper

Turned on and off from hyprcustard's Colors page (Follow the wallpaper),
which also starts it at login. It follows the choices saved in
~/.config/hyprcustard/colors/follow.toml, and exits when that file goes.

Options:
  --poll <seconds>   how often to look again with no event (default 120)
  --wifi-join <network>
                     instead of all that, join a Wi-Fi network through iwd,
                     by its D-Bus path, with the password on standard input
  --hotkeys          instead, print what each key of the running Hyprland
                     does, as JSON
  --open <app>       instead, start the default app: terminal, browser,
                     files, editor, mail, images, video, music, pdf or
                     archives
  --print-jobs       instead, follow your print jobs in CUPS: a line of JSON
                     for each change, until standard input closes. A line
                     of cancel and a job's number there cancels it
  --print-done       with that, notify when one is printed
  --keep-clipboard   instead, read each copy once, hand it to cliphist, and
                     put the last copy back when its app closes
  --autostart        instead, start the apps that ask to start at login
                     (~/.config/autostart and /etc/xdg/autostart), skipping
                     those your Hyprland config starts itself
  --take-notifications
                     instead, stop a notification daemon that D-Bus started
                     in the bar's place, for the bar as it starts
  --logout           instead, end the session: `uwsm stop` where uwsm runs
                     it, Hyprland's own exit otherwise
  --version          print the version
  --help             this
";

fn main() {
    let mut poll = Duration::from_secs(120);
    let mut printing = false;
    let mut print_done = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--help" | "-h" => {
                print!("{HELP}");
                return;
            }
            "--version" => {
                println!("custard-watch {}", custard_core::VERSION);
                return;
            }
            "--poll" => match args.next().and_then(|v| v.parse::<u64>().ok()) {
                Some(s) if s > 0 => poll = Duration::from_secs(s),
                _ => fail("--poll takes a number of seconds"),
            },
            follow::WIFI_JOIN => {
                let Some(network) = args.next() else { fail("--wifi-join takes a network") };
                let done = wifi::read_password(std::io::stdin().lock())
                    .and_then(|password| wifi::join(&network, &password));
                match done {
                    Ok(()) => return,
                    // Alone on its line: the bar shows it as it is.
                    Err(why) => {
                        eprintln!("{why}");
                        std::process::exit(1);
                    }
                }
            }
            hotkeys::FLAG => match hotkeys::json() {
                Ok(list) => {
                    println!("{list}");
                    return;
                }
                Err(why) => {
                    eprintln!("{why}");
                    std::process::exit(1);
                }
            },
            default_apps::OPEN => {
                let Some(app) = args.next() else { fail("--open takes an app; see --help") };
                open(&app)
            }
            follow::PRINT_JOBS => printing = true,
            follow::KEEP_CLIPBOARD => {
                keep::run();
                return;
            }
            login_apps::FLAG => {
                autostart();
                return;
            }
            notify::TAKE => {
                if let Some(daemon) = notify::take(&Settings::load().0.resolved_config_path()) {
                    println!("stopped {daemon}, for the bar to show notifications");
                }
                return;
            }
            uwsm::LOGOUT => {
                use std::os::unix::process::CommandExt;
                let e = uwsm::logout().exec();
                fail(&format!("could not log out: {e}"))
            }
            "--print-done" => print_done = true,
            other => fail(&format!("unknown option {other}; see --help")),
        }
    }

    if printing {
        print::run(print_done);
        return;
    }

    if !follow::running_pids().is_empty() {
        eprintln!("custard-watch is already running");
        return;
    }
    let Some(mut snap) = follow::following() else {
        eprintln!(
            "not following the wallpaper (no {}); nothing to do",
            paths::contract(&follow::snapshot_path())
        );
        return;
    };
    let socket = find_session().unwrap_or_else(|| fail("no Hyprland session to watch"));

    let (tx, rx) = mpsc::channel();
    listen_to_hyprland(socket, tx.clone());
    let inotify = Inotify::init().unwrap_or_else(|e| fail(&format!("inotify: {e}")));
    let mut watches = inotify.watches();
    let snapshot_dir = follow::snapshot_path().parent().map(Path::to_path_buf).unwrap_or_default();
    let snapshot_wd = watches
        .add(&snapshot_dir, WatchMask::CLOSE_WRITE | WatchMask::MOVED_TO | WatchMask::DELETE)
        .unwrap_or_else(|e| fail(&format!("cannot watch {}: {e}", snapshot_dir.display())));
    listen_to_files(inotify, snapshot_wd, tx.clone());

    let mut follower = Follower::new(minutes(snap.min_minutes));
    let mut folders: Vec<(PathBuf, WatchDescriptor)> = Vec::new();
    let mut status =
        Status { pid: std::process::id(), state: "watching".into(), ..Status::default() };
    let mut look = true;
    // Set when follow.toml changed: read it again before anything else. A
    // wake that says so is never dropped, whichever wait it arrives in.
    let mut reread = false;
    // When a program playing from a folder was first seen with no clip open
    // — starting up, as at login — and whether it is still being waited for.
    let mut clip_since: Option<Instant> = None;
    let mut holding = false;

    loop {
        if reread {
            reread = false;
            match follow::following() {
                Some(s) => {
                    follower.min_gap = minutes(s.min_minutes);
                    snap = s;
                    look = true;
                }
                None => {
                    eprintln!("no longer following the wallpaper; exiting");
                    let _ = std::fs::remove_file(follow::status_path());
                    return;
                }
            }
        }
        if look {
            let found = wallpaper::detect();
            let w = found.for_monitor(&snap.monitor);
            // At login the watcher and the wallpaper program start together,
            // and it can look before mpv has opened its first clip. Taking
            // that for the wallpaper would apply the whole folder's colors,
            // and the clip's would then wait out the minimum gap. Wait for
            // the clip instead — up to a limit, for a program that never
            // shows which file it is playing.
            let starting = w.is_some_and(|w| follow::clip_pending(w, snap.whole_folder));
            holding = starting
                && clip_since.get_or_insert_with(Instant::now).elapsed() < follow::CLIP_GRACE;
            if !starting {
                clip_since = None;
            }
            if !holding {
                follower.saw(w.map(|w| follow::key(w, snap.whole_folder)));
            }
            // Watch where the wallpaper comes from, and nowhere else.
            let want: Vec<PathBuf> = w.map(watched_folders).unwrap_or_default();
            folders.retain(|(dir, wd)| {
                let keep = want.contains(dir);
                if !keep {
                    let _ = watches.remove(wd.clone());
                }
                keep
            });
            for dir in want {
                if !folders.iter().any(|(d, _)| *d == dir) {
                    if let Ok(wd) = watches.add(&dir, WatchMask::OPEN) {
                        folders.push((dir, wd));
                    }
                }
            }
            look = false;
        }

        let fullscreen = follower.pending() && hyprctl::fullscreen_on_screen();
        let wait = match follower.decide(Instant::now(), fullscreen) {
            Next::Apply => {
                let changed = apply(&snap, &mut status);
                follower.done(Instant::now(), changed);
                // ffmpeg just opened the wallpaper itself; those opens are
                // not news. Anything else that came in meanwhile still is.
                let d = drain(rx.try_iter());
                if d.gone {
                    return quit();
                }
                look |= d.wallpaper;
                reread |= d.snapshot;
                continue;
            }
            Next::Paused => {
                report(&mut status, "paused", "Waiting for nothing to be fullscreen");
                // Fullscreen events wake it sooner; this is the backstop.
                Duration::from_secs(30)
            }
            Next::Wait(d) => {
                report(
                    &mut status,
                    "waiting",
                    &format!("Waiting {} before changing colors again", span(d)),
                );
                d
            }
            Next::Idle => {
                report(&mut status, "watching", "Watching the wallpaper");
                poll
            }
        };
        // The clip's opening wakes it through inotify, unless that happened
        // before the folder was watched: look again soon either way.
        let wait = if holding { wait.min(Duration::from_secs(1)) } else { wait };

        match rx.recv_timeout(wait) {
            Ok(Wake::Wallpaper) => look = true,
            Ok(Wake::Screen) => {}
            Ok(Wake::Opened) => {
                // A program opening a file tends to come in bursts: let it
                // settle, then look once.
                std::thread::sleep(Duration::from_millis(500));
                let d = drain(rx.try_iter());
                if d.gone {
                    return quit();
                }
                reread |= d.snapshot;
                look = true;
            }
            Ok(Wake::Snapshot) => reread = true,
            Ok(Wake::Gone) | Err(RecvTimeoutError::Disconnected) => return quit(),
            Err(RecvTimeoutError::Timeout) => look = true,
        }
    }
}

/// What a burst of wakes, taken all at once, comes to. File opens and
/// screen changes are dropped — the caller is about to look anyway — but a
/// changed snapshot or an exit never is.
#[derive(Debug, Default, PartialEq)]
struct Drained {
    wallpaper: bool,
    snapshot: bool,
    gone: bool,
}

fn drain(wakes: impl Iterator<Item = Wake>) -> Drained {
    let mut d = Drained::default();
    for w in wakes {
        match w {
            Wake::Opened | Wake::Screen => {}
            Wake::Wallpaper => d.wallpaper = true,
            Wake::Snapshot => d.snapshot = true,
            Wake::Gone => d.gone = true,
        }
    }
    d
}

/// Leave, taking the status file along: it describes a watcher that is no
/// longer there.
fn quit() {
    let _ = std::fs::remove_file(follow::status_path());
}

/// Build the scheme for the wallpaper as it is now and apply it. Returns
/// whether the colors changed.
fn apply(snap: &ColorSettings, status: &mut Status) -> bool {
    let (palettes, _) = named::load_all();
    let built = match colors::build(snap, &palettes) {
        Ok(b) => b,
        Err(e) => {
            report(status, "error", &e.to_string());
            return false;
        }
    };
    let (settings, _) = Settings::load();
    // The lock screen's picture is the wallpaper, whether or not its colors
    // are the same; its config takes the new ones.
    let lock = || {
        let look = colors::hyprtoolkit::Look::saved(&built.scheme);
        if let Err(e) = custard_core::lock::refresh(&look, &settings.lock, &snap.monitor, true) {
            eprintln!("{e}");
        }
    };
    // What a saved theme says its colors were made from.
    let keep = || {
        if let Err(e) = colors::keep_choices(&built.scheme, snap) {
            eprintln!("{e}");
        }
    };
    if colors::current().as_ref() == Some(&built.scheme) {
        keep();
        lock();
        report(status, "watching", "Watching the wallpaper");
        return false;
    }
    let list = targets::all(&paths::apps_config_home(), &settings.resolved_config_path());
    match colors::apply(&built.scheme, snap, &list) {
        Ok(done) => {
            keep();
            lock();
            status.last_applied = Some(built.scheme.name.clone());
            status.at = Some(chrono::Local::now().format("%H:%M").to_string());
            status.state = String::new();
            report(status, "watching", &done.summary(&built.scheme.name));
            true
        }
        Err(e) => {
            report(status, "error", &e.to_string());
            false
        }
    }
}

/// The folders whose files the wallpaper program opens.
fn watched_folders(w: &wallpaper::Wallpaper) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for p in [Some(w.path.as_path()), w.showing.as_deref()].into_iter().flatten() {
        let dir =
            if p.is_dir() { Some(p.to_path_buf()) } else { p.parent().map(Path::to_path_buf) };
        if let Some(d) = dir {
            if !out.contains(&d) {
                out.push(d);
            }
        }
    }
    out
}

/// Write the status if it changed.
fn report(status: &mut Status, state: &str, detail: &str) {
    if status.state == state && status.detail == detail {
        return;
    }
    status.state = state.into();
    status.detail = detail.into();
    follow::write_status(status);
}

/// Find this session's Hyprland, filling in what a process started outside
/// it (a systemd service, say) may not have been given, and return its
/// event socket.
fn find_session() -> Option<PathBuf> {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    let sig = match std::env::var("HYPRLAND_INSTANCE_SIGNATURE") {
        Ok(s) if !s.is_empty() => s,
        _ => {
            // The most recently started instance.
            let newest = std::fs::read_dir(runtime.join("hypr"))
                .ok()?
                .filter_map(|e| e.ok())
                .filter(|e| e.path().join(".socket2.sock").exists())
                .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())?;
            let s = newest.file_name().to_string_lossy().into_owned();
            std::env::set_var("HYPRLAND_INSTANCE_SIGNATURE", &s);
            s
        }
    };
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        if let Some(i) = hyprctl::instances().ok()?.into_iter().find(|i| i.instance == sig) {
            std::env::set_var("WAYLAND_DISPLAY", i.wl_socket);
        }
    }
    let socket = runtime.join("hypr").join(&sig).join(".socket2.sock");
    socket.exists().then_some(socket)
}

/// Forward the Hyprland events that matter, on a thread of their own.
fn listen_to_hyprland(socket: PathBuf, tx: Sender<Wake>) {
    let stream = UnixStream::connect(&socket)
        .unwrap_or_else(|e| fail(&format!("cannot connect to {}: {e}", socket.display())));
    std::thread::spawn(move || {
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { break };
            let name = line.split(">>").next().unwrap_or("");
            let wake = match name {
                "openlayer" | "closelayer" | "monitoradded" | "monitoraddedv2"
                | "monitorremoved" | "monitorremovedv2" | "configreloaded" => Wake::Wallpaper,
                "fullscreen" | "workspace" | "workspacev2" | "focusedmon" | "focusedmonv2"
                | "closewindow" | "activespecial" | "activespecialv2" => Wake::Screen,
                _ => continue,
            };
            if tx.send(wake).is_err() {
                return;
            }
        }
        let _ = tx.send(Wake::Gone);
    });
}

/// Forward file events, on a thread of their own.
fn listen_to_files(mut inotify: Inotify, snapshot: WatchDescriptor, tx: Sender<Wake>) {
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            let Ok(events) = inotify.read_events_blocking(&mut buf) else { return };
            for e in events {
                let wake = if e.wd == snapshot {
                    match e.name.and_then(|n| n.to_str()) {
                        Some("follow.toml") => Wake::Snapshot,
                        _ => continue,
                    }
                } else {
                    Wake::Opened
                };
                if tx.send(wake).is_err() {
                    return;
                }
            }
        }
    });
}

fn minutes(m: u32) -> Duration {
    Duration::from_secs(u64::from(m) * 60)
}

/// `4 minutes`, `30 seconds`.
fn span(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 90 {
        format!("{} minutes", s.div_ceil(60))
    } else {
        format!("{s} seconds")
    }
}

/// Become the default app called `id`, for a hotkey. A key that does nothing
/// says nothing, so what went wrong is shown as a notification too.
fn open(id: &str) -> ! {
    use std::os::unix::process::CommandExt;
    let why = match default_apps::Scan::read(&default_apps::Places::session()).start(id) {
        Ok(command) => {
            // In a unit of its own under uwsm, not in the compositor's.
            let e = uwsm::command(&command).exec();
            format!("{} did not start: {e}", command[0])
        }
        Err(e) => e.to_string(),
    };
    let _ = std::process::Command::new("notify-send")
        .args(["-a", "hyprcustard", "Nothing opened", &why])
        .status();
    fail(&why)
}

/// Start the apps that ask to start at login, unless systemd or dex does,
/// and leave them running.
fn autostart() {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    if login_apps::systemd_runs() {
        eprintln!("systemd starts them in this session; nothing to do");
        return;
    }
    let (settings, _) = Settings::load();
    let tree = config_tree::read(&settings.resolved_config_path());
    let lines = tree.gather(desktop::lines, |l, f| l.file = f.to_string());
    if !login_apps::dex_lines(&lines).is_empty() {
        eprintln!("your config starts them with dex; nothing to do");
        return;
    }
    let places = default_apps::Places::session();
    let scan = login_apps::Scan::read(&places);
    let entries = login_apps::to_start(&scan, &lines);
    let apps = entries.iter().any(|e| e.terminal).then(|| default_apps::Scan::read(&places));
    for entry in entries {
        let Some(command) = login_apps::command(entry, apps.as_ref()) else {
            eprintln!("{}: nothing to run", entry.id);
            continue;
        };
        let mut c = Command::new(&command[0]);
        c.args(&command[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
        if let Some(dir) = &entry.dir {
            c.current_dir(dir);
        }
        match c.spawn() {
            Ok(_) => eprintln!("started {} ({})", entry.name, entry.id),
            Err(e) => eprintln!("{} did not start: {e}", entry.name),
        }
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("custard-watch: {msg}");
    std::process::exit(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_keeps_a_changed_snapshot_and_an_exit() {
        let d = drain([Wake::Opened, Wake::Snapshot, Wake::Opened, Wake::Screen].into_iter());
        assert_eq!(d, Drained { snapshot: true, ..Drained::default() });
        let d = drain([Wake::Wallpaper, Wake::Gone].into_iter());
        assert!(d.wallpaper && d.gone);
        assert_eq!(drain([Wake::Opened].into_iter()), Drained::default());
    }
}
