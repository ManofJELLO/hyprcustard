//! Real people's configs: the app reads every file `hyprland.lua` loads,
//! takes over some of their settings and an animation, saves, and every
//! file is still valid Lua afterwards, with what was taken commented out
//! where it was.
//!
//! The configs are never run: they are copied into a scratch home, read,
//! edited and checked with `luac -p`, which only parses. Nothing reaches a
//! Hyprland (the instance signature is taken away).
//!
//! HYPRCUSTARD_DOTS=<a folder of cloned dotfile repos> \
//!   cargo test -p custard-core --test dotfiles -- --ignored --nocapture --test-threads=1
//!
//! tests/dotfiles_live.rs runs them too, in a nested Hyprland inside a
//! sandbox: `make dots-live DOTS=<the same folder>`.

use std::path::{Path, PathBuf};

use custard_core::{config_tree, look, motion, session::Session, theirs};
use serde_json::json;

/// Every `hypr` folder in `root` with a `hyprland.lua`, leaving out login
/// screens and theme snippets, which are not a session's config.
fn configs(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            if p.is_dir()
                && !name.starts_with(".git")
                && !["sddm", "greetd", "greeter", "themes"].iter().any(|w| name.contains(w))
            {
                stack.push(p);
            } else if name == "hyprland.lua" && dir.file_name().is_some_and(|n| n == "hypr") {
                out.push(dir.clone());
            }
        }
    }
    out.sort();
    out
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let ty = e.file_type().unwrap();
        if ty.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else if ty.is_file() {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

/// Every `.lua` file under `dir` that `luac -p` refuses, with why.
fn broken(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "lua") {
                let o = std::process::Command::new("luac")
                    .args(["-p", "-o", "/dev/null"])
                    .arg(&p)
                    .output()
                    .unwrap();
                if !o.status.success() {
                    out.push(String::from_utf8_lossy(&o.stderr).trim().to_string());
                }
            }
        }
    }
    out
}

#[test]
#[ignore = "needs HYPRCUSTARD_DOTS, a folder of cloned dotfiles"]
fn real_configs_are_read_whole_and_stay_valid_after_a_save() {
    let root = PathBuf::from(std::env::var("HYPRCUSTARD_DOTS").expect("HYPRCUSTARD_DOTS"));
    // Never a real Hyprland: nothing here may reach a desktop.
    std::env::remove_var("HYPRLAND_INSTANCE_SIGNATURE");
    let mut failures = Vec::new();
    for hypr in configs(&root) {
        let label = hypr.strip_prefix(&root).unwrap().display().to_string();
        // Already invalid before the app touches it: not the app's doing.
        let before_broken = broken(&hypr);

        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join("hypr");
        copy_dir(&hypr, &dir);
        std::env::set_var("XDG_CONFIG_HOME", home.path());
        // Taking the app out reads shell profiles in the home folder too.
        std::env::set_var("HOME", home.path());
        std::env::set_var("GSETTINGS_BACKEND", "memory");
        let main = dir.join("hyprland.lua");

        let tree = config_tree::read(&main);
        let values: Vec<theirs::HandValue> =
            tree.gather(theirs::hand_values, |v, f| v.file = f.into());
        let anims = tree.gather(motion::hand_animations, |a, f| a.file = f.into());
        let elsewhere = values.iter().filter(|v| !v.file.is_empty()).count();

        let mut s = Session::load();
        s.settings.live_look_edits = false;
        s.settings.backups_to_keep = 0;
        // Up to three of their own settings that stand alone, in any file,
        // that the app offers and are not guarded; and one animation.
        let mut taken = Vec::new();
        for v in values.iter().filter(|v| v.alone && !look::guarded(&v.key)) {
            if taken.len() == 3 || taken.iter().any(|(k, _): &(String, String)| *k == v.key) {
                continue;
            }
            let Some(opt) = look::find(&v.key) else { continue };
            let value = look::default_of(opt).to_json();
            if s.command("look.set", &json!({ "key": v.key, "value": value })).is_ok() {
                taken.push((v.key.clone(), v.file.clone()));
            }
        }
        let leaf = anims.iter().find(|a| a.alone).map(|a| a.leaf.clone());
        if let Some(leaf) = &leaf {
            let _ = s.command(
                "motion.set",
                &json!({ "leaf": leaf, "setting": {
                    "enabled": true, "speed": 4, "bezier": "default", "style": "" } }),
            );
        }
        let saved = s.save();

        let after = config_tree::read(&main);
        let values_after = after.gather(theirs::hand_values, |v, f| v.file = f.into());
        let still: Vec<&String> = taken
            .iter()
            .map(|(k, _)| k)
            .filter(|k| values_after.iter().any(|v| &&v.key == k))
            .collect();
        let new_broken: Vec<String> = broken(&dir)
            .into_iter()
            .filter(|b| {
                !before_broken.iter().any(|o| o.ends_with(b.rsplit('/').next().unwrap_or(b)))
            })
            .collect();
        let changed: Vec<String> = after
            .parts
            .iter()
            .zip(tree.parts.iter())
            .filter(|(a, b)| a.text != b.text)
            .map(|(a, _)| if a.name.is_empty() { "hyprland.lua".into() } else { a.name.clone() })
            .collect();

        println!(
            "{label}\n  {} files, {} not followed{}\n  {} settings ({elsewhere} in other files), {} animations\n  \
             took {:?}{}\n  save: {}\n  changed: {}\n",
            tree.parts.len(),
            tree.unfollowed.len(),
            if tree.unfollowed.is_empty() {
                String::new()
            } else {
                format!(" ({})", tree.unfollowed.iter().map(|u| u.call.as_str()).collect::<Vec<_>>().join("; "))
            },
            values.len(),
            anims.len(),
            taken,
            leaf.map(|l| format!(" and animation {l}")).unwrap_or_default(),
            match &saved {
                Ok(m) => m.chars().take(160).collect::<String>(),
                Err(e) => format!("FAILED: {e}"),
            },
            changed.join(", "),
        );
        if saved.is_err() {
            failures.push(format!("{label}: save failed"));
        }
        if !new_broken.is_empty() {
            failures.push(format!("{label}: no longer valid Lua: {new_broken:?}"));
        }
        if !still.is_empty() {
            failures.push(format!("{label}: still set by hand after the takeover: {still:?}"));
        }

        // Taking the app out again gives every file back as it was.
        match s.command("app.removeAll", &json!({})) {
            Ok(msg) => {
                println!("  removed: {}\n", msg.unwrap_or_default());
                for part in &tree.parts {
                    let now = std::fs::read_to_string(&part.path).unwrap_or_default();
                    if now != part.text {
                        let at = now
                            .lines()
                            .zip(part.text.lines())
                            .position(|(a, b)| a != b)
                            .map_or("the end".into(), |i| format!("line {}", i + 1));
                        let name = if part.name.is_empty() { "hyprland.lua" } else { &part.name };
                        failures.push(format!(
                            "{label}: {name} is not as it was after taking the app out, from {at}"
                        ));
                    }
                }
            }
            Err(e) => failures.push(format!("{label}: taking the app out failed: {e}")),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
