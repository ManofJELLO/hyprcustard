//! Building the state must not start a program, and nor may an edit that is
//! only held until Save: both run on the window's own thread, the state
//! after every command and every few seconds besides.
//!
//! Stand-ins for the programs the app asks come first on `PATH`, and write
//! down each start. The home folder is a scratch one. One test, in a file of
//! its own, as the environment is the whole process's.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use custard_core::session::Session;
use serde_json::json;

const PROGRAMS: [&str; 9] = [
    "hyprpm",
    "gsettings",
    "fc-list",
    "hyprctl",
    "systemctl",
    "ffmpeg",
    "fsc",
    "pacman-key",
    "busctl",
];

fn stand_in(dir: &Path, name: &str, log: &Path) {
    let path = dir.join(name);
    let script = format!("#!/bin/sh\necho \"{name} $*\" >> '{}'\n", log.display());
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn the_state_and_held_edits_start_no_program() {
    let dir = tempfile::tempdir().unwrap();
    let (home, bin, log) =
        (dir.path().join("home"), dir.path().join("bin"), dir.path().join("log"));
    std::fs::create_dir_all(home.join(".config/hypr")).unwrap();
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(home.join(".config/hypr/hyprland.lua"), "hl.exec_cmd(\"waybar\")\n").unwrap();
    for p in PROGRAMS {
        stand_in(&bin, p, &log);
    }
    for (var, at) in [
        ("HOME", ""),
        ("XDG_CONFIG_HOME", ".config"),
        ("XDG_DATA_HOME", ".local/share"),
        ("XDG_STATE_HOME", ".local/state"),
        ("XDG_CACHE_HOME", ".cache"),
    ] {
        std::env::set_var(var, home.join(at));
    }
    std::env::remove_var("CUSTARD_CONFIG_DIR");
    std::env::remove_var("HYPRLAND_INSTANCE_SIGNATURE");
    let path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{path}", bin.display()));
    let started = || {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let _ = std::fs::remove_file(&log);
        text.lines().map(str::to_string).collect::<Vec<_>>()
    };

    let mut s = Session::load();
    // The stand-ins are the ones found, or the rest would prove nothing; and
    // gsettings is asked once for all its keys.
    let at_start = started();
    assert!(at_start.iter().any(|l| l.starts_with("hyprpm list")), "{at_start:?}");
    let asked = at_start.iter().filter(|l| l.starts_with("gsettings")).count();
    assert_eq!(asked, 1, "{at_start:?}");

    s.state();
    assert_eq!(started(), [""; 0], "building the state started these");

    s.command("look.set", &json!({ "key": "general.border_size", "value": 3 })).unwrap();
    s.command("rule.add", &json!({ "class": "kitty" })).unwrap();
    s.state();
    assert_eq!(started(), [""; 0], "a held edit started these");

    // One that may have changed the desktop does look again.
    s.refresh_desk();
    assert!(started().iter().any(|l| l.starts_with("gsettings")));
}
