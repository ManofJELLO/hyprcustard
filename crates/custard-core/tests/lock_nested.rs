//! What hyprlock and hypridle make of the app's configs.
//!
//! Ignored by default: it locks a screen, so it runs only on a nested
//! Hyprland named in `HYPRCUSTARD_NESTED`, never on the session it is
//! started from. With one that has headless outputs:
//!
//! ```text
//! HYPRCUSTARD_NESTED=<signature> cargo test -p custard-core --test lock_nested -- --ignored
//! ```
//!
//! `HYPRCUSTARD_LOCK_SHOTS=<folder>` keeps a picture of every screen in each
//! style, and `HYPRCUSTARD_LOCK_PICTURE=<file>` is the wallpaper in them.
//!
//! No password is ever typed, and hyprlock is pointed at PAM's `su` rules,
//! which do not count failures: the tests must not close anyone's account.
//! There is no system bus either, so the desktop's login session never hears
//! that something locked.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use custard_core::colors::hyprtoolkit::Look;
use custard_core::colors::{named, scheme};
use custard_core::hyprctl;
use custard_core::idle::{self, IdleSettings, Machine};
use custard_core::lock::{self, Facts, LockSettings, Screen};
use custard_core::settings::STYLES;

struct Nested {
    signature: String,
    socket: String,
}

fn nested() -> Nested {
    let signature = std::env::var("HYPRCUSTARD_NESTED").expect("HYPRCUSTARD_NESTED");
    assert_ne!(
        Ok(&signature),
        std::env::var("HYPRLAND_INSTANCE_SIGNATURE").as_ref(),
        "that is the desktop this runs on"
    );
    let found = hyprctl::instances().unwrap().into_iter().find(|i| i.instance == signature);
    Nested { socket: found.expect("a running Hyprland with that signature").wl_socket, signature }
}

impl Nested {
    fn command(&self, program: &str, home: &Path) -> Command {
        let mut c = Command::new(program);
        c.env("WAYLAND_DISPLAY", &self.socket)
            .env("HYPRLAND_INSTANCE_SIGNATURE", &self.signature)
            .env("HOME", home)
            .env("XDG_CONFIG_HOME", home)
            .env("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/nonexistent")
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
            .stdin(Stdio::null());
        c
    }

    fn ask(&self, args: &[&str]) -> String {
        hyprctl::on_instance(&self.signature, args).unwrap()
    }

    fn screens(&self) -> Vec<Screen> {
        let all: Vec<hyprctl::Monitor> =
            serde_json::from_str(&self.ask(&["monitors", "-j"])).unwrap();
        all.into_iter().map(|m| Screen { name: m.name, scale: m.scale }).collect()
    }
}

/// Stopped outright, with no chance to call the unfinished login a failure.
struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        std::thread::sleep(Duration::from_millis(400));
    }
}

/// Run hyprlock on `text` for `secs`; what it logged, and what `then` made
/// while it was up.
fn locked(n: &Nested, text: &str, secs: u64, then: impl FnOnce(&Path)) -> String {
    let home = tempfile::tempdir().unwrap();
    let conf = home.path().join("lock.conf");
    std::fs::write(
        &conf,
        format!("{text}\nauth {{\n    pam {{\n        module = su\n    }}\n}}\n"),
    )
    .unwrap();
    let log = home.path().join("log");
    let out = std::fs::File::create(&log).unwrap();
    let mut lock = Running(
        n.command("hyprlock", home.path())
            .arg("-c")
            .arg(&conf)
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .expect("start hyprlock"),
    );
    std::thread::sleep(Duration::from_secs(secs));
    then(home.path());
    assert!(lock.0.try_wait().unwrap().is_none(), "hyprlock went away:\n{}", read(&log));
    // The nested session is a throwaway: let the next one lock over it.
    n.ask(&["eval", "hl.config({ misc = { allow_session_lock_restore = true } })"]);
    read(&log)
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// Lines of a log that say the config was not understood.
fn complaints(log: &str) -> Vec<&str> {
    let bad = ["config error", "Config error", "does not exist", "invalid", "Error parsing"];
    log.lines().filter(|l| bad.iter().any(|b| l.contains(b))).collect()
}

#[test]
#[ignore = "needs HYPRCUSTARD_NESTED, a nested Hyprland's signature"]
fn hyprlock_takes_every_style() {
    let n = nested();
    let shots = std::env::var_os("HYPRCUSTARD_LOCK_SHOTS").map(PathBuf::from);
    let picture = std::env::var_os("HYPRCUSTARD_LOCK_PICTURE").map(PathBuf::from);
    let dark = named::builtins()[0].scheme();
    let light = scheme::flipped(&dark);
    let facts = Facts {
        screens: n.screens(),
        pictures: picture.into_iter().map(|p| (None, p)).collect(),
        layouts: true,
    };
    let settings = LockSettings { name: true, ..Default::default() };
    for (kind, scheme) in [("dark", &dark), ("light", &light)] {
        for style in STYLES {
            let look = Look { style: (*style).into(), ..Look::plain(scheme) };
            let text = lock::render(&look, &settings, &facts);
            let log = locked(&n, &text, 2, |home| {
                let Some(dir) = &shots else { return };
                for s in &facts.screens {
                    let out = dir.join(format!("{style}-{kind}-{}.png", s.name));
                    let ok = n.command("grim", home).args(["-o", &s.name]).arg(out).status();
                    assert!(ok.unwrap().success());
                }
            });
            assert_eq!(complaints(&log), Vec::<&str>::new(), "{style} {kind}");
        }
    }
    // And the check above does see a mistake.
    let log = locked(&n, "general {\n    not_a_setting = 1\n}\nbackground {\n}\n", 1, |_| {});
    assert!(!complaints(&log).is_empty(), "{log}");
}

#[test]
#[ignore = "needs HYPRCUSTARD_NESTED, a nested Hyprland's signature"]
fn hypridle_takes_every_step() {
    let n = nested();
    let home = tempfile::tempdir().unwrap();
    let conf = home.path().join("idle.conf");
    let machine = Machine { backlight: true, brightnessctl: true, lock: "true".into() };
    let settings = IdleSettings { suspend: 60, ..Default::default() };
    std::fs::write(&conf, idle::render(&settings, &machine)).unwrap();
    let log = home.path().join("log");
    let out = std::fs::File::create(&log).unwrap();
    // Without a system bus it says what it read and stops, long before any
    // of its times is up.
    let mut idle = Running(
        n.command("hypridle", home.path())
            .args(["-v", "-c"])
            .arg(&conf)
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .expect("start hypridle"),
    );
    std::thread::sleep(Duration::from_secs(1));
    let _ = idle.0.try_wait();
    let log = read(&log);
    for secs in [240, 600, 720, 3600] {
        assert!(log.contains(&format!("Registered timeout rule for {secs}s")), "{log}");
    }
    assert_eq!(complaints(&log), Vec::<&str>::new());
}
