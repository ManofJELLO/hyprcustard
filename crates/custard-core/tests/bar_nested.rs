//! hyprcustard's bar, run by a real Quickshell in a real Hyprland.
//!
//! Sets the bar up in a scratch folder, starts a nested, headless Hyprland
//! (its own output is disabled before it opens, so nothing appears on
//! screen), runs the bar there with `qs -p`, and checks that it loads with no
//! QML errors, sits where its settings say, and follows a change to them
//! without restarting. Ignored by default because it needs Hyprland,
//! Quickshell and a Wayland session:
//!
//! cargo test -p custard-core --test bar_nested -- --ignored --nocapture
//!
//! With `CUSTARD_SHOT_DIR` set, it saves a screenshot of each step there.

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use custard_core::bar::{self, BarSettings, Machine};
use custard_core::colors::{self, named};
use custard_core::hyprctl;

/// One nested Hyprland at a time: each finds its own by what instance is new,
/// so two starting together could take the same one.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct Nested {
    hyprland: Child,
    sig: String,
    socket: String,
}

impl Drop for Nested {
    /// Asked to stop first, so it takes its sockets with it; its runtime
    /// folder, which it leaves, goes after.
    fn drop(&mut self) {
        let _ = Command::new("kill").arg(self.hyprland.id().to_string()).status();
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline && matches!(self.hyprland.try_wait(), Ok(None)) {
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = self.hyprland.kill();
        let _ = self.hyprland.wait();
        if let Some(run) = std::env::var_os("XDG_RUNTIME_DIR") {
            let _ =
                std::fs::remove_dir_all(std::path::PathBuf::from(run).join("hypr").join(&self.sig));
        }
    }
}

/// Start a nested Hyprland on `config`, with no XWayland: the bar needs none,
/// and one killed with the instance leaves its X lock and sockets behind.
fn start_hyprland(config: &Path) -> Nested {
    let before = hyprctl::instances().unwrap_or_default();
    let mut text = std::fs::read_to_string(config).expect("read the nested config");
    text.push_str("hl.config({ xwayland = { enabled = false } })\n");
    std::fs::write(config, text).expect("write the nested config");
    let mut child = Command::new("Hyprland")
        .arg("-c")
        .arg(config)
        .env_remove("DISPLAY")
        .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
        .env_remove("NOTIFY_SOCKET")
        .env_remove("HYPRLAND_CMD")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start a nested Hyprland");
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        if let Ok(now) = hyprctl::instances() {
            if let Some(new) = now.iter().find(|i| !before.iter().any(|b| b.instance == i.instance))
            {
                let nested = Nested {
                    hyprland: child,
                    sig: new.instance.clone(),
                    socket: new.wl_socket.clone(),
                };
                hyprctl::on_instance(&nested.sig, &["output", "create", "headless"]).unwrap();
                std::thread::sleep(Duration::from_millis(500));
                return nested;
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!("the nested Hyprland did not come up");
}

/// The bar's layer surfaces in the nested instance: (x, y, w, h) each.
/// A session bus of the test's own, so a bar serving notifications never
/// takes the name from the desktop's notification daemon, and the desktop's
/// players never show in it. Stopped when dropped.
///
/// It starts no services: a bus of the standard session config would start
/// any service asked for from the desktop's own service files (portals,
/// darkman, a notification daemon), and those outlive the bus. darkman, so
/// started, took over the real one's control socket.
struct Bus {
    daemon: Child,
    address: String,
    _config: tempfile::TempDir,
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

fn private_bus() -> Bus {
    let config = tempfile::tempdir().unwrap();
    let file = config.path().join("bus.conf");
    std::fs::write(
        &file,
        "<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\" \
         \"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\">\n\
         <busconfig>\n\
           <type>session</type>\n\
           <listen>unix:tmpdir=/tmp</listen>\n\
           <auth>EXTERNAL</auth>\n\
           <policy context=\"default\">\n\
             <allow send_destination=\"*\" eavesdrop=\"true\"/>\n\
             <allow eavesdrop=\"true\"/>\n\
             <allow own=\"*\"/>\n\
           </policy>\n\
         </busconfig>\n",
    )
    .unwrap();
    let mut daemon = Command::new("dbus-daemon")
        .arg(format!("--config-file={}", file.display()))
        .args(["--nofork", "--print-address=1"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start dbus-daemon");
    let mut address = String::new();
    std::io::BufReader::new(daemon.stdout.take().unwrap()).read_line(&mut address).unwrap();
    Bus { daemon, address: address.trim().to_string(), _config: config }
}

fn bar_layers(sig: &str) -> Vec<(i64, i64, i64, i64)> {
    // The bar first, then its launcher and panels; a bar up to 0.37.0 has
    // the name of those too.
    let mut all = layers_named(sig, bar::BAR_LAYER);
    all.extend(layers_named(sig, bar::MENU_LAYER));
    all
}

/// The layer surfaces with this namespace, as x, y, width and height.
fn layers_named(sig: &str, namespace: &str) -> Vec<(i64, i64, i64, i64)> {
    let out = hyprctl::on_instance(sig, &["layers", "-j"]).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_default();
    let mut found = Vec::new();
    for (_, monitor) in v.as_object().into_iter().flatten() {
        for (_, level) in monitor["levels"].as_object().into_iter().flatten() {
            for layer in level.as_array().into_iter().flatten() {
                if layer["namespace"] == namespace {
                    let n = |k: &str| layer[k].as_i64().unwrap_or(-1);
                    found.push((n("x"), n("y"), n("w"), n("h")));
                }
            }
        }
    }
    found
}

/// The space Hyprland keeps clear of windows on each side of the monitor,
/// left, top, right and bottom: what the bar reserves.
fn reserved(sig: &str) -> Vec<i64> {
    let out = hyprctl::on_instance(sig, &["monitors", "-j"]).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_default();
    v.as_array()
        .and_then(|ms| ms.iter().find(|m| m["disabled"] != true))
        .and_then(|m| m["reserved"].as_array())
        .map(|r| r.iter().filter_map(|n| n.as_i64()).collect())
        .unwrap_or_default()
}

fn wait_for<T>(secs: u64, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < deadline {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

/// One row of the nested screen, each pixel as `#rrggbb`.
fn row(socket: &str, y: usize) -> Vec<String> {
    let out = Command::new("grim")
        .args(["-t", "ppm", "-"])
        .env("WAYLAND_DISPLAY", socket)
        .output()
        .expect("grim");
    // P6, width, height, max value, then RGB triples.
    let mut fields = Vec::new();
    let mut i = 0;
    while fields.len() < 4 {
        while out.stdout[i].is_ascii_whitespace() {
            i += 1;
        }
        let start = i;
        while !out.stdout[i].is_ascii_whitespace() {
            i += 1;
        }
        fields.push(String::from_utf8_lossy(&out.stdout[start..i]).into_owned());
    }
    let width: usize = fields[1].parse().unwrap();
    let at = i + 1 + 3 * y * width;
    out.stdout[at..at + 3 * width]
        .chunks(3)
        .map(|p| format!("#{:02x}{:02x}{:02x}", p[0], p[1], p[2]))
        .collect()
}

/// One pixel of the nested screen, as `#rrggbb`.
fn pixel(socket: &str, x: usize, y: usize) -> String {
    row(socket, y).swap_remove(x)
}

fn shot(socket: &str, name: &str) {
    let Some(dir) = std::env::var_os("CUSTARD_SHOT_DIR").map(PathBuf::from) else { return };
    let _ = Command::new("grim")
        .arg(dir.join(format!("{name}.png")))
        .env("WAYLAND_DISPLAY", socket)
        .status();
}

#[test]
#[ignore = "starts a nested Hyprland and Quickshell"]
fn the_bar_loads_sits_where_it_is_told_and_follows_its_settings() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let qs = bar::program().expect("Quickshell is installed");
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("config");
    let config = dir.path().join("nested.lua");
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.monitor({ output = \"\", mode = \"1600x500\", position = \"0x0\", scale = 1 })\n",
    )
    .unwrap();

    let scheme = named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
    let machine = Machine { nerd_font: true, ..Default::default() };
    // Opaque, so a pixel of the bar is the scheme's background exactly.
    let mut settings = BarSettings { opacity: 1.0, ..Default::default() };
    bar::install(&home, &settings, &machine, &scheme).unwrap();

    let bus = private_bus();
    let nested = start_hyprland(&config);
    let log_path = dir.path().join("qs.log");
    let log = std::fs::File::create(&log_path).unwrap();
    let mut qs = Command::new(&qs)
        .arg("-p")
        .arg(bar::dir(&home))
        .env("WAYLAND_DISPLAY", &nested.socket)
        .env("HYPRLAND_INSTANCE_SIGNATURE", &nested.sig)
        .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
        .env("QT_QPA_PLATFORM", "wayland")
        .stdin(Stdio::null())
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .expect("start Quickshell");

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // The spaces set on the Bar page are measured to the box. The flat
        // style keeps 4px around the box for its shadow, inside the surface:
        // on the screen's side that room comes out of the space set there.
        const ROOM: i64 = 4;
        let edge = i64::from(settings.edge_margin);
        let height = i64::from(settings.height);
        let edge_room = ROOM.min(edge);
        let tall = edge_room + height + ROOM;
        let top = wait_for(10, || bar_layers(&nested.sig).first().copied())
            .expect("the bar maps a layer surface");
        assert_eq!((top.1, top.3), (edge - edge_room, tall), "at the top: {top:?}");
        assert_eq!(top.2, 1600, "the whole width");
        // Windows are kept clear of the box only, not of the shadow's room.
        let kept = edge + height;
        wait_for(5, || (reserved(&nested.sig) == [0, kept, 0, 0]).then_some(()))
            .unwrap_or_else(|| panic!("{kept} kept clear at the top: {:?}", reserved(&nested.sig)));
        // The box, opaque, starts the edge's space down: its first row is
        // the scheme's background once Hyprland's fade-in is over, and the
        // row above it, the shadow's room, is not.
        let bg = scheme.role("background").to_string();
        let box_row = |y: i64| pixel(&nested.socket, 800, y as usize);
        wait_for(5, || (box_row(edge + 1) == bg && box_row(edge - 2) != bg).then_some(()))
            .unwrap_or_else(|| {
                shot(&nested.socket, "bar-top");
                panic!(
                    "the box does not start at {edge}: {} above, {}",
                    box_row(edge - 2),
                    box_row(edge + 1)
                )
            });
        shot(&nested.socket, "bar-top");

        // A change to its settings moves it, without a restart.
        settings.position = "bottom".into();
        settings.side_margin = 100;
        bar::write_settings(&home, &settings, &machine).unwrap();
        let bottom = wait_for(5, || bar_layers(&nested.sig).first().copied().filter(|l| l.1 > 200))
            .expect("the bar moves to the bottom");
        shot(&nested.socket, "bar-bottom");
        assert_eq!(bottom.1 + bottom.3, 500 - (edge - edge_room), "{bottom:?}");
        let side = 100 - ROOM;
        assert_eq!((bottom.0, bottom.2), (side, 1600 - 2 * side), "{bottom:?}");
        wait_for(5, || (reserved(&nested.sig) == [0, 0, 0, kept]).then_some(()))
            .unwrap_or_else(|| panic!("{kept} kept clear below: {:?}", reserved(&nested.sig)));

        // Space kept clear on the windows' side: more is reserved, and the
        // surface, which holds only the box and its shadow, stays the same.
        settings.window_gap = 6;
        bar::write_settings(&home, &settings, &machine).unwrap();
        wait_for(5, || (reserved(&nested.sig) == [0, 0, 0, kept + 6]).then_some(()))
            .unwrap_or_else(|| panic!("the gap is not kept clear: {:?}", reserved(&nested.sig)));
        assert_eq!(bar_layers(&nested.sig).first().map(|l| l.3), Some(tall), "same surface");
        shot(&nested.socket, "bar-gap");
        settings.window_gap = 0;
        bar::write_settings(&home, &settings, &machine).unwrap();
        wait_for(5, || (reserved(&nested.sig) == [0, 0, 0, kept]).then_some(()))
            .expect("the gap goes again");

        // Words instead of icons, and fewer modules: still no errors.
        settings.icons = "text".into();
        settings.modules = vec!["clock".into(), "notifications".into()];
        settings.stat = "cpu_temp".into();
        bar::write_settings(&home, &settings, &Machine { nerd_font: false, ..machine.clone() })
            .unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        shot(&nested.socket, "bar-text");

        // No line before the reading: the bar is kept narrow.
        let edge_row = (bottom.1 + bottom.3 / 2) as usize;
        let green = scheme.base(0xB).to_string();
        let greens = row(&nested.socket, edge_row).iter().filter(|p| **p == green).count();
        assert_eq!(greens, 0, "a green edge before the reading");
        settings.modules = vec!["clock".into(), "volume".into()];
        bar::write_settings(&home, &settings, &Machine { nerd_font: false, ..machine.clone() })
            .unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        shot(&nested.socket, "bar-no-notes");

        // A new scheme shows at once, the bar's own surface kept: the middle
        // of the bar, empty with no window open, is the scheme's background.
        let (mx, my) = (800, (bottom.1 + bottom.3 / 2) as usize);
        assert_eq!(pixel(&nested.socket, mx, my), scheme.role("background"));
        let gruvbox = named::builtins().iter().find(|n| n.id == "gruvbox-dark").unwrap().scheme();
        bar::write_colors(&home, &gruvbox).unwrap();
        let want = gruvbox.role("background").to_string();
        wait_for(5, || (pixel(&nested.socket, mx, my) == want).then_some(()))
            .unwrap_or_else(|| panic!("the bar did not turn {want}"));
        shot(&nested.socket, "bar-recolored");
        assert_eq!(bar_layers(&nested.sig).len(), 1, "still one bar");

        // Asking for light turns a dark scheme's bar light at once, from the
        // other kind colors.json carries; following the colors turns it back.
        settings.mode = "light".into();
        bar::write_settings(&home, &settings, &machine).unwrap();
        let light = colors::scheme::flipped(&gruvbox).role("background").to_string();
        wait_for(5, || (pixel(&nested.socket, mx, my) == light).then_some(()))
            .unwrap_or_else(|| panic!("the bar did not turn light ({light})"));
        shot(&nested.socket, "bar-light");
        settings.mode = "auto".into();
        bar::write_settings(&home, &settings, &machine).unwrap();
        wait_for(5, || (pixel(&nested.socket, mx, my) == want).then_some(()))
            .unwrap_or_else(|| panic!("the bar did not go back to {want}"));

        // The launcher and the power menu open and close over IPC, centered
        // on the screen, and only one at a time of each.
        settings.icons = "glyphs".into();
        settings.modules = BarSettings::default().modules;
        bar::write_settings(&home, &settings, &machine).unwrap();
        let program = bar::program().unwrap();
        let ipc = |target: &str, call: &str| {
            let out = Command::new(&program)
                .args(["ipc", "-p"])
                .arg(bar::dir(&home))
                .args(["call", target, call])
                // It looks for the bar on this display only.
                .env("WAYLAND_DISPLAY", &nested.socket)
                .output()
                .unwrap();
            assert!(out.status.success(), "qs ipc call {target} {call}: {out:?}");
        };
        for (target, name) in [("launcher", "launcher"), ("power", "power-menu")] {
            ipc(target, "toggle");
            let menu = wait_for(5, || {
                let layers = bar_layers(&nested.sig);
                (layers.len() == 2).then(|| layers.into_iter().find(|l| l.2 < 1400).unwrap())
            })
            .unwrap_or_else(|| panic!("the {name} did not open: {:?}", bar_layers(&nested.sig)));
            assert!((menu.0 + menu.2 / 2 - 800).abs() <= 1, "{name} centered across: {menu:?}");
            // Centered in the room the bar leaves windows: here the bar is
            // at the bottom, so the menu is above the box and clear of it.
            let room = 500 - reserved(&nested.sig)[3];
            assert!((menu.1 + menu.3 / 2 - room / 2).abs() <= 1, "{name} centered down: {menu:?}");
            std::thread::sleep(Duration::from_millis(600));
            shot(&nested.socket, name);
            if target == "launcher" {
                let out = Command::new(&program)
                    .args(["ipc", "-p"])
                    .arg(bar::dir(&home))
                    .args(["call", "launcher", "search", "term"])
                    .env("WAYLAND_DISPLAY", &nested.socket)
                    .output()
                    .unwrap();
                assert!(out.status.success(), "{out:?}");
                std::thread::sleep(Duration::from_millis(400));
                shot(&nested.socket, "launcher-search");
            }
            ipc(target, "open");
            assert_eq!(bar_layers(&nested.sig).len(), 2, "opening it again adds none");
            ipc(target, "toggle");
            wait_for(5, || (bar_layers(&nested.sig).len() == 1).then_some(()))
                .unwrap_or_else(|| panic!("the {name} did not close"));
        }

        // The launcher as a grid of icons: still centered, still one window.
        settings.launcher_layout = "grid".into();
        bar::write_settings(&home, &settings, &machine).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        ipc("launcher", "toggle");
        let menu = wait_for(5, || {
            let layers = bar_layers(&nested.sig);
            (layers.len() == 2).then(|| layers.into_iter().find(|l| l.2 < 1400).unwrap())
        })
        .unwrap_or_else(|| panic!("the grid launcher did not open: {:?}", bar_layers(&nested.sig)));
        assert!((menu.0 + menu.2 / 2 - 800).abs() <= 1, "grid launcher centered across: {menu:?}");
        std::thread::sleep(Duration::from_millis(600));
        shot(&nested.socket, "launcher-grid");
        ipc("launcher", "toggle");
        wait_for(5, || (bar_layers(&nested.sig).len() == 1).then_some(()))
            .unwrap_or_else(|| panic!("the grid launcher did not close"));
        settings.launcher_layout = "list".into();

        // Neumorphic, with the menus in the top right corner: the bar grows
        // to make room for its shadow, and each menu sits a margin from the
        // corner (the bar is at the bottom, so nothing is above them).
        // The shadow's room on the sides comes out of their 100px, on the
        // screen's edge out of its 4px, and windows still keep clear of the
        // box only. Returns the room on the windows' side.
        let grows_for_shadow = |style: &str| -> i64 {
            let surface = wait_for(5, || {
                bar_layers(&nested.sig).first().copied().filter(|l| l.3 > tall && l.0 < side)
            })
            .unwrap_or_else(|| {
                panic!("the {style} bar did not grow: {:?}", bar_layers(&nested.sig))
            });
            let room = surface.3 - edge_room - height;
            assert!(room > ROOM, "{style}: {room}px for the shadow, from {surface:?}");
            assert_eq!(surface.0, 100 - room, "{style}: the side's room: {surface:?}");
            assert_eq!(surface.1 + surface.3, 500 - (edge - edge_room), "{style}: {surface:?}");
            assert_eq!(reserved(&nested.sig), [0, 0, 0, kept], "{style}: the box only");
            room
        };
        settings.style = "neumorphic".into();
        settings.menu_position = "top-right".into();
        settings.menu_margin = 20;
        settings.power_layout = "column".into();
        settings.power_items = ["lock", "reboot", "shutdown"].map(String::from).to_vec();
        settings.launcher_icons = false;
        settings.launcher_rows = 5;
        bar::write_settings(&home, &settings, &machine).unwrap();
        let soft_room = grows_for_shadow("neumorphic");
        std::thread::sleep(Duration::from_millis(500));
        shot(&nested.socket, "bar-neumorphic");
        for (target, name) in
            [("launcher", "launcher-neumorphic"), ("power", "power-menu-neumorphic")]
        {
            ipc(target, "toggle");
            let menu = wait_for(5, || {
                let layers = bar_layers(&nested.sig);
                (layers.len() == 2).then(|| layers.into_iter().find(|l| l.2 < 1400).unwrap())
            })
            .unwrap_or_else(|| panic!("the {name} did not open"));
            assert_eq!(
                (menu.0 + menu.2, menu.1),
                (1600 - 20, 20),
                "{name} in the corner: {menu:?}"
            );
            std::thread::sleep(Duration::from_millis(600));
            shot(&nested.socket, name);
            ipc(target, "toggle");
            wait_for(5, || (bar_layers(&nested.sig).len() == 1).then_some(()))
                .unwrap_or_else(|| panic!("the {name} did not close"));
        }

        // Neubrutalism: the bar grows less than for neumorphic shadows (a
        // hard shadow's offset, not a blur), and the menus (one as a grid)
        // still sit in the corner.
        settings.style = "neubrutalism".into();
        settings.launcher_layout = "grid".into();
        bar::write_settings(&home, &settings, &machine).unwrap();
        wait_for(5, || {
            bar_layers(&nested.sig)
                .first()
                .copied()
                .filter(|l| l.3 < edge_room + height + soft_room)
        })
        .unwrap_or_else(|| {
            panic!("the bar did not shrink from neumorphic's: {:?}", bar_layers(&nested.sig))
        });
        let hard_room = grows_for_shadow("neubrutalism");
        assert!(hard_room < soft_room, "{hard_room} < {soft_room}");
        std::thread::sleep(Duration::from_millis(500));
        shot(&nested.socket, "bar-brutal");
        for (target, name) in [("launcher", "launcher-brutal"), ("power", "power-menu-brutal")] {
            ipc(target, "toggle");
            let menu = wait_for(5, || {
                let layers = bar_layers(&nested.sig);
                (layers.len() == 2).then(|| layers.into_iter().find(|l| l.2 < 1400).unwrap())
            })
            .unwrap_or_else(|| panic!("the {name} did not open"));
            assert_eq!(
                (menu.0 + menu.2, menu.1),
                (1600 - 20, 20),
                "{name} in the corner: {menu:?}"
            );
            std::thread::sleep(Duration::from_millis(600));
            shot(&nested.socket, name);
            ipc(target, "toggle");
            wait_for(5, || (bar_layers(&nested.sig).len() == 1).then_some(()))
                .unwrap_or_else(|| panic!("the {name} did not close"));
        }

        // The notification list, empty, in the same corner: it says so.
        settings.notifications = true;
        bar::write_settings(&home, &settings, &machine).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        ipc("notifications", "open");
        let list = wait_for(5, || layers_named(&nested.sig, "notifications").first().copied())
            .expect("the notification list opens");
        assert_eq!((list.0 + list.2, list.1), (1600 - 20, 20), "in the corner: {list:?}");
        std::thread::sleep(Duration::from_millis(600));
        shot(&nested.socket, "notifications-brutal");
        ipc("notifications", "close");
        wait_for(5, || layers_named(&nested.sig, "notifications").is_empty().then_some(()))
            .expect("the notification list closes");

        // A popup, on the test's own bus, then the list holding it.
        let sent = Command::new("notify-send")
            .args([
                "-a",
                "Custard test",
                "A summary that is long enough to wrap",
                "A body line, \
                    and another sentence after it so the card has two lines of body text.",
            ])
            .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
            .status()
            .unwrap();
        assert!(sent.success(), "notify-send");
        wait_for(5, || layers_named(&nested.sig, "notifications").first().copied())
            .expect("the popup shows");
        std::thread::sleep(Duration::from_millis(600));
        shot(&nested.socket, "notification-popup-brutal");
        ipc("notifications", "open");
        std::thread::sleep(Duration::from_millis(800));
        shot(&nested.socket, "notifications-one-brutal");
        ipc("notifications", "close");
        settings.notifications = false;
        bar::write_settings(&home, &settings, &machine).unwrap();
    }));

    let _ = qs.kill();
    let _ = qs.wait();
    drop(nested);
    let text = std::fs::read_to_string(&log_path).unwrap_or_default();
    println!("--- quickshell log ---\n{text}");
    if let Err(e) = result {
        std::panic::resume_unwind(e);
    }
    let bad: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("ERROR") || (l.contains("WARN") && l.contains(".qml")))
        .collect();
    assert!(bad.is_empty(), "QML problems:\n{}", bad.join("\n"));
}

/// An update rewrites the files of a bar that is running. Quickshell reloads
/// as each loaded file changes, so it sees the update half written; it must
/// still end up on the new files, not stuck on a failed load ("Neu is not a
/// type") with the old bar left running, as happened going to 0.12.1.
#[test]
#[ignore = "starts a nested Hyprland and Quickshell, and reads v0.12.0's bar from git"]
fn a_running_bar_updated_in_place_ends_up_on_the_new_files() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let program = bar::program().expect("Quickshell is installed");
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("config");
    let config = dir.path().join("nested.lua");
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.monitor({ output = \"\", mode = \"1600x500\", position = \"0x0\", scale = 1 })\n",
    )
    .unwrap();
    let scheme = named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
    bar::install(&home, &BarSettings::default(), &Machine::default(), &scheme).unwrap();

    // Put v0.12.0's bar in its place, as that version left it.
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let git = |args: &[&str]| {
        let out = Command::new("git").current_dir(&repo).args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
        out.stdout
    };
    let listed =
        String::from_utf8(git(&["ls-tree", "--name-only", "v0.12.0", "crates/custard-core/bar/"]))
            .unwrap();
    let old: Vec<String> = listed
        .lines()
        .filter(|p| p.ends_with(".qml"))
        .map(|p| p.rsplit('/').next().unwrap().to_string())
        .collect();
    let d = bar::dir(&home);
    for (name, _) in bar::FILES {
        if !old.iter().any(|o| o == name) {
            std::fs::remove_file(d.join(name)).unwrap();
        }
    }
    for name in &old {
        let text = git(&["show", &format!("v0.12.0:crates/custard-core/bar/{name}")]);
        std::fs::write(d.join(name), text).unwrap();
    }
    std::fs::write(d.join(bar::STAMP), format!("0.12.0\n{}\n", old.join("\n"))).unwrap();

    let nested = start_hyprland(&config);
    let log_path = dir.path().join("qs.log");
    let log = std::fs::File::create(&log_path).unwrap();
    let mut qs = Command::new(&program)
        .arg("-p")
        .arg(&d)
        .env("WAYLAND_DISPLAY", &nested.socket)
        .env("HYPRLAND_INSTANCE_SIGNATURE", &nested.sig)
        .env("QT_QPA_PLATFORM", "wayland")
        .stdin(Stdio::null())
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .expect("start Quickshell");

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_for(10, || bar_layers(&nested.sig).first().copied()).expect("the old bar runs");
        assert!(bar::update_if_stale(&home).unwrap(), "0.12.0 is older, so it is rewritten");
        // Settled: the last load finished, and nothing has changed since.
        std::thread::sleep(Duration::from_secs(4));
        let text = std::fs::read_to_string(&log_path).unwrap_or_default();
        let last = text
            .lines()
            .rfind(|l| {
                l.contains("Configuration Loaded") || l.contains("Failed to load configuration")
            })
            .unwrap_or("");
        assert!(last.contains("Configuration Loaded"), "the last load failed:\n{text}");
        assert!(
            text.matches("Configuration Loaded").count() >= 2,
            "it reloaded onto the update:\n{text}"
        );
        assert_eq!(bar_layers(&nested.sig).len(), 1, "one bar");
    }));

    let _ = qs.kill();
    let _ = qs.wait();
    drop(nested);
    if let Err(e) = result {
        std::panic::resume_unwind(e);
    }
}

/// The launcher's caret drawn in each style, as hyprcustard's Settings can
/// ask: it loads, the launcher opens with text in it, and Quickshell logs
/// no QML problem.
#[test]
#[ignore = "starts a nested Hyprland and Quickshell"]
fn the_launchers_styled_caret_loads_in_every_style() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let program = bar::program().expect("Quickshell is installed");
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("config");
    let config = dir.path().join("nested.lua");
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.monitor({ output = \"\", mode = \"1600x500\", position = \"0x0\", scale = 1 })\n",
    )
    .unwrap();
    let scheme = named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
    let machine = Machine { nerd_font: true, ..Default::default() };
    let mut settings = BarSettings { caret: true, ..Default::default() };
    bar::install(&home, &settings, &machine, &scheme).unwrap();

    let nested = start_hyprland(&config);
    let log_path = dir.path().join("qs.log");
    let log = std::fs::File::create(&log_path).unwrap();
    let mut qs = Command::new(&program)
        .arg("-p")
        .arg(bar::dir(&home))
        .env("WAYLAND_DISPLAY", &nested.socket)
        .env("HYPRLAND_INSTANCE_SIGNATURE", &nested.sig)
        .env("QT_QPA_PLATFORM", "wayland")
        .stdin(Stdio::null())
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .expect("start Quickshell");

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_for(10, || bar_layers(&nested.sig).first().copied()).expect("the bar runs");
        let call = |args: &[&str]| {
            let out = Command::new(&program)
                .args(["ipc", "-p"])
                .arg(bar::dir(&home))
                .arg("call")
                .args(args)
                .env("WAYLAND_DISPLAY", &nested.socket)
                .output()
                .unwrap();
            assert!(out.status.success(), "qs ipc call {args:?}: {out:?}");
        };
        for style in ["acrylic", "neubrutalism", "neumorphic", "flat"] {
            settings.style = style.into();
            bar::write_settings(&home, &settings, &machine).unwrap();
            std::thread::sleep(Duration::from_millis(500));
            call(&["launcher", "search", "term"]);
            wait_for(5, || (bar_layers(&nested.sig).len() == 2).then_some(()))
                .unwrap_or_else(|| panic!("the launcher did not open in {style}"));
            std::thread::sleep(Duration::from_millis(600));
            shot(&nested.socket, &format!("launcher-caret-{style}"));
            call(&["launcher", "close"]);
            wait_for(5, || (bar_layers(&nested.sig).len() == 1).then_some(()))
                .unwrap_or_else(|| panic!("the launcher did not close in {style}"));
        }
    }));

    let _ = qs.kill();
    let _ = qs.wait();
    drop(nested);
    let text = std::fs::read_to_string(&log_path).unwrap_or_default();
    if let Err(e) = result {
        println!("--- quickshell log ---\n{text}");
        std::panic::resume_unwind(e);
    }
    let bad: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("ERROR") || (l.contains("WARN") && l.contains(".qml")))
        .collect();
    assert!(bad.is_empty(), "QML problems:\n{}", bad.join("\n"));
}

/// `#rrggbb`'s mean channel, 0 to 255.
fn level(hex: &str) -> u32 {
    (0..3).map(|i| u32::from_str_radix(&hex[1 + 2 * i..3 + 2 * i], 16).unwrap()).sum::<u32>() / 3
}

#[test]
#[ignore = "starts a nested Hyprland and Quickshell"]
fn a_blurred_bar_blurs_its_box_and_not_its_shadow() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let program = bar::program().expect("Quickshell is installed");
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("config");
    let config = dir.path().join("nested.lua");
    // A gray desktop, and a blur that darkens it: a blurred pixel shows as
    // dark. The rule blurs every pixel of the bar's that is not clear, the
    // shadow's too, as an ignore_alpha set low does.
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.monitor({ output = \"\", mode = \"1600x500\", position = \"0x0\", scale = 1 })\n\
         hl.config({\n\
             misc = { background_color = \"rgba(808080ff)\", disable_hyprland_logo = true,\n\
                      disable_splash_rendering = true },\n\
             animations = { enabled = false },\n\
             decoration = { blur = { enabled = true, brightness = 0.3, contrast = 1.0,\n\
                                     vibrancy = 0.0, noise = 0.0, passes = 1, size = 2 } },\n\
         })\n\
         hl.layer_rule({ match = { namespace = \"hyprcustard-bar\" }, blur = true, ignore_alpha = 0.0 })\n",
    )
    .unwrap();

    let scheme = named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
    let machine = Machine { nerd_font: true, ..Default::default() };
    let mut settings = BarSettings {
        style: "acrylic".into(),
        opacity: 0.6,
        edge_margin: 20,
        ..Default::default()
    };
    bar::install(&home, &settings, &machine, &scheme).unwrap();

    let bus = private_bus();
    let nested = start_hyprland(&config);
    let log_path = dir.path().join("qs.log");
    let log = std::fs::File::create(&log_path).unwrap();
    let mut qs = Command::new(&program)
        .arg("-p")
        .arg(bar::dir(&home))
        .env("WAYLAND_DISPLAY", &nested.socket)
        .env("HYPRLAND_INSTANCE_SIGNATURE", &nested.sig)
        .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
        .env("QT_QPA_PLATFORM", "wayland")
        .stdin(Stdio::null())
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .expect("start Quickshell");

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_for(10, || bar_layers(&nested.sig).first().copied()).expect("the bar maps");
        std::thread::sleep(Duration::from_millis(800));
        let edge = settings.edge_margin as usize;
        let height = settings.height as usize;
        // Inside the box, clear of its text; and in its shadow, just under it.
        let inside = |s: &str| level(&pixel(s, 800, edge + height / 2));
        let under = |s: &str| level(&pixel(s, 800, edge + height + 3));

        // Until the app says a rule blurs the bar, the rule alone decides:
        // it blurs the shadow with the box, as a low ignore_alpha does.
        let dark = |a: u32, b: u32| a + 15 < b;
        let plain = || {
            let mut box_ = 0;
            let mut shadow = 0;
            wait_for(5, || {
                box_ = inside(&nested.socket);
                shadow = under(&nested.socket);
                // Plain gray is 0x80: the box darkens it a little, the
                // blur's 0.3 brightness far more.
                (box_ < 0x50).then_some(())
            })
            .map(|_| (box_, shadow))
        };
        let (box_rule, shadow_rule) = plain().unwrap_or_else(|| {
            panic!("the rule does not blur the bar: {}", inside(&nested.socket))
        });
        shot(&nested.socket, "blur-rule-only");

        // Then the bar names its box, and Hyprland blurs that alone.
        settings.blur = true;
        bar::write_settings(&home, &settings, &machine).unwrap();
        let shadow = wait_for(5, || {
            let s = under(&nested.socket);
            dark(shadow_rule, s).then_some(s)
        })
        .unwrap_or_else(|| {
            shot(&nested.socket, "blur-region");
            panic!(
                "the shadow is still blurred: {} under the box, as {shadow_rule}",
                under(&nested.socket)
            )
        });
        shot(&nested.socket, "blur-region");
        let boxed = inside(&nested.socket);
        println!("box {box_rule} -> {boxed}, shadow {shadow_rule} -> {shadow}");
        assert!(boxed.abs_diff(box_rule) <= 3, "the box stays blurred: {box_rule} -> {boxed}");
        assert!(shadow < 0x80, "the shadow still darkens the desktop: {shadow}");
    }));

    let _ = qs.kill();
    let _ = qs.wait();
    drop(nested);
    let text = std::fs::read_to_string(&log_path).unwrap_or_default();
    if let Err(e) = result {
        println!("--- quickshell log ---\n{text}");
        std::panic::resume_unwind(e);
    }
    let bad: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("ERROR") || (l.contains("WARN") && l.contains(".qml")))
        .collect();
    assert!(bad.is_empty(), "QML problems:\n{}", bad.join("\n"));
}

/// Hyprland puts a ready-made blur of the wallpaper behind a tiled window,
/// and behind a layer blurs all that is drawn by then, unless a rule says
/// `xray`. Without it the windows beside the bar dulled its blur, so it never
/// looked like a window at the same opacity.
#[test]
#[ignore = "starts a nested Hyprland and Quickshell"]
fn the_bars_blur_is_the_one_a_tiled_window_has() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let program = bar::program().expect("Quickshell is installed");
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("config");
    let config = dir.path().join("nested.lua");
    let rule = |xray: bool| {
        format!(
            "hl.layer_rule({{ name = \"bar\", match = {{ namespace = \"{}\" }}, blur = true, \
             blur_popups = true, ignore_alpha = 0.05, xray = {xray} }})",
            bar::BAR_LAYER
        )
    };
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.monitor({ output = \"\", mode = \"1600x700\", position = \"0x0\", scale = 1 })\n\
         hl.config({\n\
             misc = { background_color = \"rgba(000000ff)\", disable_hyprland_logo = true,\n\
                      disable_splash_rendering = true },\n\
             general = { border_size = 0, gaps_in = 0, gaps_out = 4 },\n\
             animations = { enabled = false },\n\
             decoration = { shadow = { enabled = false },\n\
                            blur = { enabled = true, passes = 3, size = 6, noise = 0.0 } },\n\
         })\n",
    )
    .unwrap();

    let scheme = named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
    let machine = Machine { nerd_font: true, ..Default::default() };
    let settings = BarSettings {
        style: "acrylic".into(),
        opacity: 0.5,
        blur: true,
        modules: Vec::new(),
        ..Default::default()
    };
    bar::install(&home, &settings, &machine, &scheme).unwrap();
    let desktop = dir.path().join("desktop.qml");
    std::fs::write(&desktop, BANDS).unwrap();

    let bus = private_bus();
    let nested = start_hyprland(&config);
    hyprctl::on_instance(&nested.sig, &["eval", &rule(false)]).unwrap();
    let log_path = dir.path().join("qs.log");
    let log = std::fs::File::create(&log_path).unwrap();
    let start = |path: &Path| {
        Command::new(&program)
            .arg("-p")
            .arg(path)
            .env("WAYLAND_DISPLAY", &nested.socket)
            .env("HYPRLAND_INSTANCE_SIGNATURE", &nested.sig)
            .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
            .env("QT_QPA_PLATFORM", "wayland")
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log.try_clone().unwrap())
            .spawn()
            .expect("start Quickshell")
    };
    let mut running = vec![start(&desktop), start(&bar::dir(&home))];

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_for(10, || {
            bar_layers(&nested.sig).into_iter().find(|l| l.3 > 30 && l.2 > 1000).map(|_| ())
        })
        .expect("the bar maps");
        std::thread::sleep(Duration::from_millis(2000));
        // How far the desktop's bands still stand apart, from dark to light.
        let swing = |y: usize, from: usize, to: usize| -> u32 {
            let levels: Vec<u32> =
                row(&nested.socket, y)[from..to].iter().map(|p| level(p)).collect();
            levels.iter().max().unwrap() - levels.iter().min().unwrap()
        };
        // The bar's row nearest the window, where most of it is taken in.
        let bottom = (settings.edge_margin + settings.height - 4) as usize;
        let window = swing(200, 300, 1300);
        assert!(window > 40, "the window shows the bands: {window}");
        let live = swing(bottom, 300, 1300);
        shot(&nested.socket, "blur-live");
        // So the test could tell: this is what it looked like.
        assert!(live + 5 < window, "the live blur is no duller: {live} against {window}");

        hyprctl::on_instance(&nested.sig, &["eval", &rule(true)]).unwrap();
        std::thread::sleep(Duration::from_millis(800));
        let ready = swing(bottom, 300, 1300);
        shot(&nested.socket, "blur-ready");
        println!("bands: window {window}, bar {live} -> {ready}");
        assert!(ready.abs_diff(window) <= 3, "the bar {ready}, the window {window}");

        // A menu of the bar's opens over the window, and shows it: the bands
        // as the window has dulled them, not as they are on the wallpaper.
        let menu = swing(450, 420, 1180);
        println!("bands through a menu: {menu}");
        assert!(menu <= window + 3, "a menu shows the wallpaper through the window: {menu}");
    }));

    for qs in &mut running {
        let _ = qs.kill();
        let _ = qs.wait();
    }
    drop(nested);
    let text = std::fs::read_to_string(&log_path).unwrap_or_default();
    if let Err(e) = result {
        println!("--- quickshell log ---\n{text}");
        std::panic::resume_unwind(e);
    }
    let bad: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("ERROR") || (l.contains("WARN") && l.contains(".qml")))
        .collect();
    assert!(bad.is_empty(), "QML problems:\n{}", bad.join("\n"));
}

/// A wallpaper of upright bands, the same on every row; a tiled window as
/// see-through as the bar over it; and a clear menu over that, on the bar's
/// layer.
const BANDS: &str = r##"
import QtQuick
import Quickshell
import Quickshell.Wayland

ShellRoot {
    PanelWindow {
        anchors { top: true; bottom: true; left: true; right: true }
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.layer: WlrLayer.Background
        WlrLayershell.namespace: "wallpaper"
        color: "black"
        Row {
            Repeater {
                model: 8
                Rectangle {
                    required property int index
                    width: 200; height: 700
                    color: index % 2 ? "#c0c0c0" : "#101010"
                }
            }
        }
    }
    FloatingWindow {
        color: "#80000000"
    }
    PanelWindow {
        id: strip
        anchors { bottom: true; left: true }
        implicitWidth: 20; implicitHeight: 4
        exclusionMode: ExclusionMode.Ignore
        color: "transparent"
        WlrLayershell.namespace: "hyprcustard-bar"
        PopupWindow {
            anchor.window: strip
            anchor.rect.x: 400
            anchor.rect.y: -350
            implicitWidth: 800; implicitHeight: 200
            visible: true
            color: "#1a000000"
        }
    }
}
"##;

/// Hyprland 0.57 fades a closed popup or layer from a picture of it, and
/// blurs behind all of that picture its ignore_alpha lets through, whatever
/// region the window had named: a shadow in it turned dark as it went. So
/// nothing is closed with its shadow on (Closing.qml).
#[test]
#[ignore = "starts a nested Hyprland and Quickshell"]
fn a_closing_menu_or_panel_never_blurs_its_shadow() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let program = bar::program().expect("Quickshell is installed");
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("config");
    let config = dir.path().join("nested.lua");
    // Gray, a blur that darkens, and a fade slow enough to look at.
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.monitor({ output = \"\", mode = \"1600x700\", position = \"0x0\", scale = 1 })\n\
         hl.config({\n\
             misc = { background_color = \"rgba(808080ff)\", disable_hyprland_logo = true,\n\
                      disable_splash_rendering = true },\n\
             decoration = { blur = { enabled = true, popups = true, brightness = 0.1, contrast = 1.0,\n\
                                     vibrancy = 0.0, noise = 0.0, passes = 1, size = 2 } },\n\
         })\n\
         hl.curve(\"line\", { type = \"bezier\", points = { { 0, 0 }, { 1, 1 } } })\n\
         hl.animation({ leaf = \"layers\", enabled = true, speed = 0.1, bezier = \"line\", style = \"fade\" })\n\
         hl.animation({ leaf = \"fade\", enabled = true, speed = 30, bezier = \"line\" })\n\
         hl.animation({ leaf = \"fadeLayersIn\", enabled = true, speed = 0.1, bezier = \"line\" })\n\
         hl.animation({ leaf = \"fadePopupsIn\", enabled = true, speed = 0.1, bezier = \"line\" })\n\
         hl.layer_rule({ match = { namespace = \"quickshell\" }, blur = true, blur_popups = true, ignore_alpha = 0.05 })\n",
    )
    .unwrap();

    let scheme = named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
    let machine = Machine { nerd_font: true, ..Default::default() };
    let bus = private_bus();
    let nested = start_hyprland(&config);
    let errors = hyprctl::on_instance(&nested.sig, &["configerrors"]).unwrap_or_default();
    assert!(errors.trim().is_empty(), "{errors}");
    let mut wrong = Vec::new();
    for style in ["neumorphic", "acrylic", "neubrutalism", "flat"] {
        let settings = BarSettings {
            style: style.into(),
            opacity: 0.9,
            blur: true,
            menu_blur: true,
            ..Default::default()
        };
        bar::install(&home, &settings, &machine, &scheme).unwrap();
        // The bar's own menu and power menu, opened and closed by the test.
        let probe = bar::dir(&home).join("probe.qml");
        std::fs::write(&probe, PROBE).unwrap();
        let log_path = dir.path().join(format!("qs-{style}.log"));
        let log = std::fs::File::create(&log_path).unwrap();
        let mut qs = Command::new(&program)
            .arg("-p")
            .arg(&probe)
            .env("WAYLAND_DISPLAY", &nested.socket)
            .env("HYPRLAND_INSTANCE_SIGNATURE", &nested.sig)
            .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
            .env("QT_QPA_PLATFORM", "wayland")
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .expect("start Quickshell");
        // The probe opens both, closes them after 2 s, and says when.
        let said = |what: &str| {
            wait_for(12, || std::fs::read_to_string(&log_path).ok().filter(|t| t.contains(what)))
                .unwrap_or_else(|| {
                    panic!("{style}: no {what}\n{}", std::fs::read_to_string(&log_path).unwrap())
                })
        };
        let spots = said("PROBE open");
        std::thread::sleep(Duration::from_millis(700));
        shot(&nested.socket, &format!("closing-{style}-open"));
        // A point in each shadow, just past the middle of the card's bottom
        // edge: the tooltip's as the probe says, the menu's from its layer.
        let num = |key: &str| -> usize {
            let after = spots.split(&format!("{key}=")).nth(1).unwrap();
            let end = after.find(|c: char| !c.is_ascii_digit()).unwrap_or(after.len());
            after[..end].parse().unwrap()
        };
        let past = 1;
        let (x, y, w, h) = layers_named(&nested.sig, "quickshell")
            .into_iter()
            .max_by_key(|l| l.3)
            .expect("the power menu maps");
        let at = [
            ("tooltip", 130, num("tipBottom") + past),
            ("power menu", (x + w / 2) as usize, (y + h) as usize - num("panelRoom") + past),
        ];
        let look = || -> Vec<u32> {
            at.iter().map(|(_, x, y)| level(&pixel(&nested.socket, *x, *y))).collect()
        };
        let open = look();
        said("PROBE close");
        std::thread::sleep(Duration::from_millis(500));
        shot(&nested.socket, &format!("closing-{style}-fading"));
        let fading = look();
        for ((name, _, _), (o, f)) in at.iter().zip(open.iter().zip(&fading)) {
            println!("{style} {name}: shadow {o} open, {f} closing");
            if f + 4 < *o {
                wrong.push(format!("{style} {name}: {o} -> {f}"));
            }
        }
        // And the cards are still on their way out, not gone at once.
        for (name, x, y) in at {
            let card = level(&pixel(&nested.socket, x, y - 6));
            assert!(card < 0x70, "{style} {name}: nothing left to fade ({card})");
        }
        let _ = qs.kill();
        let _ = qs.wait();
        let text = std::fs::read_to_string(&log_path).unwrap_or_default();
        let bad: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("ERROR") || (l.contains("WARN") && l.contains(".qml")))
            .collect();
        assert!(bad.is_empty(), "QML problems:\n{}", bad.join("\n"));
        std::thread::sleep(Duration::from_millis(3500));
    }
    assert!(wrong.is_empty(), "a shadow got darker as it closed: {wrong:?}");
}

/// The bar's tooltip and power menu by themselves. A tray menu takes a tray
/// item; it closes as the tooltip does.
const PROBE: &str = r#"
import QtQuick
import Quickshell
import Quickshell.Wayland

ShellRoot {
    PanelWindow {
        id: strip
        anchors { top: true; left: true }
        implicitWidth: 300; implicitHeight: 40
        color: "transparent"
        WlrLayershell.namespace: "quickshell"
        Item {
            id: spot
            x: 100; y: 5; width: 60; height: 20
        }
        Tooltip {
            id: tip
            target: spot
            text: "A tooltip
of two lines"
        }
    }
    PowerMenu { id: power }
    Timer {
        interval: 600; running: true
        onTriggered: { tip.hovered = true; power.show(); }
    }
    Timer {
        interval: 1800; running: true
        onTriggered: console.log("PROBE open tipBottom=" + (25 + tip.implicitHeight - tip.room)
                                 + " panelRoom=" + Theme.panelRoom + ";")
    }
    Timer {
        interval: 4000; running: true
        onTriggered: { tip.hovered = false; power.hide(); console.log("PROBE close"); }
    }
}
"#;

/// A click that opens something takes the tooltip off at once. Hyprland draws
/// a closing popup over every open one for as long as it fades, so a tooltip
/// closed the usual way came back over the menu that had just opened.
#[test]
#[ignore = "starts a nested Hyprland and Quickshell"]
fn a_dismissed_tooltip_never_shows_over_the_menu() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let program = bar::program().expect("Quickshell is installed");
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("config");
    let config = dir.path().join("nested.lua");
    // A fade slow enough to look at.
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.monitor({ output = \"\", mode = \"1600x700\", position = \"0x0\", scale = 1 })\n\
         hl.config({ misc = { background_color = \"rgba(808080ff)\", disable_hyprland_logo = true,\n\
                              disable_splash_rendering = true } })\n\
         hl.curve(\"line\", { type = \"bezier\", points = { { 0, 0 }, { 1, 1 } } })\n\
         hl.animation({ leaf = \"fade\", enabled = true, speed = 30, bezier = \"line\" })\n\
         hl.animation({ leaf = \"fadePopupsIn\", enabled = true, speed = 0.1, bezier = \"line\" })\n",
    )
    .unwrap();
    let scheme = named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
    let machine = Machine { nerd_font: true, ..Default::default() };
    let bus = private_bus();
    let nested = start_hyprland(&config);
    let errors = hyprctl::on_instance(&nested.sig, &["configerrors"]).unwrap_or_default();
    assert!(errors.trim().is_empty(), "{errors}");
    let mut wrong = Vec::new();
    for style in ["neumorphic", "acrylic", "neubrutalism", "flat"] {
        let settings = BarSettings { style: style.into(), ..Default::default() };
        bar::install(&home, &settings, &machine, &scheme).unwrap();
        let probe = bar::dir(&home).join("probe.qml");
        std::fs::write(&probe, DISMISS_PROBE).unwrap();
        let log_path = dir.path().join(format!("qs-{style}.log"));
        let log = std::fs::File::create(&log_path).unwrap();
        let mut qs = Command::new(&program)
            .arg("-p")
            .arg(&probe)
            .env("WAYLAND_DISPLAY", &nested.socket)
            .env("HYPRLAND_INSTANCE_SIGNATURE", &nested.sig)
            .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
            .env("QT_QPA_PLATFORM", "wayland")
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .expect("start Quickshell");
        let said = |what: &str| {
            wait_for(12, || std::fs::read_to_string(&log_path).ok().filter(|t| t.contains(what)))
                .unwrap_or_else(|| {
                    panic!("{style}: no {what}\n{}", std::fs::read_to_string(&log_path).unwrap())
                })
        };
        // Where the tooltip's card is, the menu is plain red.
        let spoiled = || {
            (30..60)
                .step_by(6)
                .flat_map(|y| row(&nested.socket, y)[112..148].to_vec())
                .filter(|p| p != "#ff0000")
                .count()
        };
        said("PROBE tip");
        assert!(spoiled() > 0, "{style}: no tooltip to begin with");
        said("PROBE menu");
        std::thread::sleep(Duration::from_millis(500));
        shot(&nested.socket, &format!("dismiss-{style}"));
        let left = spoiled();
        println!("{style}: {left} pixels of the tooltip over the menu");
        if left > 0 {
            wrong.push(style);
        }
        // Back on the icon straight away, as a menu's grab has the pointer
        // leave and enter: the tooltip stays off. Once it has been away, on.
        said("PROBE back");
        assert_eq!(spoiled(), 0, "{style}: the tooltip came back over the menu");
        said("PROBE again");
        shot(&nested.socket, &format!("dismiss-{style}-again"));
        assert!(spoiled() > 0, "{style}: the tooltip never comes back");
        let _ = qs.kill();
        let _ = qs.wait();
        let text = std::fs::read_to_string(&log_path).unwrap_or_default();
        let bad: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("ERROR") || (l.contains("WARN") && l.contains(".qml")))
            .collect();
        assert!(bad.is_empty(), "QML problems:\n{}", bad.join("\n"));
        std::thread::sleep(Duration::from_millis(3500));
    }
    assert!(wrong.is_empty(), "the tooltip shows over the menu: {wrong:?}");
}

/// A tooltip, and a red menu opening where it is.
const DISMISS_PROBE: &str = r##"
import QtQuick
import Quickshell
import Quickshell.Wayland

ShellRoot {
    PanelWindow {
        id: strip
        anchors { top: true; left: true }
        implicitWidth: 300; implicitHeight: 24
        color: "transparent"
        WlrLayershell.namespace: "quickshell"
        Item {
            id: spot
            x: 100; y: 0; width: 60; height: 20
        }
        Tooltip {
            id: tip
            target: spot
            text: "A tooltip\nof two lines"
        }
        PopupWindow {
            id: menu
            anchor.item: spot
            anchor.rect.y: 24
            anchor.rect.width: 60
            anchor.edges: Edges.Bottom
            anchor.gravity: Edges.Bottom
            implicitWidth: 200; implicitHeight: 90
            color: "#ff0000"
        }
    }
    SequentialAnimation {
        running: true
        PauseAnimation { duration: 600 }
        ScriptAction { script: tip.hovered = true }
        PauseAnimation { duration: 1200 }
        ScriptAction { script: console.log("PROBE tip") }
        PauseAnimation { duration: 1000 }
        ScriptAction { script: { tip.dismiss(); menu.visible = true; console.log("PROBE menu"); } }
        PauseAnimation { duration: 1500 }
        ScriptAction { script: { tip.hovered = false; tip.hovered = true; } }
        PauseAnimation { duration: 900 }
        ScriptAction { script: console.log("PROBE back") }
        PauseAnimation { duration: 1000 }
        ScriptAction { script: { tip.hovered = false; menu.visible = false; } }
        PauseAnimation { duration: 600 }
        ScriptAction { script: tip.hovered = true }
        PauseAnimation { duration: 1200 }
        ScriptAction { script: console.log("PROBE again") }
    }
}
"##;

/// The notification panel has the hotkeys custard-watch tells it of, folded
/// away until asked for. Unfolding them grows it away from the screen's edge
/// it is at, a config read again while it is open does not move it, and the
/// level popup comes and goes by itself.
#[test]
#[ignore = "starts a nested Hyprland and Quickshell"]
fn the_panel_unfolds_the_hotkeys_and_the_level_popup_goes_by_itself() {
    use std::os::unix::fs::PermissionsExt;
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let program = bar::program().expect("Quickshell is installed");
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("config");
    let config = dir.path().join("nested.lua");
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.monitor({ output = \"\", mode = \"1600x900\", position = \"0x0\", scale = 1 })\n\
         hl.config({ misc = { background_color = \"rgba(808080ff)\", disable_hyprland_logo = true,\n\
                              disable_splash_rendering = true } })\n",
    )
    .unwrap();
    // In custard-watch's place: it answers with what is in a file, and has
    // a print job, which is over once it is told to cancel it.
    let keys = dir.path().join("keys.json");
    let group = |rows: usize| {
        let rows: Vec<String> = (1..=rows)
            .map(|i| format!("{{\"keys\":[\"Super\",\"{i}\"],\"label\":\"Key {i}\"}}"))
            .collect();
        format!("[{{\"name\":\"Apps\",\"keys\":[{}]}}]", rows.join(","))
    };
    std::fs::write(&keys, group(3)).unwrap();
    let watcher = dir.path().join("watch");
    let told = dir.path().join("told");
    let script = r#"#!/bin/sh
[ "$1" = --hotkeys ] && cat KEYS
[ "$1" = --print-jobs ] || exit 0
job() { echo '{"jobs":[{"id":7,"name":"Doc","printer":"HL","status":"Printing","trouble":false,"printing":true,"over":'$1'}]}'; }
job false
read -r what
echo "$what" > TOLD
job true
cat > /dev/null
"#;
    let script = script
        .replace("KEYS", &keys.display().to_string())
        .replace("TOLD", &told.display().to_string());
    std::fs::write(&watcher, script).unwrap();
    std::fs::set_permissions(&watcher, std::fs::Permissions::from_mode(0o755)).unwrap();

    let scheme = named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
    let machine = Machine { nerd_font: true, ..Default::default() };
    let bus = private_bus();
    let nested = start_hyprland(&config);
    for style in ["neumorphic", "acrylic", "neubrutalism", "flat"] {
        let settings =
            BarSettings { style: style.into(), notifications: true, ..Default::default() };
        std::fs::write(&keys, group(3)).unwrap();
        bar::install(&home, &settings, &machine, &scheme).unwrap();
        let d = bar::dir(&home);
        let edit = |name: &str, change: &dyn Fn(String) -> String| {
            let text = std::fs::read_to_string(d.join(name)).unwrap();
            std::fs::write(d.join(name), change(text)).unwrap();
        };
        edit("bar.json", &|t| {
            let mut v: serde_json::Value = serde_json::from_str(&t).unwrap();
            v["watcher"] = serde_json::json!(watcher);
            v.to_string()
        });
        // The popup is asked for directly: the real volume is the desktop's.
        edit("shell.qml", &|t| {
            let end = t.rfind('}').unwrap();
            format!(
                "{}    IpcHandler {{ target: \"test\"; function pop(k: string): void \
                 {{ levelWindow.show(k); }} \
                 function cancel(): void {{ Printing.cancel(7); }} }}\n}}\n",
                &t[..end]
            )
        });
        let log_path = dir.path().join(format!("qs-{style}.log"));
        let log = std::fs::File::create(&log_path).unwrap();
        let mut qs = Command::new(&program)
            .arg("-p")
            .arg(&d)
            .env("WAYLAND_DISPLAY", &nested.socket)
            .env("HYPRLAND_INSTANCE_SIGNATURE", &nested.sig)
            .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
            .env("QT_QPA_PLATFORM", "wayland")
            .stdin(Stdio::null())
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .expect("start Quickshell");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let call = |args: &[&str]| {
                let out = Command::new(&program)
                    .args(["ipc", "--pid", &qs.id().to_string(), "call"])
                    .args(args)
                    .env("WAYLAND_DISPLAY", &nested.socket)
                    .output()
                    .unwrap();
                assert!(out.status.success(), "{args:?}: {out:?}");
            };
            let layers = |n: usize| {
                wait_for(6, || Some(bar_layers(&nested.sig)).filter(|l| l.len() == n))
                    .unwrap_or_else(|| {
                        panic!("{style}: {:?}, not {n} layers", bar_layers(&nested.sig))
                    })
            };
            let list = || layers_named(&nested.sig, "notifications");
            // The panel once it has settled at a size.
            let panel = || {
                std::thread::sleep(Duration::from_millis(700));
                wait_for(6, || list().first().copied())
                    .unwrap_or_else(|| panic!("{style}: the panel is not open"))
            };
            let shut = || {
                wait_for(5, || list().is_empty().then_some(()))
                    .unwrap_or_else(|| panic!("{style}: the panel does not close"));
                std::thread::sleep(Duration::from_millis(400));
            };
            layers(1);
            std::thread::sleep(Duration::from_millis(1500));
            call(&["notifications", "open"]);
            let folded = panel();
            shot(&nested.socket, &format!("folded-{style}"));
            call(&["system", "open"]);
            let short = panel();
            assert!(short.3 > folded.3 + 3 * 20, "{style}: {folded:?} then {short:?}");
            assert_eq!(short.1, folded.1, "{style}: it grows down, from where it was");
            // The config is read again with more keys while it is open: it
            // stays as it is.
            std::fs::write(&keys, group(9)).unwrap();
            hyprctl::on_instance(&nested.sig, &["reload"]).unwrap();
            std::thread::sleep(Duration::from_millis(800));
            assert_eq!(panel(), short, "{style}: the open panel keeps its height");
            shot(&nested.socket, &format!("system-{style}"));
            call(&["system", "toggle"]);
            shut();
            call(&["system", "toggle"]);
            let tall = panel();
            assert!(tall.3 > short.3 + 5 * 20, "{style}: {short:?} then {tall:?}: six more keys");
            call(&["system", "close"]);
            shut();
            // More than fit, in a panel at the bottom: it grows up, and its
            // foot, where the row that folds them is, stays.
            std::fs::write(&keys, group(60)).unwrap();
            hyprctl::on_instance(&nested.sig, &["reload"]).unwrap();
            let place = |at: &str| {
                edit("bar.json", &|t| {
                    let mut v: serde_json::Value = serde_json::from_str(&t).unwrap();
                    v["notify_position"] = serde_json::json!(at);
                    v.to_string()
                });
                std::thread::sleep(Duration::from_millis(700));
            };
            place("bottom-right");
            call(&["notifications", "open"]);
            let folded = panel();
            shot(&nested.socket, &format!("folded-bottom-{style}"));
            call(&["system", "open"]);
            let full = panel();
            shot(&nested.socket, &format!("system-bottom-{style}"));
            assert_eq!(full.1 + full.3, folded.1 + folded.3, "{style}: its foot stays");
            assert_eq!(full.3, 675, "{style}: three quarters of the screen at most");
            call(&["system", "close"]);
            shut();
            place("top-right");

            call(&["test", "pop", "volume"]);
            layers(2);
            shot(&nested.socket, &format!("level-{style}"));
            layers(1);
            // The print job is in the notification list, and keeps its place
            // once it has been canceled.
            call(&["notifications", "toggle"]);
            let up = wait_for(6, || list().first().copied()).expect("the list opens");
            std::thread::sleep(Duration::from_millis(500));
            shot(&nested.socket, &format!("print-{style}"));
            call(&["test", "cancel"]);
            let said =
                wait_for(5, || std::fs::read_to_string(&told).ok().filter(|t| !t.is_empty()));
            assert_eq!(said.as_deref(), Some("cancel 7\n"), "{style}");
            std::thread::sleep(Duration::from_millis(500));
            assert_eq!(list().first().copied(), Some(up), "{style}: the list stays as it is");
            call(&["notifications", "toggle"]);
            wait_for(5, || list().is_empty().then_some(())).expect("the list closes");
            let _ = std::fs::remove_file(&told);

            // Nothing to play, and no backlight or one this does not touch.
            call(&["media", "toggle"]);
            call(&["media", "next"]);
            // Turned off on the Bar page.
            edit("bar.json", &|t| {
                let mut v: serde_json::Value = serde_json::from_str(&t).unwrap();
                v["level_popup"] = serde_json::json!(false);
                v.to_string()
            });
            std::thread::sleep(Duration::from_millis(700));
            call(&["test", "pop", "volume"]);
            std::thread::sleep(Duration::from_millis(500));
            assert_eq!(bar_layers(&nested.sig).len(), 1, "{style}: the popup is off");
        }));
        let _ = qs.kill();
        let _ = qs.wait();
        let text = std::fs::read_to_string(&log_path).unwrap_or_default();
        if let Err(e) = result {
            eprintln!("{text}");
            std::panic::resume_unwind(e);
        }
        let bad: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("ERROR") || (l.contains("WARN") && l.contains(".qml")))
            .collect();
        assert!(bad.is_empty(), "{style}: QML problems:\n{}", bad.join("\n"));
        wait_for(5, || bar_layers(&nested.sig).is_empty().then_some(()));
    }
}

/// The network is read when it changes, not on a timer, and the list of
/// networks when the wireless panel is opened: it opens with the ones there
/// now. Stand-ins for `ip`, `busctl` and `iwctl` play the network and iwd, so
/// the machine's own is neither read nor told to scan.
#[test]
#[ignore = "starts a nested Hyprland and Quickshell"]
fn the_wifi_list_is_read_when_the_panel_opens() {
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let program = bar::program().expect("Quickshell is installed");
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    let home = at("config");
    let config = at("nested.lua");
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.monitor({ output = \"\", mode = \"1600x900\", position = \"0x0\", scale = 1 })\n",
    )
    .unwrap();

    std::fs::create_dir(at("bin")).unwrap();
    let stand_in = |name: &str, body: &str| {
        let body = body.replace("DIR", &dir.path().display().to_string());
        std::fs::write(at("bin").join(name), format!("#!/bin/sh\n{body}")).unwrap();
        std::fs::set_permissions(at("bin").join(name), std::fs::Permissions::from_mode(0o755))
            .unwrap();
    };
    stand_in(
        "ip",
        "echo \"ip $*\" >> DIR/log\ncase \"$*\" in\n\
         monitor*) exec tail -n0 -F DIR/events 2>/dev/null ;;\n\
         'route show default') cat DIR/route; [ -f DIR/late ] && mv DIR/late DIR/route ;;\n\
         *addr*) echo '9: eth9    inet 10.0.0.5/24 scope global eth9' ;;\nesac\n",
    );
    stand_in(
        "busctl",
        "echo \"busctl $*\" >> DIR/log\ncase \"$*\" in\n\
         *NameHasOwner*) echo 'b false' ;;\n\
         *GetManagedObjects*) sleep \"$(cat DIR/wait)\"; cat DIR/objects ;;\n\
         *GetOrderedNetworks*) echo '{\"data\":[[]]}' ;;\nesac\n",
    );
    stand_in("iwctl", "");
    stand_in("nmcli", "");
    let networks = |n: usize| {
        let mut all = serde_json::json!({ "/d": {
            "net.connman.iwd.Device": { "Mode": { "data": "station" }, "Powered": { "data": true },
                                        "Name": { "data": "wlan9" } },
            "net.connman.iwd.Station": { "Scanning": { "data": false } },
        } });
        for i in 0..n {
            all[format!("/d/{i}")] = serde_json::json!({ "net.connman.iwd.Network": {
                "Device": { "data": "/d" }, "Name": { "data": format!("Net {i}") },
                "Type": { "data": "psk" }, "Connected": { "data": false },
            } });
        }
        std::fs::write(at("objects"), serde_json::json!({ "data": [all] }).to_string()).unwrap();
    };
    let wait = |s: &str| std::fs::write(at("wait"), s).unwrap();
    networks(1);
    wait("0");
    std::fs::write(at("events"), "").unwrap();
    // The network comes up just after the bar first reads it, before `ip
    // monitor` listens, so no line ever says so.
    std::fs::write(at("route"), "").unwrap();
    std::fs::write(at("late"), "default via 10.0.0.1 dev eth9 proto dhcp\n").unwrap();

    let scheme = named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
    let machine = Machine { nerd_font: true, ..Default::default() };
    let bus = private_bus();
    let nested = start_hyprland(&config);
    bar::install(&home, &BarSettings::default(), &machine, &scheme).unwrap();
    let d = bar::dir(&home);
    let shell = std::fs::read_to_string(d.join("shell.qml")).unwrap();
    let end = shell.rfind('}').unwrap();
    std::fs::write(
        d.join("shell.qml"),
        format!(
            "{}    IpcHandler {{ target: \"test\"; function link(): string \
             {{ return Link.kind + \" \" + Link.address; }} }}\n}}\n",
            &shell[..end]
        ),
    )
    .unwrap();
    let log_path = at("qs.log");
    let log = std::fs::File::create(&log_path).unwrap();
    let path = std::env::var("PATH").unwrap_or_default();
    let mut qs = Command::new(&program)
        .arg("-p")
        .arg(&d)
        .env("PATH", format!("{}:{path}", at("bin").display()))
        .env("WAYLAND_DISPLAY", &nested.socket)
        .env("HYPRLAND_INSTANCE_SIGNATURE", &nested.sig)
        .env("DBUS_SESSION_BUS_ADDRESS", &bus.address)
        .env("QT_QPA_PLATFORM", "wayland")
        .stdin(Stdio::null())
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .expect("start Quickshell");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let call = |args: &[&str]| {
            let out = Command::new(&program)
                .args(["ipc", "--pid", &qs.id().to_string(), "call"])
                .args(args)
                .env("WAYLAND_DISPLAY", &nested.socket)
                .output()
                .unwrap();
            assert!(out.status.success(), "{args:?}: {out:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        let asked = |what: &str| {
            let text = std::fs::read_to_string(at("log")).unwrap_or_default();
            text.lines().filter(|l| l.contains(what)).count()
        };
        let menus = || layers_named(&nested.sig, bar::MENU_LAYER);
        let opened = |how_long: f32| {
            let start = Instant::now();
            call(&["wireless", "open"]);
            let panel = wait_for(6, || menus().first().copied()).expect("the panel opens");
            let took = start.elapsed().as_secs_f32();
            assert!(took < how_long, "it took {took} s to open");
            panel.3
        };
        let shut = || {
            call(&["wireless", "close"]);
            wait_for(5, || menus().is_empty().then_some(())).expect("the panel closes");
            std::thread::sleep(Duration::from_millis(400));
        };

        wait_for(6, || (bar_layers(&nested.sig).len() == 1).then_some(())).expect("the bar");
        wait_for(5, || (call(&["test", "link"]) == "ethernet 10.0.0.5/24").then_some(()))
            .unwrap_or_else(|| panic!("the network: {}", call(&["test", "link"])));
        std::thread::sleep(Duration::from_millis(1000));

        // Nothing changes, so nothing is asked.
        let before = std::fs::read_to_string(at("log")).unwrap();
        std::thread::sleep(Duration::from_secs(12));
        assert_eq!(std::fs::read_to_string(at("log")).unwrap(), before);
        assert_eq!(asked("GetManagedObjects"), 1, "{before}");

        // The network goes: several lines at once are one read of it.
        let reads = asked("ip route");
        std::fs::write(at("route"), "").unwrap();
        let mut events = std::fs::File::options().append(true).open(at("events")).unwrap();
        for _ in 0..5 {
            writeln!(events, "Deleted default via 10.0.0.1 dev eth9").unwrap();
        }
        wait_for(5, || (call(&["test", "link"]) == "none").then_some(())).expect("it is seen");
        assert_eq!(asked("ip route"), reads + 1);

        // The panel opens with the networks there are now.
        let one = opened(1.5);
        shut();
        networks(4);
        let four = opened(1.5);
        shot(&nested.socket, "wireless-four");
        assert!(four > one + 60, "{one} with one network, {four} with four");
        shut();
        // Closed again, it asks no more; a slow service does not keep it.
        std::thread::sleep(Duration::from_millis(500));
        let lists = asked("GetManagedObjects");
        std::thread::sleep(Duration::from_secs(4));
        assert_eq!(asked("GetManagedObjects"), lists);
        wait("3");
        opened(1.5);
    }));
    let _ = qs.kill();
    let _ = qs.wait();
    let text = std::fs::read_to_string(&log_path).unwrap_or_default();
    if let Err(e) = result {
        eprintln!("{text}\n{}", std::fs::read_to_string(at("log")).unwrap_or_default());
        std::panic::resume_unwind(e);
    }
    let bad: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("Link.qml") || l.contains("Wireless") || l.contains("WifiBackend"))
        .collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The launcher shows the clipboard history, from cliphist: it lists what was
/// copied, a picture with its thumbnail, puts an entry back with `wl-copy`,
/// removes one or all, and says when nothing is keeping copies. Stand-ins
/// play cliphist and wl-copy; the bar gets a runtime folder of its own, so
/// thumbnails never land in the session's.
#[test]
#[ignore = "starts a nested Hyprland and Quickshell"]
fn the_clipboard_history_lists_copies_and_puts_one_back() {
    use std::os::unix::fs::PermissionsExt;
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let program = bar::program().expect("Quickshell is installed");
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name);
    let home = at("config");
    let runtime = at("run");
    std::fs::create_dir(&runtime).unwrap();
    std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o700)).unwrap();
    let config = at("nested.lua");
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.monitor({ output = \"\", mode = \"1600x900\", position = \"0x0\", scale = 1 })\n\
         hl.config({ xwayland = { enabled = false } })\n",
    )
    .unwrap();
    // A 1x1 PNG, for the picture in the history.
    let png = Command::new("sh")
        .args(["-c", "printf %s \"$0\" | base64 -d"])
        .arg("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")
        .output()
        .unwrap()
        .stdout;
    assert!(png.starts_with(b"\x89PNG"));
    std::fs::write(at("pic.png"), png).unwrap();

    std::fs::create_dir(at("bin")).unwrap();
    let stand_in = |name: &str, body: &str| {
        let body = body.replace("DIR", &dir.path().display().to_string());
        std::fs::write(at("bin").join(name), format!("#!/bin/sh\n{body}")).unwrap();
        std::fs::set_permissions(at("bin").join(name), std::fs::Permissions::from_mode(0o755))
            .unwrap();
    };
    stand_in(
        "cliphist",
        "case \"$1\" in\n\
         list) printf '3\\t[[ binary data 70 B png 1x1 ]]\\n2\\thello world\\n1\\tfirst thing\\n' ;;\n\
         decode) echo \"decode $2\" >> DIR/log; case \"$2\" in 3) cat DIR/pic.png ;; 2) printf 'hello world' ;; *) printf 'first thing' ;; esac ;;\n\
         delete) read -r line; echo \"delete $line\" >> DIR/log ;;\n\
         wipe) echo wipe >> DIR/log ;;\nesac\n",
    );
    stand_in("wl-copy", "cat > DIR/copied\n");
    // What `wl-paste --watch cliphist store` looks like to the bar.
    let mut keeping = Command::new("bash")
        .args(["-c", "exec -a 'wl-paste --watch cliphist store' sleep 300"])
        .spawn()
        .unwrap();

    let scheme = named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
    let machine = Machine { nerd_font: true, ..Default::default() };
    let nested = start_hyprland(&config);
    bar::install(&home, &BarSettings::default(), &machine, &scheme).unwrap();
    let d = bar::dir(&home);
    let shell = std::fs::read_to_string(d.join("shell.qml")).unwrap();
    let end = shell.rfind('}').unwrap();
    std::fs::write(
        d.join("shell.qml"),
        format!(
            "{}    IpcHandler {{ target: \"test\"\n\
             function clips(): string {{ return launcherWindow.mode + \" \" + launcherWindow.clipState \
             + \" \" + launcherWindow.results.map(c => c.text ?? c.name).join(\"|\"); }}\n\
             function pick(i: int): void {{ launcherWindow.pickClip(launcherWindow.results[i]); }}\n\
             function remove(i: int): void {{ launcherWindow.deleteClip(launcherWindow.results[i]); }}\n\
             function wipe(): void {{ launcherWindow.askWipe(); }}\n\
             function open(): string {{ return launcherWindow.open ? \"open\" : \"shut\"; }} }}\n}}\n",
            &shell[..end]
        ),
    )
    .unwrap();
    let session_runtime = std::env::var("XDG_RUNTIME_DIR").unwrap();
    let display = format!("{session_runtime}/{}", nested.socket);
    let log_path = at("qs.log");
    let log = std::fs::File::create(&log_path).unwrap();
    let path = std::env::var("PATH").unwrap_or_default();
    let mut qs = Command::new(&program)
        .arg("-p")
        .arg(&d)
        .env("PATH", format!("{}:{path}", at("bin").display()))
        .env("WAYLAND_DISPLAY", &display)
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("HYPRLAND_INSTANCE_SIGNATURE", &nested.sig)
        .env_remove("DISPLAY")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env("QT_QPA_PLATFORM", "wayland")
        .stdin(Stdio::null())
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .expect("start Quickshell");
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let call = |args: &[&str]| {
            let out = Command::new(&program)
                .args(["ipc", "--pid", &qs.id().to_string(), "call"])
                .args(args)
                .env("WAYLAND_DISPLAY", &display)
                .env("XDG_RUNTIME_DIR", &runtime)
                .output()
                .unwrap();
            assert!(out.status.success(), "{args:?}: {out:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };
        let logged = || std::fs::read_to_string(at("log")).unwrap_or_default();
        let menus = || layers_named(&nested.sig, bar::MENU_LAYER);
        wait_for(6, || (bar_layers(&nested.sig).len() == 1).then_some(())).expect("the bar");

        // Super+V's call: the history, newest first, the picture named.
        call(&["clipboard", "toggle"]);
        wait_for(5, || menus().first().copied()).expect("the launcher opens");
        let want = "clips on Picture, 1 \u{d7} 1|hello world|first thing";
        wait_for(5, || (call(&["test", "clips"]) == want).then_some(()))
            .unwrap_or_else(|| panic!("the history: {}", call(&["test", "clips"])));
        // The picture's thumbnail, decoded into the bar's runtime folder.
        let thumb = runtime.join("hyprcustard-clips").join("3.png");
        wait_for(5, || thumb.is_file().then_some(())).expect("the thumbnail is written");
        assert_eq!(std::fs::read(&thumb).unwrap(), std::fs::read(at("pic.png")).unwrap());
        shot(&nested.socket, "clipboard-history");

        // Picking one puts it back, and closes.
        call(&["test", "pick", "1"]);
        wait_for(5, || {
            (std::fs::read_to_string(at("copied")).ok()? == "hello world").then_some(())
        })
        .expect("wl-copy is given the entry");
        assert!(logged().contains("decode 2"), "{}", logged());
        wait_for(5, || (call(&["test", "open"]) == "shut").then_some(())).expect("it closes");

        // The apps' key, and the clipboard's again: one window, two lists.
        call(&["launcher", "open"]);
        wait_for(5, || call(&["test", "clips"]).starts_with("apps ").then_some(()))
            .expect("the apps");
        call(&["clipboard", "open"]);
        wait_for(5, || (call(&["test", "clips"]) == want).then_some(())).expect("switched over");

        // One removed: the others stay. All removed, on the second ask.
        call(&["test", "remove", "2"]);
        wait_for(5, || logged().contains("delete 1").then_some(())).expect("cliphist delete");
        assert_eq!(call(&["test", "clips"]), "clips on Picture, 1 \u{d7} 1|hello world");
        call(&["test", "wipe"]);
        std::thread::sleep(Duration::from_millis(300));
        assert!(!logged().contains("wipe"), "the first ask only asks");
        call(&["test", "wipe"]);
        wait_for(5, || logged().contains("wipe").then_some(())).expect("cliphist wipe");
        assert_eq!(call(&["test", "clips"]), "clips on", "the reply is trimmed");
        call(&["clipboard", "close"]);
        wait_for(5, || menus().is_empty().then_some(())).expect("it closes");

        // Nothing keeping copies: said so, with the history still shown.
        let _ = keeping.kill();
        let _ = keeping.wait();
        call(&["clipboard", "open"]);
        wait_for(5, || call(&["test", "clips"]).starts_with("clips off ").then_some(()))
            .unwrap_or_else(|| panic!("not kept: {}", call(&["test", "clips"])));
    }));
    let _ = keeping.kill();
    let _ = keeping.wait();
    let _ = qs.kill();
    let _ = qs.wait();
    let text = std::fs::read_to_string(&log_path).unwrap_or_default();
    if let Err(e) = result {
        eprintln!("{text}\n{}", std::fs::read_to_string(at("log")).unwrap_or_default());
        std::panic::resume_unwind(e);
    }
    let bad: Vec<&str> = text.lines().filter(|l| l.contains("Launcher.qml")).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

/// A PipeWire and WirePlumber of the test's own, with made-up devices and no
/// hardware (WirePlumber's `policy` profile looks for none), and what plays
/// on it. Stopped when dropped.
struct Sound {
    children: Vec<Child>,
    dir: tempfile::TempDir,
    bus: String,
}

impl Drop for Sound {
    fn drop(&mut self) {
        for child in self.children.iter_mut().rev() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Sound {
    fn start(bus: &Bus) -> Sound {
        let dir = tempfile::tempdir().unwrap();
        let conf = dir.path().join("config/pipewire/pipewire.conf.d");
        std::fs::create_dir_all(&conf).unwrap();
        for d in ["run", "state", "data"] {
            std::fs::create_dir_all(dir.path().join(d)).unwrap();
        }
        // A microphone is PipeWire's test tone: a null sink called a source
        // fails to start, and Quickshell connects anew on such an error.
        let node = |name: &str, says: &str, class: &str| {
            let factory =
                if class == "Audio/Sink" { "support.null-audio-sink" } else { "audiotestsrc" };
            format!(
                "{{ factory = adapter args = {{ factory.name = {factory} \
                 node.name = \"{name}\" node.description = \"{says}\" media.class = {class} \
                 audio.position = [ FL FR ] object.linger = true }} }}\n"
            )
        };
        let text = [
            node("speakers", "Desk Speakers", "Audio/Sink"),
            node("headset", "Test Headset", "Audio/Sink"),
            node("tv", "A Television With A Very Long Name Digital Stereo (HDMI 2)", "Audio/Sink"),
            node("mic_a", "Webcam Mic", "Audio/Source"),
            node("mic_b", "Headset Mic", "Audio/Source"),
        ];
        std::fs::write(
            conf.join("10-test.conf"),
            format!(
                "context.spa-libs = {{ audiotestsrc = audiotestsrc/libspa-audiotestsrc }}\n\
                 context.objects = [\n{}]\n",
                text.concat()
            ),
        )
        .unwrap();
        // Ten minutes of nothing, to play.
        let bytes = 48_000u32 * 2 * 600;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + bytes).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(48_000u32.to_le_bytes());
        wav.extend(96_000u32.to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(bytes.to_le_bytes());
        wav.resize(wav.len() + bytes as usize, 0);
        std::fs::write(dir.path().join("silence.wav"), wav).unwrap();

        let mut sound = Sound { children: Vec::new(), dir, bus: bus.address.clone() };
        sound.run("pipewire", &[]);
        std::thread::sleep(Duration::from_secs(1));
        sound.run("wireplumber", &["-p", "policy"]);
        wait_for(8, || {
            sound.nodes().iter().any(|n| n["info"]["props"]["node.name"] == "mic_b").then_some(())
        })
        .expect("the devices are there");
        std::thread::sleep(Duration::from_millis(800));
        sound
    }

    fn command(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        c.env("PIPEWIRE_RUNTIME_DIR", self.dir.path().join("run"))
            .env("XDG_CONFIG_HOME", self.dir.path().join("config"))
            .env("XDG_STATE_HOME", self.dir.path().join("state"))
            .env("XDG_DATA_HOME", self.dir.path().join("data"))
            .env("DBUS_SESSION_BUS_ADDRESS", &self.bus)
            .env("DBUS_SYSTEM_BUS_ADDRESS", &self.bus)
            .env_remove("PIPEWIRE_REMOTE")
            .env_remove("PULSE_SERVER")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        c
    }

    fn run(&mut self, program: &str, args: &[&str]) {
        let child = self.command(program).args(args).spawn();
        self.children.push(child.unwrap_or_else(|e| panic!("start {program}: {e}")));
    }

    /// Start an app that plays or records, under `name`, with more of a
    /// stream's properties.
    fn app(&mut self, program: &str, name: &str, props: &str) {
        let props = format!("{{ application.name = \"{name}\" node.name = \"{name}\" {props} }}");
        let file = if program == "pw-play" { "silence.wav" } else { "recorded.wav" };
        let file = self.dir.path().join(file).display().to_string();
        self.run(program, &["-P", &props, &file]);
    }

    fn stop_last(&mut self) {
        let mut child = self.children.pop().unwrap();
        let _ = child.kill();
        let _ = child.wait();
    }

    /// Take a device away.
    fn unplug(&self, device: &str) {
        let all = self.nodes();
        let node = all.iter().find(|n| n["info"]["props"]["node.name"] == device);
        let id = node.unwrap_or_else(|| panic!("{device} is there"))["id"].to_string();
        assert!(self.command("pw-cli").args(["destroy", &id]).status().unwrap().success());
    }

    /// A device turns up, or comes back: the same name, with a new serial.
    fn plug(&self, device: &str, says: &str) {
        let props = format!(
            "{{ factory.name = support.null-audio-sink node.name = \"{device}\" \
             node.description = \"{says}\" media.class = Audio/Sink \
             audio.position = [ FL FR ] object.linger = true }}"
        );
        let made = self.command("pw-cli").args(["create-node", "adapter", &props]).status();
        assert!(made.unwrap().success());
    }

    fn app_id(&self, app: &str) -> String {
        let all = self.nodes();
        all.iter().find(|n| n["info"]["props"]["node.name"] == app).unwrap()["id"].to_string()
    }

    /// A device's serial, by the name people see.
    fn serial(&self, says: &str) -> String {
        let all = self.nodes();
        let node = all.iter().find(|n| n["info"]["props"]["node.description"] == says).unwrap();
        node["info"]["props"]["object.serial"].to_string()
    }

    fn set_default(&self, device: &str) {
        let all = self.nodes();
        let node = all.iter().find(|n| n["info"]["props"]["node.name"] == device).unwrap();
        let id = node["id"].to_string();
        assert!(self.command("wpctl").args(["set-default", &id]).status().unwrap().success());
    }

    fn nodes(&self) -> Vec<serde_json::Value> {
        let out = self.command("pw-dump").stdout(Stdio::piped()).output().unwrap();
        serde_json::from_slice(&out.stdout).unwrap_or_default()
    }

    /// The device an app's stream is linked to.
    fn device_of(&self, app: &str) -> Option<String> {
        let all = self.nodes();
        let name = |id: &serde_json::Value| {
            let n = all.iter().find(|n| &n["id"] == id)?;
            Some(n["info"]["props"]["node.name"].as_str()?.to_string())
        };
        all.iter().filter(|n| n["type"] == "PipeWire:Interface:Link").find_map(|l| {
            let from = name(&l["info"]["output-node-id"])?;
            let to = name(&l["info"]["input-node-id"])?;
            if from == app {
                Some(to)
            } else if to == app {
                Some(from)
            } else {
                None
            }
        })
    }

    #[track_caller]
    fn plays_on(&self, app: &str, device: &str) {
        let mut last = None;
        let there = wait_for(5, || {
            last = self.device_of(app);
            (last.as_deref() == Some(device)).then_some(())
        });
        assert!(there.is_some(), "{app} is on {last:?}, not {device}");
    }
}

/// With more than one output, each app in the sound panel says where it
/// plays, and a click on that opens a list to choose from: the sound goes
/// there, stays there the next time the app plays, and Default gives it back.
/// Real clicks, on a PipeWire of the test's own.
///
/// An app follows its device when that goes and comes back, one that may not
/// be moved says where it really is, and a long list opens at the one in use.
#[test]
#[ignore = "starts a nested Hyprland, Quickshell and PipeWire"]
fn an_app_is_sent_to_a_device_of_its_own() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let program = bar::program().expect("Quickshell is installed");
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("config");
    let config = dir.path().join("nested.lua");
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.monitor({ output = \"\", mode = \"1600x900\", position = \"0x0\", scale = 1 })\n\
         hl.config({ misc = { background_color = \"rgba(808080ff)\", disable_hyprland_logo = true,\n\
                              disable_splash_rendering = true } })\n",
    )
    .unwrap();
    // What an app's second line says: after its name, its mute and percent.
    let route = |all: &str, app: &str| {
        let at = all.lines().position(|l| l.contains(app)).expect("the app is listed");
        all.lines().nth(at + 3).unwrap().split('|').next().unwrap().to_string()
    };
    let scheme = named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
    let machine = Machine { nerd_font: true, routes: true, ..Default::default() };
    let bus = private_bus();
    let nested = start_hyprland(&config);
    for style in ["neumorphic", "acrylic", "neubrutalism", "flat"] {
        let mut sound = Sound::start(&bus);
        // One that may not be moved, one that listens to an output, one that
        // records, and one that plays, last in the list.
        sound.app("pw-play", "Fixed", "node.dont-reconnect = true");
        sound.app("pw-record", "Visualizer", "stream.capture.sink = true");
        sound.app("pw-record", "Recorder", "");
        sound.app("pw-play", "Music", "");
        for (app, device) in [
            ("Fixed", "speakers"),
            ("Visualizer", "speakers"),
            ("Recorder", "mic_a"),
            ("Music", "speakers"),
        ] {
            sound.plays_on(app, device);
        }

        let settings = BarSettings { style: style.into(), ..Default::default() };
        bar::install(&home, &settings, &machine, &scheme).unwrap();
        let shell = bar::dir(&home).join("shell.qml");
        let text = std::fs::read_to_string(&shell).unwrap();
        let end = text.rfind('}').unwrap();
        // Finds what is on the panel by its text, and clicks it.
        std::fs::write(
            &shell,
            format!(
                r#"import QtTest
{}
    Item {{
        id: finder
        TestCase {{ id: tc; when: false }}
        function all(item) {{
            if (!item.visible || item.opacity === 0) return [];
            let out = typeof item.text === "string" && item.text !== "" ? [item] : [];
            for (const c of item.children) out = out.concat(all(c));
            return out;
        }}
    }}
    IpcHandler {{
        target: "test"
        // Scrolls the panel to its foot.
        function foot(): void {{
            const find = item => {{
                if (item.contentY !== undefined) return item;
                for (const c of item.children) {{ const f = find(c); if (f) return f; }}
                return null;
            }};
            const list = find(soundWindow.contentItem);
            list.contentY = Math.max(0, list.contentHeight - list.height);
        }}
        function texts(): string {{
            return finder.all(soundWindow.contentItem).map(t => {{
                const p = t.mapToItem(null, 0, 0);
                return [t.text, Math.round(p.x), Math.round(p.y)].join("|");
            }}).join("\n");
        }}
        // The first `text` after the one that has `after` in it, or the
        // last on the panel.
        function click(after: string, text: string): string {{
            const found = finder.all(soundWindow.contentItem);
            const from = after === "" ? 0 : found.findIndex(t => t.text.indexOf(after) >= 0);
            const hits = found.slice(Math.max(0, from)).filter(t => t.text === text);
            const it = after === "" ? hits[hits.length - 1] : hits[0];
            if (from < 0 || !it) return "none";
            tc.mouseClick(it, it.width / 2, it.height / 2);
            return "ok";
        }}
    }}
}}
"#,
                &text[..end]
            ),
        )
        .unwrap();
        let log_path = dir.path().join(format!("qs-{style}.log"));
        let log = std::fs::File::create(&log_path).unwrap();
        let mut qs = sound
            .command(program.to_str().unwrap())
            .arg("-p")
            .arg(bar::dir(&home))
            .env("WAYLAND_DISPLAY", &nested.socket)
            .env("HYPRLAND_INSTANCE_SIGNATURE", &nested.sig)
            .env("QT_QPA_PLATFORM", "wayland")
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .expect("start Quickshell");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let call = |args: &[&str]| {
                let out = Command::new(&program)
                    .args(["ipc", "--pid", &qs.id().to_string(), "call"])
                    .args(args)
                    .env("WAYLAND_DISPLAY", &nested.socket)
                    .output()
                    .unwrap();
                assert!(out.status.success(), "{args:?}: {out:?}");
                String::from_utf8_lossy(&out.stdout).trim().to_string()
            };
            let texts = || {
                std::thread::sleep(Duration::from_millis(500));
                call(&["test", "texts"])
            };
            let click = |after: &str, text: &str| {
                assert_eq!(
                    call(&["test", "click", after, text]),
                    "ok",
                    "{style}: {after} {text} in\n{}",
                    call(&["test", "texts"])
                );
                std::thread::sleep(Duration::from_millis(500));
            };
            // Where the panel's own texts are, without the list over it.
            let shown = |name: &str| {
                let all = texts();
                shot(&nested.socket, &format!("sound-{name}-{style}"));
                all
            };
            wait_for(6, || (!bar_layers(&nested.sig).is_empty()).then_some(()))
                .expect("the bar is up");
            std::thread::sleep(Duration::from_millis(1500));
            call(&["sound", "open"]);
            std::thread::sleep(Duration::from_millis(700));
            let before = shown("panel");
            let count = |all: &str, text: &str| {
                all.lines().filter(|l| l.split('|').next() == Some(text)).count()
            };
            assert_eq!(count(&before, "Default · Desk Speakers"), 2, "{style}:\n{before}");
            assert_eq!(count(&before, "Default · Webcam Mic"), 1, "{style}:\n{before}");

            // The app that may not be moved has no list.
            click("Fixed", "Desk Speakers");
            assert_eq!(texts(), before, "{style}: Fixed opens nothing");

            // The list opens over the panel: nothing in
            // the panel has moved.
            click("Music", "Default · Desk Speakers");
            let open = shown("list");
            assert!(open.starts_with(&before), "{style}: moved:\n{before}\n\n{open}");
            assert_eq!(count(&open, "Default"), 1, "{style}:\n{open}");
            // A click elsewhere closes it, and does no more than that.
            click("Output", "Test Headset");
            assert_eq!(texts(), before, "{style}: closed again");
            sound.plays_on("Music", "speakers");

            click("Music", "Default · Desk Speakers");
            click("", "Test Headset");
            sound.plays_on("Music", "headset");
            sound.plays_on("Visualizer", "speakers");
            let moved = shown("moved");
            assert_eq!(count(&moved, "Test Headset"), 2, "{style}: its line says so\n{moved}");
            assert_eq!(count(&moved, "Default"), 0, "{style}: the list has closed\n{moved}");

            // One that listens to an output is given outputs, one that
            // records, inputs.
            click("Visualizer", "Default · Desk Speakers");
            click("", "Test Headset");
            sound.plays_on("Visualizer", "headset");
            click("Recorder", "Default · Webcam Mic");
            click("", "Headset Mic");
            sound.plays_on("Recorder", "mic_b");

            // It stays where it is when the default changes, and says so.
            sound.set_default("tv");
            sound.plays_on("Fixed", "speakers");
            let fixed = texts();
            assert_eq!(route(&fixed, "Fixed"), "Desk Speakers", "{style}:\n{fixed}");
            sound.set_default("speakers");
            call(&["sound", "close"]);
        }));
        let again = result.is_ok().then(|| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // The next time it plays, it goes where it was sent.
                std::thread::sleep(Duration::from_millis(1500));
                sound.stop_last();
                sound.app("pw-play", "Music", "");
                sound.plays_on("Music", "headset");
                let call = |args: &[&str]| {
                    let out = Command::new(&program)
                        .args(["ipc", "--pid", &qs.id().to_string(), "call"])
                        .args(args)
                        .env("WAYLAND_DISPLAY", &nested.socket)
                        .output()
                        .unwrap();
                    std::thread::sleep(Duration::from_millis(700));
                    String::from_utf8_lossy(&out.stdout).trim().to_string()
                };
                call(&["sound", "open"]);
                let all = call(&["test", "texts"]);
                // The output, the visualizer's and the music's.
                assert_eq!(
                    all.lines().filter(|l| l.starts_with("Test Headset|")).count(),
                    3,
                    "{style}: read when it opens\n{all}"
                );
                assert_eq!(call(&["test", "click", "Music", "Test Headset"]), "ok");
                shot(&nested.socket, &format!("sound-chosen-{style}"));
                assert_eq!(call(&["test", "click", "", "Default"]), "ok");
                sound.plays_on("Music", "speakers");

                // Sent to a device that goes and comes back, it follows.
                assert_eq!(call(&["test", "click", "Music", "Default · Desk Speakers"]), "ok");
                assert_eq!(call(&["test", "click", "", "Test Headset"]), "ok");
                sound.plays_on("Music", "headset");
                std::thread::sleep(Duration::from_millis(800));
                call(&["sound", "close"]);
                sound.unplug("headset");
                sound.plays_on("Music", "speakers");
                std::thread::sleep(Duration::from_millis(800));
                sound.plug("headset", "Test Headset");
                sound.plays_on("Music", "headset");
                // Given back while the device is away, it does not.
                sound.unplug("headset");
                sound.plays_on("Music", "speakers");
                std::thread::sleep(Duration::from_millis(800));
                call(&["sound", "open"]);
                assert_eq!(call(&["test", "click", "Music", "Default · Desk Speakers"]), "ok");
                std::thread::sleep(Duration::from_millis(500));
                assert_eq!(call(&["test", "click", "", "Default"]), "ok");
                sound.plug("headset", "Test Headset");
                std::thread::sleep(Duration::from_millis(1500));
                sound.plays_on("Music", "speakers");
                call(&["sound", "close"]);

                // More devices than the list has room for.
                for i in 0..24 {
                    sound.plug(&format!("extra{i}"), &format!("Extra {i}"));
                }
                std::thread::sleep(Duration::from_millis(1500));
                call(&["sound", "open"]);
                call(&["test", "foot"]);
                assert_eq!(call(&["test", "click", "Music", "Default · Desk Speakers"]), "ok");
                std::thread::sleep(Duration::from_millis(500));
                assert_eq!(call(&["test", "click", "", "Default"]), "ok");
                let last = {
                    let all = call(&["test", "texts"]);
                    let mut names = all.lines().map(|l| l.split('|').next().unwrap());
                    names.rfind(|n| n.starts_with("Extra ")).unwrap().to_string()
                };
                let id = sound.app_id("Music");
                let serial = sound.serial(&last);
                let sent = sound
                    .command("pw-metadata")
                    .args([&id, "target.object", &serial, "Spa:Id"])
                    .status();
                assert!(sent.unwrap().success());
                std::thread::sleep(Duration::from_millis(700));
                assert_eq!(call(&["test", "click", "Music", &last]), "ok");
                std::thread::sleep(Duration::from_millis(500));
                shot(&nested.socket, &format!("sound-long-{style}"));
                let all = call(&["test", "texts"]);
                let y = |l: &str| l.split('|').nth(2).unwrap().parse::<i64>().unwrap();
                // The list's row for it, which comes last, is above the
                // app's own row: not below the list's edge.
                let row = all.lines().rfind(|l| l.starts_with(&format!("{last}|"))).unwrap();
                let music = all.lines().find(|l| l.contains("Music")).unwrap();
                assert!(y(row) > 0 && y(row) < y(music), "{style}: {row} by {music}");
            }))
        });
        let _ = qs.kill();
        let _ = qs.wait();
        let text = std::fs::read_to_string(&log_path).unwrap_or_default();
        for r in [Some(result), again].into_iter().flatten() {
            if let Err(e) = r {
                eprintln!("{text}");
                std::panic::resume_unwind(e);
            }
        }
        let bad: Vec<&str> = text
            .lines()
            .filter(|l| l.contains("ERROR") || (l.contains("WARN") && l.contains(".qml")))
            .collect();
        assert!(bad.is_empty(), "{style}: QML problems:\n{}", bad.join("\n"));
        wait_for(5, || bar_layers(&nested.sig).is_empty().then_some(()));
    }
}
