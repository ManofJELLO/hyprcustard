//! A new user's first run, in a real Hyprland: no config at all, then
//! Hyprland's own example config, then a change on each page that writes to
//! it, saved and reloaded, and finally a fresh start from what was saved.
//!
//! Everything happens in a scratch home folder (`HOME` and every `XDG_*`
//! folder point into it), and in a nested, headless Hyprland whose own output
//! is disabled before it opens, so nothing appears on screen and nothing of
//! yours is read or written. gsettings is kept in memory, and colors are
//! only wired into Hyprland, so no running program of yours is signaled. Ignored by default because it needs
//! Hyprland, Quickshell and a Wayland session:
//!
//! cargo test -p custard-core --test first_run_nested -- --ignored --nocapture

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use custard_core::{colors, hyprctl, session::Session};
use serde_json::{json, Value};

/// A folder of programs that do nothing, put first on the nested Hyprland's
/// `PATH`: `systemctl` and `dbus-update-activation-environment`. An
/// `hl.env(name, value, true)` line, such as the cursor block's, runs both,
/// and a nested Hyprland runs them too, which would hand the test's cursor to
/// the real session's systemd and D-Bus.
fn no_session_env(home: &Path) -> std::ffi::OsString {
    use std::os::unix::fs::PermissionsExt;
    let bin = home.join(".no-session-env");
    std::fs::create_dir_all(&bin).unwrap();
    for name in ["systemctl", "dbus-update-activation-environment"] {
        let p = bin.join(name);
        std::fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut path = bin.into_os_string();
    if let Some(rest) = std::env::var_os("PATH") {
        path.push(":");
        path.push(rest);
    }
    path
}

/// Start a nested Hyprland on `config`, with `home` as its home folder.
fn start(config: &Path, home: &Path, log: &Path) -> (Child, String) {
    let before = hyprctl::instances().unwrap_or_default();
    let mut child = Command::new("Hyprland")
        .env("PATH", no_session_env(home))
        .arg("-c")
        .arg(config)
        .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
        .env_remove("NOTIFY_SOCKET")
        .env_remove("HYPRLAND_CMD")
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .stdin(Stdio::null())
        .stdout(std::fs::File::create(log).map(Stdio::from).unwrap_or(Stdio::null()))
        .stderr(Stdio::null())
        .spawn()
        .expect("start a nested Hyprland");
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(now) = hyprctl::instances() {
            if let Some(new) = now.iter().find(|i| !before.iter().any(|b| b.instance == i.instance))
            {
                std::env::set_var("HYPRLAND_INSTANCE_SIGNATURE", &new.instance);
                std::thread::sleep(Duration::from_millis(800));
                hyprctl::on_instance(&new.instance, &["output", "create", "headless"]).unwrap();
                return (child, new.instance.clone());
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!("the nested Hyprland did not come up; see {}", log.display());
}

/// Stop the nested instance this test started, and clear its runtime folder.
fn stop(mut child: Child, sig: &str) {
    let _ = Command::new("kill").arg(child.id().to_string()).status();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if child.try_wait().ok().flatten().is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    if let Some(run) = std::env::var_os("XDG_RUNTIME_DIR") {
        let _ = std::fs::remove_dir_all(PathBuf::from(run).join("hypr").join(sig));
    }
}

fn ctl(args: &[&str]) -> String {
    let out = Command::new("hyprctl").args(args).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn reload() -> String {
    ctl(&["reload"]);
    std::thread::sleep(Duration::from_millis(700));
    ctl(&["configerrors"])
}

/// Hyprland's answer for one option, as JSON.
fn option(key: &str) -> Value {
    serde_json::from_str(&ctl(&["-j", "getoption", key])).unwrap_or(Value::Null)
}

fn luac_ok(path: &Path) -> Result<(), String> {
    let out = Command::new("luac").args(["-p", "-o", "/dev/null"]).arg(path).output().unwrap();
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).into_owned())
    }
}

/// Run a command the way a page does: a change that waits to be kept is kept.
fn run(s: &mut Session, name: &str, payload: Value) -> Option<String> {
    let out = s.command(name, &payload).unwrap_or_else(|e| panic!("{name}: {e}"));
    if s.state()["guard"].is_object() {
        s.command("look.guardKeep", &json!({})).unwrap();
    }
    if let Some(m) = &out {
        eprintln!("  {name}: {m}");
    }
    out
}

fn no_errors(what: &str, errors: &str, problems: &mut Vec<String>) {
    let e = errors.trim();
    if !e.is_empty() && e != "[]" {
        problems.push(format!("{what}: config errors: {e}"));
    }
}

#[test]
#[ignore = "starts a nested Hyprland: see the top of the file"]
fn a_new_user_starts_from_the_example_and_every_page_saves() {
    let scratch = tempfile::tempdir().unwrap();
    let home = scratch.path().join("home");
    let cfg_home = home.join(".config");
    std::fs::create_dir_all(&cfg_home).unwrap();
    for (var, sub) in [
        ("HOME", ""),
        ("XDG_CONFIG_HOME", ".config"),
        ("XDG_DATA_HOME", ".local/share"),
        ("XDG_STATE_HOME", ".local/state"),
        ("XDG_CACHE_HOME", ".cache"),
    ] {
        std::env::set_var(var, home.join(sub));
    }
    // gsettings writes go to the session's dconf service, which is shared
    // with the desktop whatever HOME says: keep them in this process.
    std::env::set_var("GSETTINGS_BACKEND", "memory");
    let config = cfg_home.join("hypr/hyprland.lua");
    let log = scratch.path().join("hyprland.log");
    // The nested instance's own config: the user's, when there is one, then
    // its window turned off so it runs headless.
    let wrapper = scratch.path().join("nest.lua");
    let off = "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n";
    std::fs::write(&wrapper, off).unwrap();

    let (child, sig) = start(&wrapper, &home, &log);
    let mut problems = Vec::new();
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // 1. No config at all: the app explains, offers the example, and
        //    writes nothing.
        let mut s = Session::load();
        s.settings.backups_to_keep = 2;
        let setup = s.state()["setup"].clone();
        eprintln!("no config: {setup}");
        assert_eq!(setup["state"], "missing");
        assert_eq!(setup["example"], true);
        run(&mut s, "look.set", json!({ "key": "general.gaps_in", "value": 2 }));
        assert!(s.save().is_err(), "saved with no config");
        assert!(!config.exists(), "a config was made up");

        // 2. Start from the example.
        run(&mut s, "setup.startFromExample", json!({}));
        let example = std::fs::read_to_string("/usr/share/hypr/hyprland.lua").unwrap();
        assert_eq!(std::fs::read_to_string(&config).unwrap(), example);
        std::fs::write(&wrapper, format!("dofile({:?})\n{off}", config.to_string_lossy())).unwrap();
        no_errors("the example as it comes", &reload(), &mut problems);

        // 3. A fresh session sees a ready config and the example's settings.
        let mut s = Session::load();
        s.settings.backups_to_keep = 2;
        let st = s.state();
        assert_eq!(st["setup"]["state"], "ready", "{}", st["setup"]);
        eprintln!(
            "example read: {} files, {} unfollowed",
            st["configFiles"]["files"].as_array().map_or(0, Vec::len),
            st["configFiles"]["unfollowed"].as_array().map_or(0, Vec::len)
        );

        // 4. A change on each page that writes to hyprland.lua.
        //    Themes: a built-in theme, then Look and Behavior on top.
        let first = st["presets"]["list"]
            .as_array()
            .or_else(|| st["presets"].as_array())
            .and_then(|l| l.first())
            .and_then(|p| p["name"].as_str())
            .map(str::to_string);
        if let Some(name) = &first {
            run(&mut s, "preset.apply", json!({ "name": name }));
        } else {
            problems.push("no built-in theme listed in state".into());
        }
        for (key, value) in [
            ("general.gaps_in", json!(3)),
            ("general.gaps_out", json!(12)),
            ("general.border_size", json!(3)),
            ("decoration.rounding", json!(14)),
            ("decoration.active_opacity", json!(0.95)),
            ("general.layout", json!("master")),
            ("misc.disable_hyprland_logo", json!(true)),
            // Input: guarded changes, kept.
            ("input.repeat_rate", json!(40)),
            ("input.sensitivity", json!(0.2)),
        ] {
            run(&mut s, "look.set", json!({ "key": key, "value": value }));
        }
        run(
            &mut s,
            "input.setKeyboard",
            json!({ "layouts": [{ "layout": "us", "variant": "" }, { "layout": "de", "variant": "" }] }),
        );
        //    Animation: a new curve, used by the example's own animation.
        run(&mut s, "curve.set", json!({ "name": "firstRun", "points": [0.2, 1, 0.3, 1] }));
        run(
            &mut s,
            "motion.set",
            json!({ "leaf": "windows", "setting": { "speed": 4, "bezier": "firstRun" } }),
        );
        //    Look rules and window and layer rules.
        run(
            &mut s,
            "rule.addLook",
            json!({ "kind": "window", "matches": { "class": "kitty" }, "effects": { "opacity": [0.9, 0.8], "rounding": 4 } }),
        );
        run(&mut s, "rule.add", json!({ "class": "pavucontrol" }));
        run(&mut s, "layer.add", json!({ "namespace": "rofi" }));
        //    Themes: save this look under a name.
        run(&mut s, "preset.save", json!({ "name": "First run" }));
        //    Cursor.
        //    The example's own size lines need no taking over: the block
        //    goes in after them.
        let msg = run(&mut s, "icons.setCursor", json!({ "theme": "Adwaita", "size": 32 }))
            .unwrap_or_default();
        if msg.contains("take") {
            problems.push(format!("the cursor wanted the example's lines taken over: {msg}"));
        }

        let msg = s.save().unwrap();
        eprintln!("saved: {msg}");
        luac_ok(&config).unwrap_or_else(|e| problems.push(format!("not valid Lua: {e}")));
        no_errors("after saving the pages", &reload(), &mut problems);
        for (key, want) in [
            ("general:gaps_in", "3"),
            ("general:border_size", "3"),
            ("decoration:rounding", "14"),
            ("general:layout", "master"),
            ("input:repeat_rate", "40"),
            ("input:kb_layout", "us,de"),
        ] {
            let got = option(key);
            if !got.to_string().contains(want) {
                problems.push(format!("{key}: wanted {want}, Hyprland has {got}"));
            }
        }

        // 5. Colors, wired into Hyprland only.
        //    From a palette: the default, the wallpaper, would be the one on
        //    the real desktop, found by its running program.
        run(&mut s, "colors.set", json!({ "source": "scheme:gruvbox-dark" }));
        let (asked, palettes) = s.colors_job();
        s.set_colors_built(&asked, colors::build(&asked, &palettes).map_err(|e| e.to_string()));
        run(&mut s, "colors.wire", json!({ "id": "hyprland" }));
        run(&mut s, "colors.apply", json!({}));
        luac_ok(&config)
            .unwrap_or_else(|e| problems.push(format!("not valid Lua after colors: {e}")));
        no_errors("after colors", &reload(), &mut problems);

        //    With title bars in the app's style, new colors have Hyprland
        //    read its config again: unsaved edits stay on the desktop.
        run(&mut s, "bars.follow", json!({ "on": true }));
        s.save().unwrap();
        let gaps = |s: &mut Session, n: i64| {
            run(s, "look.set", json!({ "key": "general.gaps_in", "value": n }));
        };
        let mut still = |what: &str, n: i64| {
            let got = option("general:gaps_in");
            if !got.to_string().contains(&n.to_string()) {
                problems.push(format!("{what}: the unsaved gap of {n} is now {got}"));
            }
        };
        gaps(&mut s, 17);
        run(&mut s, "colors.apply", json!({}));
        still("after applying colors", 17);
        run(&mut s, "preset.save", json!({ "name": "Colored", "parts": ["look", "colors"] }));
        gaps(&mut s, 21);
        run(
            &mut s,
            "preset.apply",
            json!({ "file": cfg_home.join("hyprcustard/hypr-themes/colored.json") }),
        );
        still("after a theme with colors", 17);
        run(&mut s, "look.discard", json!({}));
        run(&mut s, "bars.follow", json!({ "on": false }));
        s.save().unwrap();

        // 6. The bar, set up and started at login.
        run(&mut s, "bar.install", json!({}));
        run(&mut s, "bar.login", json!({ "on": true }));
        luac_ok(&config)
            .unwrap_or_else(|e| problems.push(format!("not valid Lua after the bar: {e}")));
        no_errors("after the bar", &reload(), &mut problems);

        // 7. The whole file once more, saved again with nothing changed:
        //    nothing should move.
        let stamp = |t: String| -> String {
            t.lines()
                .filter(|l| !l.starts_with("-- Generated by hyprcustard"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let before = std::fs::read_to_string(&config).unwrap();
        let mut again = Session::load();
        again.settings.backups_to_keep = 2;
        again.save().unwrap();
        let after = std::fs::read_to_string(&config).unwrap();
        let raw = after.clone();
        let (before, after) = (stamp(before), stamp(after));
        if before != after {
            problems.push("a second save with nothing changed rewrote the config".into());
            if let Some(out) = std::env::var_os("CUSTARD_FIRST_RUN_OUT") {
                std::fs::write(Path::new(&out).join("before.lua"), &before).unwrap();
                std::fs::write(Path::new(&out).join("after.lua"), &after).unwrap();
            }
        }
        if let Some(out) = std::env::var_os("CUSTARD_FIRST_RUN_OUT") {
            std::fs::write(Path::new(&out).join("saved.lua"), &raw).unwrap();
        }
    }));

    stop(child, &sig);
    if let Err(e) = outcome {
        std::fs::copy(&config, std::env::temp_dir().join("first_run_failed.lua")).ok();
        std::panic::resume_unwind(e);
    }

    // 8. A fresh start from what was saved: the way the user's next login
    //    goes, exec lines and all.
    let (child, sig) = start(&wrapper, &home, &log);
    no_errors("a fresh start", &ctl(&["configerrors"]), &mut problems);
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut layers = String::new();
    while Instant::now() < deadline {
        layers = ctl(&["layers"]);
        if layers.contains("hyprcustard-bar") {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    let gaps = option("general:gaps_in");
    // What a program started at login is given: the bar's environment.
    let bar_env = Command::new("pgrep")
        .args(["-f", &format!("qs -p {}", home.display())])
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().map(str::to_string))
        .and_then(|pid| std::fs::read(format!("/proc/{pid}/environ")).ok())
        .map(|raw| String::from_utf8_lossy(&raw).replace('\0', "\n"))
        .unwrap_or_default();

    // 9. Taking hyprcustard out again leaves Hyprland's example as it came.
    let removed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut s = Session::load();
        s.command("app.removePlan", &json!({})).unwrap();
        eprintln!("removal plan: {}", s.state()["removal"]);
        let msg = s.command("app.removeAll", &json!({})).unwrap().unwrap_or_default();
        eprintln!("removed: {msg}");
        let errors = reload();
        let example = std::fs::read_to_string("/usr/share/hypr/hyprland.lua").unwrap();
        let now = std::fs::read_to_string(&config).unwrap();
        (errors, now == example, now)
    }));
    stop(child, &sig);
    match removed {
        Ok((errors, same, now)) => {
            no_errors("after taking hyprcustard out", &errors, &mut problems);
            if !same {
                problems.push("taking hyprcustard out did not leave the example as it was".into());
                if let Some(out) = std::env::var_os("CUSTARD_FIRST_RUN_OUT") {
                    std::fs::write(Path::new(&out).join("removed.lua"), &now).unwrap();
                }
            }
        }
        Err(e) => problems.push(format!("taking hyprcustard out panicked: {e:?}")),
    }
    for want in ["XCURSOR_THEME=Adwaita", "XCURSOR_SIZE=32", "HYPRCURSOR_SIZE=32"] {
        if !bar_env.lines().any(|l| l == want) {
            let got: Vec<&str> = bar_env.lines().filter(|l| l.contains("CURSOR")).collect();
            problems.push(format!("a program started at login lacks {want}: {got:?}"));
        }
    }
    if !layers.contains("hyprcustard-bar") {
        problems.push(format!("no bar on a fresh start; layers:\n{layers}"));
    }
    if !gaps.to_string().contains('3') {
        problems.push(format!("gaps_in on a fresh start: {gaps}"));
    }

    assert!(problems.is_empty(), "problems:\n{}", problems.join("\n"));
}
