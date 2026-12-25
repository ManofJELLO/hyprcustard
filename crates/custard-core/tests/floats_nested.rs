//! Windows floated at a usable size, by a real Hyprland.
//!
//! Runs a nested, headless Hyprland — its own output is disabled before it
//! opens, so nothing appears on screen — with a look block as the app writes
//! it, and floats terminals there in every way the block has to answer for.
//! Ignored by default: it needs Hyprland, kitty and a Wayland session to
//! nest in. Run it alone, as it looks for the instance that comes up:
//!
//! cargo test -p custard-core --test floats_nested -- --ignored --nocapture

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use custard_core::look::{self, Look, LookValue};
use custard_core::{floats, hyprctl};
use serde_json::Value;

/// The screen, and the room a bar takes at the top of it.
const SCREEN: (i64, i64) = (1920, 1080);
const BAR: i64 = 46;

struct Nested {
    child: Child,
    sig: String,
    _dir: tempfile::TempDir,
}

impl Drop for Nested {
    fn drop(&mut self) {
        let _ = hyprctl::on_instance(&self.sig, &["dispatch", "hl.dsp.exit()"]);
        std::thread::sleep(Duration::from_millis(500));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Window {
    at: (i64, i64),
    size: (i64, i64),
    floating: bool,
    maximized: bool,
}

impl Window {
    fn on_screen(&self) -> bool {
        let ((x, y), (w, h)) = (self.at, self.size);
        x >= 0 && y >= BAR && x + w <= SCREEN.0 && y + h <= SCREEN.1
    }

    /// 85% of `tile`, and about its middle.
    fn fits_tile(&self, tile: &Window) -> bool {
        let share = |now: i64, of: i64| (now - of * 85 / 100).abs() <= 2;
        let middle = |w: &Window| (w.at.0 + w.size.0 / 2, w.at.1 + w.size.1 / 2);
        let ((x, y), (tx, ty)) = (middle(self), middle(tile));
        share(self.size.0, tile.size.0)
            && share(self.size.1, tile.size.1)
            && (x - tx).abs() <= 8
            && (y - ty).abs() <= 8
    }
}

impl Nested {
    fn start(look: &Look) -> Nested {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("hyprland.lua");
        let own = format!(
            "hl.monitor({{ output = \"WAYLAND-1\", disabled = true }})\n\
             hl.monitor({{ output = \"\", mode = \"{}x{}@60\", position = \"0x0\", scale = 1, \
             reserved = {{ top = {BAR} }} }})\n\
             hl.config({{ xwayland = {{ enabled = false }}, animations = {{ enabled = false }}, \
             general = {{ layout = \"master\", border_size = 0, gaps_out = 4, gaps_in = 2 }} }})\n\
             hl.window_rule({{ match = {{ class = \".*\" }}, suppress_event = \"maximize\" }})\n",
            SCREEN.0, SCREEN.1
        );
        let block = look::emit(look).unwrap();
        std::fs::write(
            &config,
            custard_core::block::splice_with(&own, &block, &look::MARKERS).unwrap(),
        )
        .unwrap();

        let before = hyprctl::instances().unwrap_or_default();
        let mut command = Command::new("Hyprland");
        for gone in ["HYPRLAND_INSTANCE_SIGNATURE", "NOTIFY_SOCKET", "HYPRLAND_CMD", "DISPLAY"] {
            command.env_remove(gone);
        }
        for (var, at) in [
            ("HOME", ""),
            ("XDG_CONFIG_HOME", ".config"),
            ("XDG_DATA_HOME", ".local/share"),
            ("XDG_STATE_HOME", ".local/state"),
            ("XDG_CACHE_HOME", ".cache"),
        ] {
            command.env(var, dir.path().join("home").join(at));
        }
        let child = command
            .arg("-c")
            .arg(&config)
            .env("GSETTINGS_BACKEND", "memory")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start a nested Hyprland");
        let mut nested = Nested { child, sig: String::new(), _dir: dir };
        let deadline = Instant::now() + Duration::from_secs(15);
        while nested.sig.is_empty() {
            assert!(Instant::now() < deadline, "the nested Hyprland did not come up");
            std::thread::sleep(Duration::from_millis(200));
            let now = hyprctl::instances().unwrap_or_default();
            if let Some(new) = now.iter().find(|i| !before.iter().any(|b| b.instance == i.instance))
            {
                nested.sig = new.instance.clone();
            }
        }
        std::thread::sleep(Duration::from_millis(800));
        nested.ctl(&["output", "create", "headless"]);
        std::thread::sleep(Duration::from_millis(800));
        nested
    }

    fn ctl(&self, args: &[&str]) -> String {
        hyprctl::on_instance(&self.sig, args).unwrap()
    }

    fn eval(&self, lua: &str) {
        let out = self.ctl(&["eval", lua]);
        assert!(!out.starts_with("error"), "{out}\n{lua}");
        std::thread::sleep(Duration::from_millis(400));
    }

    fn windows(&self) -> Vec<(String, Window)> {
        let all: Value = serde_json::from_str(&self.ctl(&["clients", "-j"])).unwrap();
        let pair = |v: &Value| (v[0].as_i64().unwrap(), v[1].as_i64().unwrap());
        all.as_array()
            .unwrap()
            .iter()
            .map(|w| {
                let window = Window {
                    at: pair(&w["at"]),
                    size: pair(&w["size"]),
                    floating: w["floating"].as_bool().unwrap(),
                    maximized: w["fullscreen"] == 1,
                };
                (w["class"].as_str().unwrap().to_string(), window)
            })
            .collect()
    }

    fn window(&self, class: &str) -> Window {
        self.windows().into_iter().find(|(c, _)| c == class).expect("the window").1
    }

    /// Open a terminal called `class`, once it is there to see.
    fn open(&self, class: &str) -> Window {
        self.eval(&format!(
            "hl.exec_cmd(\"kitty --config NONE -o confirm_os_window_close=0 --class {class} \
             --title {class} sleep 600\")"
        ));
        let deadline = Instant::now() + Duration::from_secs(15);
        while !self.windows().iter().any(|(c, _)| c == class) {
            assert!(Instant::now() < deadline, "{class} did not open");
            std::thread::sleep(Duration::from_millis(100));
        }
        std::thread::sleep(Duration::from_millis(500));
        self.window(class)
    }

    fn float(&self, class: &str) -> Window {
        self.eval(&format!(
            "hl.dispatch(hl.dsp.window.float({{ action = \"toggle\", window = \"class:{class}\" }}))"
        ));
        self.window(class)
    }

    fn resize(&self, class: &str, (x, y): (i64, i64)) {
        self.eval(&format!(
            "hl.dispatch(hl.dsp.window.resize({{ x = {x}, y = {y}, window = \"class:{class}\" }}))"
        ));
    }

    fn maximize(&self, class: &str) -> Window {
        self.eval(&format!(
            "hl.dispatch(hl.dsp.focus({{ window = \"class:{class}\" }})) \
             hl.dispatch(hl.dsp.window.fullscreen({{ mode = \"maximized\", action = \"toggle\" }}))"
        ));
        self.window(class)
    }

    fn close(&self, class: &str) {
        self.eval(&format!("hl.dispatch(hl.dsp.window.close({{ window = \"class:{class}\" }}))"));
        std::thread::sleep(Duration::from_millis(400));
    }
}

#[test]
#[ignore = "starts a nested Hyprland"]
fn a_floated_window_can_be_worked_with_and_keeps_its_size() {
    let on = LookValue::Bool(true);
    let mut l = Look::default();
    l.values.insert(floats::KEY.into(), on.clone());
    let n = Nested::start(&l);
    let errors = n.ctl(&["configerrors"]);
    assert!(errors.trim().is_empty(), "{errors}");

    // Alone, its tile is the whole screen.
    let tile = n.open("a");
    let a = n.float("a");
    assert!(a.floating && a.on_screen() && a.fits_tile(&tile), "{tile:?} -> {a:?}");

    // The size it is given stays, tiled in between, even a large one.
    // and past the config being read again, or closing it, for the next one.
    for size in [(1800, 1000), (500, 1000), (900, 600)] {
        n.resize("a", size);
        assert!(!n.float("a").floating);
        let a = n.float("a");
        assert!(a.size == size && a.on_screen(), "{a:?}");
        n.float("a");
        n.ctl(&["reload", "config-only"]);
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(n.float("a").size, size);
        n.close("a");
        assert!(!n.open("a").floating);
        assert_eq!(n.float("a").size, size);
    }
    // Closed while it fills the screen: the size it had before.
    n.maximize("a");
    n.close("a");
    n.open("a");
    assert_eq!(n.float("a").size, (900, 600));
    n.close("a");

    // A size and place set along with the floating are left alone.
    n.open("p");
    n.eval(
        "local w = \"class:p\" \
         hl.dispatch(hl.dsp.window.float({ window = w })) \
         hl.dispatch(hl.dsp.window.resize({ x = 600, y = 1030, window = w })) \
         hl.dispatch(hl.dsp.window.move({ x = 0, y = 48, window = w }))",
    );
    let p = n.window("p");
    assert!(p.at == (0, 48) && p.size == (600, 1030), "{p:?}");
    n.close("p");

    // Put into a floating group, a window takes the group's size.
    n.open("g");
    n.open("h");
    n.float("g");
    n.resize("g", (600, 1000));
    n.eval("hl.dispatch(hl.dsp.group.toggle({ window = \"class:g\" }))");
    n.eval("hl.get_window(\"class:g\").group:add(hl.get_window(\"class:h\"))");
    assert_eq!(n.window("g").size, (600, 1000));
    assert_eq!(n.window("h").size, (600, 1000));
    n.close("g");
    n.close("h");

    // Opened with the screen to itself, then sharing it: the tile it has now.
    n.open("b");
    n.open("c");
    let tile = n.window("b");
    let b = n.float("b");
    assert!(b.on_screen() && b.fits_tile(&tile), "{tile:?} -> {b:?}");
    n.float("b");

    // Maximized: a usable size once it no longer is.
    let tile = n.window("c");
    assert!(n.maximize("c").maximized);
    assert!(n.float("c").maximized);
    let c = n.maximize("c");
    assert!(c.floating && c.on_screen() && c.fits_tile(&tile), "{tile:?} -> {c:?}");

    // Off, as the switch does it, and Hyprland floats windows its own way.
    n.close("b");
    n.close("c");
    n.eval(look::config_call(&[(floats::KEY, &LookValue::Bool(false))]).trim_end());
    assert_eq!(n.ctl(&["repl", &format!("return {}", floats::RUNNING)]).trim(), "false");
    n.open("d");
    let d = n.float("d");
    assert!(!d.on_screen(), "Hyprland does this itself now? {d:?}");
    // And on again.
    n.eval(look::config_call(&[(floats::KEY, &on)]).trim_end());
    n.close("d");
    n.open("e");
    assert!(n.float("e").on_screen());
}
