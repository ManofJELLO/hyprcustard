//! "Keep these settings?" against a real Hyprland: a guarded change that no
//! one keeps goes back on its own, even with the app gone, and a kept one
//! stays.
//!
//! It swaps the mouse buttons for half a minute, so run it against a nested
//! instance, never your desktop:
//!
//! HYPRLAND_INSTANCE_SIGNATURE=<nested> \
//!   cargo test -p custard-core --test guard_live -- --ignored --test-threads=1

use std::time::Duration;

use custard_core::session::{probe_live, Session};
use serde_json::json;

fn left_handed() -> bool {
    let out = std::process::Command::new("hyprctl")
        .args(["repl", "return hl.get_config('input.left_handed')"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim() == "true"
}

fn session() -> (tempfile::TempDir, Session) {
    let home = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(home.path().join("hypr")).unwrap();
    std::fs::write(home.path().join("hypr").join("hyprland.lua"), "").unwrap();
    // Settings and config come from here, not from the real ones.
    std::env::set_var("XDG_CONFIG_HOME", home.path());
    let mut s = Session::load();
    s.set_live(probe_live());
    (home, s)
}

#[test]
#[ignore = "changes a running Hyprland for half a minute: run against a nested one"]
fn an_unkept_change_goes_back_even_with_the_app_gone() {
    assert!(!left_handed(), "start from right-handed");
    let (_home, mut s) = session();
    s.command("look.set", &json!({ "key": "input.left_handed", "value": true })).unwrap();
    assert!(left_handed());
    assert!(!s.state()["guard"].is_null());

    // The app goes away without a word.
    drop(s);
    std::thread::sleep(Duration::from_secs(19));
    assert!(!left_handed(), "the watchdog should have put it back");
}

#[test]
#[ignore = "changes a running Hyprland for half a minute: run against a nested one"]
fn a_kept_change_stays() {
    assert!(!left_handed(), "start from right-handed");
    let (_home, mut s) = session();
    s.command("look.set", &json!({ "key": "input.left_handed", "value": true })).unwrap();
    s.command("look.guardKeep", &json!({})).unwrap();
    std::thread::sleep(Duration::from_secs(19));
    assert!(left_handed(), "kept, it should stay");

    // And the countdown running out puts it back at once.
    s.command("look.set", &json!({ "key": "input.left_handed", "value": false })).unwrap();
    s.command("look.guardKeep", &json!({})).unwrap();
    s.command("look.set", &json!({ "key": "input.left_handed", "value": true })).unwrap();
    let id = s.state()["guard"]["id"].clone();
    s.command("look.guardRevert", &json!({ "id": id })).unwrap();
    assert!(!left_handed());
}

#[test]
#[ignore = "changes a running Hyprland for half a minute: run against a nested one"]
fn with_live_edits_off_a_guarded_change_still_asks() {
    assert!(!left_handed(), "start from right-handed");
    let (_home, mut s) = session();
    s.settings.live_look_edits = false;
    s.command("look.set", &json!({ "key": "input.left_handed", "value": true })).unwrap();
    assert!(left_handed(), "on the desktop at once, to be kept or put back");
    let id = s.state()["guard"]["id"].clone();
    assert!(!id.is_null());
    s.command("look.guardRevert", &json!({ "id": id })).unwrap();
    assert!(!left_handed());
    // Anything else waits for Save, as before.
    s.command("look.set", &json!({ "key": "general.border_size", "value": 7 })).unwrap();
    assert!(s.state()["guard"].is_null());
}
