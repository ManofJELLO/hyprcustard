//! A config split into `require`d files, saved by the app, still loads in a
//! real Hyprland: the setting taken over is commented out in the file it is
//! in, and the app's value is the one in force.
//!
//! Run against a nested instance started with a config of its own, never
//! your desktop. `HYPRCUSTARD_SPLIT_HOME` is the folder holding that
//! instance's `hypr/`, which must have `hyprland.lua` require `configs`,
//! whose `configs/gaps.lua` sets `general.gaps_in` on a line of its own:
//!
//! HYPRLAND_INSTANCE_SIGNATURE=<nested> HYPRCUSTARD_SPLIT_HOME=<folder> \
//!   cargo test -p custard-core --test split_live -- --ignored --test-threads=1

use std::path::PathBuf;

use custard_core::session::Session;
use serde_json::json;

fn hyprctl(args: &[&str]) -> String {
    let out = std::process::Command::new("hyprctl").args(args).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
#[ignore = "edits and reloads a nested Hyprland's config: see the top of the file"]
fn a_saved_split_config_loads_in_hyprland() {
    let home =
        PathBuf::from(std::env::var("HYPRCUSTARD_SPLIT_HOME").expect("HYPRCUSTARD_SPLIT_HOME"));
    let gaps = home.join("hypr/configs/gaps.lua");
    let before = std::fs::read_to_string(&gaps).unwrap();
    assert!(before.contains("gaps_in"), "{before}");

    std::env::set_var("XDG_CONFIG_HOME", &home);
    let mut s = Session::load();
    s.settings.backups_to_keep = 0;
    s.settings.live_look_edits = false;
    s.command("look.set", &json!({ "key": "general.gaps_in", "value": 4 })).unwrap();
    let saved = s.save();

    let after = std::fs::read_to_string(&gaps).unwrap();
    hyprctl(&["reload"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let errors = hyprctl(&["configerrors"]);
    let value = hyprctl(&["getoption", "general:gaps_in"]);

    // Put the config back as it was for the next run, whatever happened.
    std::fs::write(&gaps, &before).unwrap();
    s.command("look.resetAll", &json!({})).unwrap();
    s.save().unwrap();
    hyprctl(&["reload"]);

    let msg = saved.unwrap();
    assert!(msg.contains("configs/gaps.lua"), "{msg}");
    assert_ne!(after, before, "nothing was commented out in configs/gaps.lua");
    assert!(errors.trim().is_empty(), "config errors after the save: {errors}");
    assert!(value.contains("4 4 4 4"), "gaps_in after the save: {value}");
}
