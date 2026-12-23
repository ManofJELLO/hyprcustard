//! Real people's configs, run: one config in a nested Hyprland, inside
//! `scripts/sandbox`, checked three times over.
//!
//! 1. As it is: what Hyprland makes of it in a home with nothing else in
//!    it, errors and all. That is the baseline.
//! 2. After the app takes over some of its settings and an animation and
//!    saves (as tests/dotfiles.rs does): no new config errors, and the values
//!    the app wrote are the ones Hyprland now has.
//! 3. After taking the app out: every file as it was, byte for byte, and
//!    Hyprland's errors back to the baseline.
//!
//! The config is downloaded and so is never run outside the sandbox; this
//! refuses to start anywhere else. Run it through the driver, which builds
//! it, gives each config a fresh home, and hands it one connection to the
//! session's compositor:
//!
//!   scripts/dots-live <folder of cloned dotfile repos>

use std::collections::BTreeSet;
use std::os::fd::{FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use custard_core::{config_tree, hyprctl, look, motion, session::Session, theirs};
use serde_json::json;

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    let Ok(entries) = std::fs::read_dir(from) else { return };
    for e in entries.flatten() {
        let p = e.path();
        let Ok(ty) = e.file_type() else { continue };
        if ty.is_dir() {
            if e.file_name() != ".git" {
                copy_dir(&p, &to.join(e.file_name()));
            }
        } else if ty.is_file() && e.metadata().is_ok_and(|m| m.len() < 5 << 20) {
            // Wallpapers and videos left out: a config loads without them.
            let _ = std::fs::copy(&p, to.join(e.file_name()));
        }
    }
}

/// Hyprland's config errors, without line numbers (a save may move their
/// lines), one per line.
fn errors(sig: &str) -> BTreeSet<String> {
    let text = hyprctl::on_instance(sig, &["configerrors"]).unwrap_or_default();
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| {
            let mut out = String::new();
            let mut digits = false;
            for c in l.chars() {
                if c.is_ascii_digit() {
                    if !digits {
                        out.push('#');
                    }
                    digits = true;
                } else {
                    out.push(c);
                    digits = false;
                }
            }
            out
        })
        .collect()
}

fn reload(sig: &str) {
    let _ = hyprctl::on_instance(sig, &["reload"]);
    std::thread::sleep(Duration::from_millis(1500));
}

/// The programs running in the sandbox other than this test and Hyprland:
/// what the config started.
fn started() -> Vec<String> {
    let me = std::process::id().to_string();
    let mut out: Vec<String> = std::fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().chars().all(|c| c.is_ascii_digit()))
        .filter(|e| e.file_name().to_string_lossy() != me)
        .filter_map(|e| std::fs::read_to_string(e.path().join("comm")).ok())
        .map(|c| c.trim().to_string())
        .filter(|c| !["bwrap", "Hyprland", "dotfiles_live", "hyprctl"].contains(&c.as_str()))
        .collect();
    out.sort();
    out.dedup();
    out
}

fn start(wrapper: &Path, fd: i32, log: &Path) -> (Child, String) {
    let mut child = Command::new("Hyprland")
        .arg("-c")
        .arg(wrapper)
        .env("WAYLAND_SOCKET", fd.to_string())
        .env_remove("CUSTARD_PARENT_FD")
        .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
        .env_remove("NOTIFY_SOCKET")
        .stdin(Stdio::null())
        .stdout(std::fs::File::create(log).map(Stdio::from).unwrap_or(Stdio::null()))
        .stderr(Stdio::null())
        .spawn()
        .expect("start a nested Hyprland");
    // Hyprland has its copy of the connection; nothing else here gets one.
    // SAFETY: the fd was handed to this process for this one use, and
    // nothing else in it holds or closes it.
    drop(unsafe { OwnedFd::from_raw_fd(fd) });
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Some(i) = hyprctl::instances().ok().and_then(|v| v.into_iter().next()) {
            std::env::set_var("HYPRLAND_INSTANCE_SIGNATURE", &i.instance);
            std::thread::sleep(Duration::from_millis(800));
            hyprctl::on_instance(&i.instance, &["output", "create", "headless"]).unwrap();
            // Time for the config's own start-up programs.
            std::thread::sleep(Duration::from_millis(2500));
            return (child, i.instance);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!("the nested Hyprland did not come up; see {}", log.display());
}

fn close_to(a: &look::LookValue, b: &look::LookValue) -> bool {
    match (a.to_json(), b.to_json()) {
        (x, y) if x == y => true,
        (serde_json::Value::Number(x), serde_json::Value::Number(y)) => {
            (x.as_f64().unwrap_or(0.0) - y.as_f64().unwrap_or(0.0)).abs() < 1e-3
        }
        _ => false,
    }
}

#[test]
#[ignore = "runs a downloaded config: only inside scripts/sandbox, through scripts/dots-live"]
fn a_real_config_loads_after_a_save_and_after_taking_the_app_out() {
    assert_eq!(
        std::env::var("CUSTARD_SANDBOX").as_deref(),
        Ok("1"),
        "this runs a downloaded config: run it through scripts/dots-live, never directly"
    );
    let source = PathBuf::from(std::env::var("HYPRCUSTARD_LIVE_CONFIG").unwrap());
    let out = PathBuf::from(std::env::var("HYPRCUSTARD_LIVE_OUT").unwrap());
    let fd: i32 = std::env::var("CUSTARD_PARENT_FD").unwrap().parse().unwrap();
    let home = PathBuf::from(std::env::var("HOME").unwrap());

    // Laid out where it expects to be: the hypr folder and its siblings
    // (scripts, bars, themes) under ~/.config.
    let config_home = home.join(".config");
    for e in std::fs::read_dir(source.parent().unwrap()).unwrap().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name() != ".git" {
            copy_dir(&e.path(), &config_home.join(e.file_name()));
        }
    }
    let dir = config_home.join("hypr");
    let main = dir.join("hyprland.lua");
    // Its only screen headless, whatever the config says about screens; an
    // error in the config still reaches Hyprland's error list. Beside the
    // config, as Hyprland looks for `require`d modules next to the file it
    // was started with.
    let wrapper = dir.join(".custard-live.lua");
    std::fs::write(
        &wrapper,
        format!(
            "hl.monitor({{ output = \"WAYLAND-1\", disabled = true }})\n\
             local ok, err = pcall(dofile, \"{main}\")\n\
             hl.monitor({{ output = \"WAYLAND-1\", disabled = true }})\n\
             if not ok then error(err, 0) end\n",
            main = main.display()
        ),
    )
    .unwrap();
    let (mut child, sig) = start(&wrapper, fd, &out.join("hyprland.log"));
    // Read once the config's own programs have run: some write into it
    // (ML4W's matugen rewrites colors.lua from the wallpaper).
    let originals = config_tree::read(&main);
    let mut failures = Vec::new();
    let mut summary = Vec::new();

    // 1. As it is.
    let baseline = errors(&sig);
    let programs = started();
    summary.push(format!(
        "as it is: {} files, {} config errors; started {:?}",
        originals.parts.len(),
        baseline.len(),
        programs
    ));
    for e in &baseline {
        summary.push(format!("  error: {}", e.chars().take(160).collect::<String>()));
    }
    let _ = std::fs::write(
        out.join("errors-before.txt"),
        baseline.iter().cloned().collect::<Vec<_>>().join("\n"),
    );

    // 2. The app takes some of it over and saves.
    let values: Vec<theirs::HandValue> =
        originals.gather(theirs::hand_values, |v, f| v.file = f.into());
    let anims = originals.gather(motion::hand_animations, |a, f| a.file = f.into());
    let before = look::read_live().unwrap_or_default();
    // Files still changing by themselves: the config's programs, not the app.
    let own: Vec<PathBuf> = originals
        .parts
        .iter()
        .filter(|p| std::fs::read_to_string(&p.path).unwrap_or_default() != p.text)
        .map(|p| p.path.clone())
        .collect();
    let mut s = Session::load();
    s.settings.live_look_edits = false;
    s.settings.backups_to_keep = 0;
    let mut taken: Vec<(String, look::LookValue)> = Vec::new();
    for v in values.iter().filter(|v| v.alone && !look::guarded(&v.key)) {
        if taken.len() == 3 || taken.iter().any(|(k, _)| *k == v.key) {
            continue;
        }
        let Some(opt) = look::find(&v.key) else { continue };
        let value = look::default_of(opt);
        // Only a change Hyprland would show: not one to the value it has.
        if before.get(&v.key).is_none_or(|have| close_to(have, &value)) {
            continue;
        }
        if s.command("look.set", &json!({ "key": v.key, "value": value.to_json() })).is_ok() {
            taken.push((v.key.clone(), value));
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
    match s.save() {
        Ok(m) => summary.push(format!("save: {}", m.chars().take(160).collect::<String>())),
        Err(e) => failures.push(format!("save failed: {e}")),
    }
    reload(&sig);
    if let Ok(Some(status)) = child.try_wait() {
        failures.push(format!("Hyprland exited after the save's reload: {status}"));
    }
    let saved = errors(&sig);
    let new: Vec<&String> = saved.difference(&baseline).collect();
    if !new.is_empty() {
        failures.push(format!("new config errors after the save: {new:#?}"));
    }
    let live = look::read_live().unwrap_or_default();
    let mut took = Vec::new();
    for (key, want) in &taken {
        match live.get(key) {
            Some(have) if close_to(have, want) => took.push(key.clone()),
            have => failures.push(format!("{key}: the app wrote {want:?}, Hyprland has {have:?}")),
        }
    }
    summary.push(format!(
        "after the save: {} config errors ({} new); took {:?}{}",
        saved.len(),
        new.len(),
        took,
        leaf.map(|l| format!(" and animation {l}")).unwrap_or_default()
    ));

    // 3. Taken out again.
    match s.command("app.removeAll", &json!({})) {
        Ok(m) => summary.push(format!("removed: {}", m.unwrap_or_default())),
        Err(e) => failures.push(format!("taking the app out failed: {e}")),
    }
    for part in &originals.parts {
        let now = std::fs::read_to_string(&part.path).unwrap_or_default();
        let name = if part.name.is_empty() { "hyprland.lua" } else { &part.name };
        if now != part.text && own.contains(&part.path) {
            summary.push(format!("{name} changed by itself during the test: not compared"));
        } else if now != part.text {
            failures.push(format!("{name} is not as it was after taking the app out"));
        }
    }
    reload(&sig);
    let removed = errors(&sig);
    if removed != baseline {
        failures.push(format!(
            "config errors after taking the app out differ: gained {:#?}, lost {:#?}",
            removed.difference(&baseline).collect::<Vec<_>>(),
            baseline.difference(&removed).collect::<Vec<_>>()
        ));
    }
    summary.push(format!("after taking it out: {} config errors", removed.len()));

    let _ = child.kill();
    let _ = child.wait();
    println!("--- summary\n{}\n--- end", summary.join("\n"));
    assert!(failures.is_empty(), "{failures:#?}");
}
