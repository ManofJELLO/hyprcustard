//! An update reaching a running bar without the window being opened: the
//! bar runs `hyprcustard --update-bar` as it starts, which rewrites files
//! older than this version and starts the bar again on them, once.
//!
//! In a nested Hyprland without XWayland, with config folders of its own,
//! so the session's bar and config are never touched.
//!
//! cargo build -p custard-gui && \
//!     cargo test -p custard-core --test bar_update_nested -- --ignored

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use custard_core::bar::{self, BarSettings, Machine};
use custard_core::colors::named;
use custard_core::hyprctl;

struct Kill(Vec<Child>);
impl Drop for Kill {
    fn drop(&mut self) {
        for c in &mut self.0 {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn wait_for<T>(secs: u64, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(secs) {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

/// Point every folder the app and the bar use into `root`.
fn isolate(c: &mut Command, root: &Path, path: &str) {
    c.env("HOME", root.join("home"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("GSETTINGS_BACKEND", "memory")
        .env("PATH", path)
        .env_remove("DISPLAY")
        .env_remove("DBUS_SESSION_BUS_ADDRESS");
}

#[test]
#[ignore = "starts a nested Hyprland and Quickshell"]
fn a_bar_on_older_files_updates_itself_and_restarts_once() {
    let program = bar::program().expect("Quickshell is installed");
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for d in ["home", "config", "cache", "state", "data", "bin"] {
        std::fs::create_dir_all(root.join(d)).unwrap();
    }
    // The app as built from this tree (`cargo build` first), or the one
    // `CUSTARD_APP` names, as the bar finds it.
    let app = std::env::var_os("CUSTARD_APP").map(std::path::PathBuf::from).unwrap_or_else(|| {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/hyprcustard")
    });
    assert!(app.is_file(), "build the app first: {}", app.display());
    std::os::unix::fs::symlink(&app, root.join("bin/hyprcustard")).unwrap();
    let path = format!("{}:{}", root.join("bin").display(), std::env::var("PATH").unwrap());
    let config = root.join("nested.lua");
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.monitor({ output = \"\", mode = \"1600x500\", position = \"0x0\", scale = 1 })\n\
         hl.config({ xwayland = { enabled = false } })\n",
    )
    .unwrap();

    // The bar, as an older version left it.
    let home = root.join("config");
    let scheme = named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
    bar::install(&home, &BarSettings::default(), &Machine::default(), &scheme).unwrap();
    let stamp = bar::dir(&home).join(bar::STAMP);
    let text = std::fs::read_to_string(&stamp).unwrap();
    let (_, files) = text.split_once('\n').unwrap();
    std::fs::write(&stamp, format!("0.12.0\n{files}")).unwrap();
    assert!(bar::stale(&home));
    // A bar in another folder, a copy or a test's, is left alone.
    let other = root.join("other");
    std::fs::create_dir(&other).unwrap();
    let mut alone = Command::new(&app);
    alone.arg("--update-bar").arg(&other);
    isolate(&mut alone, root, &path);
    assert!(alone.status().unwrap().success());
    assert!(bar::stale(&home), "another folder's bar does not update this one");

    let mut hypr = Command::new("Hyprland");
    hypr.arg("-c")
        .arg(&config)
        .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
        .env_remove("NOTIFY_SOCKET");
    isolate(&mut hypr, root, &path);
    let hypr = hypr.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    let mut guard = Kill(vec![hypr.expect("start a nested Hyprland")]);
    let pid = guard.0[0].id() as i64;
    let nested = wait_for(15, || hyprctl::instances().ok()?.into_iter().find(|i| i.pid == pid))
        .expect("the nested Hyprland came up");
    hyprctl::on_instance(&nested.instance, &["output", "create", "headless"]).unwrap();

    let log = std::fs::File::create(root.join("qs.log")).unwrap();
    let mut qs = Command::new(&program);
    qs.arg("-p").arg(bar::dir(&home));
    isolate(&mut qs, root, &path);
    let qs = qs
        .env("WAYLAND_DISPLAY", &nested.wl_socket)
        .env("HYPRLAND_INSTANCE_SIGNATURE", &nested.instance)
        .env("QT_QPA_PLATFORM", "wayland")
        .stdin(Stdio::null())
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .expect("start Quickshell");
    let first = qs.id();
    guard.0.push(qs);

    // It updates its files, and the first bar gives way to one on them.
    let current = custard_core::VERSION;
    wait_for(20, || bar::installed_version(&home).filter(|v| v == current))
        .expect("the files were rewritten for this version");
    let second = wait_for(20, || {
        let pids = bar::running_pids(&home);
        (pids.len() == 1 && pids[0] != first).then(|| pids[0])
    });
    let log = std::fs::read_to_string(root.join("qs.log")).unwrap_or_default();
    let second = second.unwrap_or_else(|| {
        panic!("a new bar replaced the first: {:?}\n{log}", bar::running_pids(&home))
    });
    assert!(guard.0[1].try_wait().unwrap().is_some(), "the first bar is gone");

    // The new bar, on current files, asks again and is left alone.
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(bar::running_pids(&home), vec![second], "restarted once");
    let layers = hyprctl::on_instance(&nested.instance, &["layers", "-j"]).unwrap();
    assert!(layers.contains(bar::BAR_LAYER), "the bar is on screen: {layers}");

    let _ = Command::new("kill").arg(second.to_string()).status();
}
