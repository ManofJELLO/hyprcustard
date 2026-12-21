//! Title bars, against a real compositor with CustardBars loaded.
//!
//! Ignored by default: it starts a second Hyprland, so it needs a Wayland
//! session, CustardBars (built by hyprpm, or at `$CUSTARDBARS_SO`), a
//! terminal and `grim`. Run it
//! deliberately:
//!
//! ```sh
//! cargo test -p custard-core --test titlebars_live -- --ignored --test-threads=1 --nocapture
//! ```
//!
//! `CUSTARD_PREVIEW_OUT` says where to leave the captured frames.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use custard_core::look::{config_call, LookValue};
use custard_core::preview::{Preview, Request};
use custard_core::rules;
use custard_core::titlebars;

fn out_dir() -> PathBuf {
    std::env::var_os("CUSTARD_PREVIEW_OUT").map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

/// The color at `(x, y)` of a captured frame.
fn pixel(png_bytes: &[u8], (x, y): (usize, usize)) -> [u8; 3] {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png_bytes)).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    let channels = info.color_type.samples();
    let at = y * info.line_size + x * channels;
    [buf[at], buf[at + 1], buf[at + 2]]
}

fn on(signature: &str, args: &[&str]) -> String {
    let out = Command::new("hyprctl").arg("-i").arg(signature).args(args).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A window rule hiding the bar, as the Look rules page makes it.
fn no_bar_rule() -> rules::Rule {
    rules::edited(
        &rules::Rule::new("bars-test", rules::RuleKind::Window),
        &serde_json::json!({ "matches": { "class": ".*" }, "effects": { "custardbars_no_bar": true } }),
    )
    .unwrap()
}

fn bars_lua(color: &str) -> String {
    let values = [
        ("plugin.custardbars.bar_height", LookValue::Int(30)),
        ("plugin.custardbars.bar_color", LookValue::Color(color.into())),
        // Nested as `col = { text = ... }`: one bad key fails the whole call,
        // and then the color above would not take either.
        ("plugin.custardbars.col.text", LookValue::Color("#ffffffff".into())),
        ("plugin.custardbars.bar_text_align", LookValue::Text("left".into())),
    ];
    let refs: Vec<(&str, &LookValue)> = values.iter().map(|(k, v)| (*k, v)).collect();
    titlebars::preview_lua(&refs, &titlebars::starter())
}

/// Low in the bar of the left-hand window, clear of its title.
const BAR: (usize, usize) = (200, 30);

#[test]
#[ignore = "starts a nested Hyprland; needs a session, CustardBars and grim"]
fn the_bars_preview_runs_and_follows_an_edit() {
    let plugin_so = std::env::var_os("CUSTARDBARS_SO")
        .map(PathBuf::from)
        .or_else(|| custard_core::hyprpm::plugin_so(titlebars::PLUGIN))
        .expect("CustardBars built, by hyprpm or at $CUSTARDBARS_SO");
    let mut preview = Preview::new();
    let request = Request {
        original: PathBuf::from("titlebars.lua"),
        source: bars_lua("#ffd02020"),
        is_animation: false,
        is_motion_driven: false,
        plugin_so,
        size: (760, 480),
        hold_secs: 0.0,
        background: 0x1e1e2e,
        desktop_backdrop: false,
        bars: true,
        border: false,
    };
    preview.start(&request).expect("the preview should start");
    std::thread::sleep(Duration::from_secs(4));
    let sig = preview.signature().expect("running").to_string();

    let before = std::fs::read(preview.capture().expect("a frame")).unwrap();
    std::fs::write(out_dir().join("titlebars-before.png"), &before).unwrap();
    let [r, _, b] = pixel(&before, BAR);
    assert!(r > b + 80, "the bar should be red, got {:?}", pixel(&before, BAR));

    // Every button made it in, and nothing complained.
    assert_eq!(on(&sig, &["configerrors"]), "", "the preview's config has errors");

    // An edit reaches the preview by a rewrite and a reload.
    preview.set_source(&bars_lua("#ff2040d0")).expect("the edit is written");
    std::thread::sleep(Duration::from_millis(1500));
    let after = std::fs::read(preview.capture().expect("a frame")).unwrap();
    std::fs::write(out_dir().join("titlebars-after.png"), &after).unwrap();
    let [r, _, b] = pixel(&after, BAR);
    assert!(b > r + 80, "the bar should be blue now, got {:?}", pixel(&after, BAR));

    // The titles were put on the bars.
    let titles = on(
        &sig,
        &[
            "repl",
            "local t = {} for _, w in ipairs(hl.get_windows()) do \
                                    t[#t + 1] = w.title end return table.concat(t, ',')",
        ],
    );
    eprintln!("window titles: {titles}");

    // What the look block writes, live: a plugin's options sit behind the
    // guard, which `hyprctl eval` takes as a chunk of statements.
    let height = LookValue::Int(22);
    let lua = config_call(&[("plugin.custardbars.bar_height", &height)]);
    assert!(lua.starts_with("if hl.plugin and hl.plugin.custardbars then"), "{lua}");
    let out = on(&sig, &["eval", lua.trim_end()]);
    assert!(!out.starts_with("error"), "{out}");
    assert_eq!(on(&sig, &["repl", "return hl.get_config('plugin.custardbars.bar_height')"]), "22");

    // A Look rule taking the bar away, as the app puts it on the desktop.
    let out = on(&sig, &["eval", &rules::live_one("bars-test", Some(&no_bar_rule()), &[])]);
    assert!(!out.starts_with("error"), "{out}");
    std::thread::sleep(Duration::from_millis(800));
    let bare = std::fs::read(preview.capture().expect("a frame")).unwrap();
    std::fs::write(out_dir().join("titlebars-no-bar.png"), &bare).unwrap();
    let [r, _, b] = pixel(&bare, BAR);
    assert!(b < r + 40, "the bar should be gone, got {:?}", pixel(&bare, BAR));

    preview.stop();
}

#[test]
#[ignore = "starts a nested Hyprland; needs a session and CustardBars"]
fn the_guard_keeps_a_config_quiet_before_the_plugin_loads() {
    // A preview whose plugin is never loaded: the path is CustardBars', but
    // the instance only gets it if the load command can find it, and this
    // one is pointed at nothing.
    let mut preview = Preview::new();
    let request = Request {
        original: PathBuf::from("titlebars.lua"),
        source: bars_lua("#ffd02020"),
        is_animation: false,
        is_motion_driven: false,
        plugin_so: PathBuf::from("/dev/null"),
        size: (400, 300),
        hold_secs: 0.0,
        background: 0x1e1e2e,
        desktop_backdrop: false,
        bars: true,
        border: false,
    };
    preview.start(&request).expect("the preview should start");
    std::thread::sleep(Duration::from_secs(2));
    let sig = preview.signature().expect("running").to_string();
    assert_eq!(on(&sig, &["configerrors"]), "", "the guarded block must not complain");

    // And live: setting a plugin option without the plugin does nothing.
    let height = LookValue::Int(22);
    let out =
        on(&sig, &["eval", config_call(&[("plugin.custardbars.bar_height", &height)]).trim_end()]);
    assert!(!out.starts_with("error"), "{out}");

    // Nor does a rule with a title bar effect.
    let out = on(&sig, &["eval", &rules::live_one("bars-test", Some(&no_bar_rule()), &[])]);
    assert!(!out.starts_with("error"), "{out}");
    preview.stop();
}

/// A spot on a window's bar, and one on its body.
type Spots = ((usize, usize), (usize, usize));

/// Where each window's bar is, low and near its left end, clear of the
/// title and the buttons, and a spot on the card's light gray bar inside
/// the window: the unfocused window's first.
fn bar_and_body_spots(signature: &str) -> [Spots; 2] {
    let clients: serde_json::Value =
        serde_json::from_str(&on(signature, &["-j", "clients"])).unwrap();
    let mut spots: Vec<(i64, Spots)> = clients
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let x = c["at"][0].as_i64().unwrap() as usize;
            let y = c["at"][1].as_i64().unwrap() as usize;
            let w = c["size"][0].as_i64().unwrap() as usize;
            let focus = c["focusHistoryID"].as_i64().unwrap();
            // The bar sits on top of the window, outside its box.
            (-focus, ((x + w / 2, y - 4), (x + 30, y + 90)))
        })
        .collect();
    assert_eq!(spots.len(), 2, "two windows: {clients}");
    spots.sort_by_key(|s| s.0);
    [spots[0].1, spots[1].1]
}

#[test]
#[ignore = "starts a nested Hyprland; needs a session, CustardBars and grim"]
fn an_unfocused_bar_dims_with_its_window() {
    let plugin_so = std::env::var_os("CUSTARDBARS_SO")
        .map(PathBuf::from)
        .or_else(|| custard_core::hyprpm::plugin_so(titlebars::PLUGIN))
        .expect("CustardBars built, by hyprpm or at $CUSTARDBARS_SO");
    let mut preview = Preview::new();
    let request = Request {
        original: PathBuf::from("titlebars.lua"),
        source: bars_lua("#ffe0e0e0"),
        is_animation: false,
        is_motion_driven: false,
        plugin_so,
        size: (760, 480),
        hold_secs: 0.0,
        background: 0x1e1e2e,
        desktop_backdrop: false,
        bars: true,
        border: false,
    };
    preview.start(&request).expect("the preview should start");
    std::thread::sleep(Duration::from_secs(4));
    let sig = preview.signature().expect("running").to_string();

    // Opacity would darken an unfocused bar over the dark backdrop as well:
    // held at 1, only the dim is left.
    let out = on(
        &sig,
        &[
            "eval",
            "hl.config({ decoration = { dim_inactive = true, dim_strength = 0.5, \
             active_opacity = 1, inactive_opacity = 1 } })",
        ],
    );
    assert!(!out.starts_with("error"), "{out}");
    std::thread::sleep(Duration::from_millis(1500));

    let [(dim_bar, dim_body), (lit_bar, lit_body)] = bar_and_body_spots(&sig);
    let frame = std::fs::read(preview.capture().expect("a frame")).unwrap();
    std::fs::write(out_dir().join("titlebars-dim.png"), &frame).unwrap();
    let (db, lb) = (pixel(&frame, dim_bar), pixel(&frame, lit_bar));
    let (dw, lw) = (pixel(&frame, dim_body), pixel(&frame, lit_body));
    eprintln!("bars: unfocused {db:?}, focused {lb:?}; bodies: unfocused {dw:?}, focused {lw:?}");

    // Hyprland dims the body by the strength, and the bar should go as dark.
    let ratio = |a: [u8; 3], b: [u8; 3]| f64::from(a[0]) / f64::from(b[0].max(1));
    let (bar_ratio, body_ratio) = (ratio(db, lb), ratio(dw, lw));
    assert!((body_ratio - 0.5).abs() < 0.06, "Hyprland should dim the body by half: {body_ratio}");
    assert!(
        (bar_ratio - body_ratio).abs() < 0.06,
        "the bar dims {bar_ratio}, the body {body_ratio}"
    );

    // And it can be kept bright.
    let out = on(
        &sig,
        &["eval", "hl.config({ plugin = { custardbars = { dim_with_window = false } } })"],
    );
    assert!(!out.starts_with("error"), "{out}");
    std::thread::sleep(Duration::from_millis(600));
    let frame = std::fs::read(preview.capture().expect("a frame")).unwrap();
    std::fs::write(out_dir().join("titlebars-dim-off.png"), &frame).unwrap();
    let (db, lb) = (pixel(&frame, dim_bar), pixel(&frame, lit_bar));
    assert!(ratio(db, lb) > 0.95, "dim_with_window off: {db:?} against {lb:?}");

    // A window kept from dimming by a rule keeps its bar bright too.
    let out =
        on(&sig, &["eval", "hl.config({ plugin = { custardbars = { dim_with_window = true } } })"]);
    assert!(!out.starts_with("error"), "{out}");
    let out = on(
        &sig,
        &[
            "eval",
            "hl.window_rule({ name = \"bars-no-dim\", match = { class = \".*\" }, no_dim = true })",
        ],
    );
    assert!(!out.starts_with("error"), "{out}");
    std::thread::sleep(Duration::from_millis(1500));
    let frame = std::fs::read(preview.capture().expect("a frame")).unwrap();
    std::fs::write(out_dir().join("titlebars-no-dim.png"), &frame).unwrap();
    let (db, lb) = (pixel(&frame, dim_bar), pixel(&frame, lit_bar));
    let (dw, lw) = (pixel(&frame, dim_body), pixel(&frame, lit_body));
    eprintln!("no_dim: bars {db:?} {lb:?}; bodies {dw:?} {lw:?}");
    assert!(
        ratio(dw, lw) > 0.95,
        "Hyprland should leave a no_dim body alone: {dw:?} against {lw:?}"
    );
    assert!(ratio(db, lb) > 0.95, "no_dim: {db:?} against {lb:?}");

    preview.stop();
}

/// A see-through window over a blurred, light desktop: Hyprland dims the
/// blur behind it along with it, and the bar's has to go as dark.
#[test]
#[ignore = "starts a nested Hyprland; needs a session, CustardBars and grim"]
fn a_see_through_bar_dims_with_the_blur_behind_it() {
    let plugin_so = std::env::var_os("CUSTARDBARS_SO")
        .map(PathBuf::from)
        .or_else(|| custard_core::hyprpm::plugin_so(titlebars::PLUGIN))
        .expect("CustardBars built, by hyprpm or at $CUSTARDBARS_SO");
    let mut preview = Preview::new();
    let request = Request {
        original: PathBuf::from("titlebars.lua"),
        source: bars_lua("#ffe0e0e0"),
        is_animation: false,
        is_motion_driven: false,
        plugin_so,
        size: (760, 480),
        hold_secs: 0.0,
        background: 0xc0c0c8,
        desktop_backdrop: false,
        bars: true,
        border: false,
    };
    preview.start(&request).expect("the preview should start");
    std::thread::sleep(Duration::from_secs(4));
    let sig = preview.signature().expect("running").to_string();
    let out = on(
        &sig,
        &[
            "eval",
            "hl.config({ decoration = { dim_inactive = true, dim_strength = 0.5, \
             active_opacity = 0.6, inactive_opacity = 0.6, blur = { enabled = true, \
             ignore_opacity = true, noise = 0, contrast = 1, brightness = 1, vibrancy = 0 }, \
             shadow = { enabled = false } }, \
             plugin = { custardbars = { bar_blur = true } } })",
        ],
    );
    assert!(!out.starts_with("error"), "{out}");
    std::thread::sleep(Duration::from_millis(1500));

    let [(dim_bar, dim_body), (lit_bar, lit_body)] = bar_and_body_spots(&sig);
    let frame = std::fs::read(preview.capture().expect("a frame")).unwrap();
    std::fs::write(out_dir().join("titlebars-dim-blur.png"), &frame).unwrap();
    let (db, lb) = (pixel(&frame, dim_bar), pixel(&frame, lit_bar));
    let (dw, lw) = (pixel(&frame, dim_body), pixel(&frame, lit_body));
    eprintln!("bars: unfocused {db:?}, focused {lb:?}; bodies: unfocused {dw:?}, focused {lw:?}");
    let ratio = |a: [u8; 3], b: [u8; 3]| f64::from(a[0]) / f64::from(b[0].max(1));
    let (bar_ratio, body_ratio) = (ratio(db, lb), ratio(dw, lw));
    assert!((body_ratio - 0.5).abs() < 0.06, "Hyprland should dim it all by half: {body_ratio}");
    assert!(
        (bar_ratio - body_ratio).abs() < 0.04,
        "the bar dims {bar_ratio}, the body {body_ratio}"
    );
    preview.stop();
}

/// Neubrutalism's windows with a bar are square whatever the desktop's
/// rounding, and cast the bar's hard shadow alone. Only they do: a tiled
/// window, which has no bar, keeps the user's corners and shadow.
#[test]
#[ignore = "starts a nested Hyprland; needs a session, CustardBars and grim"]
fn a_neubrutalist_window_is_square_under_its_bar_with_one_shadow() {
    let plugin_so = std::env::var_os("CUSTARDBARS_SO")
        .map(PathBuf::from)
        .or_else(|| custard_core::hyprpm::plugin_so(titlebars::PLUGIN))
        .expect("CustardBars built, by hyprpm or at $CUSTARDBARS_SO");
    let mut look = custard_core::colors::hyprtoolkit::Look::plain(
        &custard_core::colors::named::builtins()[0].scheme(),
    );
    look.style = "neubrutalism".into();
    let source = format!(
        "hl.config({{ decoration = {{ rounding = 12, active_opacity = 1, inactive_opacity = 1, \
         dim_inactive = false, blur = {{ enabled = false }}, shadow = {{ enabled = true, \
         range = 24, render_power = 1, offset = {{ 0, 0 }}, color = \"rgba(000000ff)\", \
         color_inactive = \"rgba(000000ff)\" }} }}, general = {{ border_size = 0 }} }})\n{}",
        titlebars::style_file(&look, None)
    );
    let mut preview = Preview::new();
    let request = Request {
        original: PathBuf::from("titlebars.lua"),
        source,
        is_animation: false,
        is_motion_driven: false,
        plugin_so,
        size: (1000, 640),
        hold_secs: 0.0,
        background: 0xc0c0c8,
        desktop_backdrop: false,
        bars: true,
        border: false,
    };
    preview.start(&request).expect("the preview should start");
    std::thread::sleep(Duration::from_secs(3));
    let sig = preview.signature().expect("running").to_string();
    assert_eq!(on(&sig, &["configerrors"]).trim(), "");
    let clients = || -> Vec<serde_json::Value> {
        serde_json::from_str(&on(&sig, &["-j", "clients"])).unwrap()
    };
    let address = clients()[0]["address"].as_str().unwrap().to_string();
    let other = clients()[1]["address"].as_str().unwrap().to_string();
    let win = format!("window = \"address:{address}\"");
    for call in [
        format!("hl.dsp.window.float({{ action = \"on\", {win} }})"),
        format!("hl.dsp.window.resize({{ x = 320, y = 220, {win} }})"),
        format!("hl.dsp.window.move({{ x = 120, y = 160, {win} }})"),
    ] {
        eprintln!("{call}: {}", on(&sig, &["eval", &format!("hl.dispatch({call})")]));
    }
    std::thread::sleep(Duration::from_millis(1500));
    let prop = |a: &str, p: &str| on(&sig, &["getprop", &format!("address:{a}"), p]);
    let of = |a: &str| (prop(a, "rounding"), prop(a, "no_shadow"));
    let (floating, tiled) = (of(&address), of(&other));
    let frame = std::fs::read(preview.capture().expect("a frame")).unwrap();
    std::fs::write(out_dir().join("titlebars-brutal-float.png"), &frame).unwrap();
    preview.stop();
    assert_eq!(floating, ("0".into(), "true".into()));
    assert_eq!(tiled, ("12".into(), "false".into()));
    // The window is at 120,160 and 320 by 220: ink for five pixels past its
    // right side and bottom, and nothing of the bar in its top corners.
    assert_eq!(pixel(&frame, (442, 300)), [0, 0, 0], "the hard shadow, right");
    assert_eq!(pixel(&frame, (300, 382)), [0, 0, 0], "the hard shadow, below");
    // The other window's body is behind it: the same beside it as far off.
    assert_eq!(pixel(&frame, (448, 300)), pixel(&frame, (560, 300)), "and nothing soft past it");
    let bar = pixel(&frame, (300, 140));
    for corner in [(121, 162), (438, 162)] {
        assert_ne!(pixel(&frame, corner), bar, "the bar shows at {corner:?}");
    }
}

/// The bar goes on under the window's rounded top corners, and both edges
/// are smoothed there. The blur behind the window is smoothed too, and drawn
/// over the bar, so a thin curve of the desktop showed between the two.
#[test]
#[ignore = "starts a nested Hyprland; needs a session, CustardBars and grim"]
fn no_desktop_shows_between_a_bar_and_its_windows_round_corners() {
    let plugin_so = std::env::var_os("CUSTARDBARS_SO")
        .map(PathBuf::from)
        .or_else(|| custard_core::hyprpm::plugin_so(titlebars::PLUGIN))
        .expect("CustardBars built, by hyprpm or at $CUSTARDBARS_SO");
    let mut preview = Preview::new();
    let request = Request {
        original: PathBuf::from("titlebars.lua"),
        source: bars_lua("#ff101010"),
        is_animation: false,
        is_motion_driven: false,
        plugin_so,
        size: (1000, 640),
        hold_secs: 0.0,
        background: 0xff00ff,
        desktop_backdrop: false,
        bars: true,
        border: false,
    };
    preview.start(&request).expect("the preview should start");
    std::thread::sleep(Duration::from_secs(3));
    let sig = preview.signature().expect("running").to_string();
    let clients = || -> Vec<serde_json::Value> {
        serde_json::from_str(&on(&sig, &["-j", "clients"])).unwrap()
    };
    // Tiled, so that the desktop itself is behind the corners.
    let address = clients()[0]["address"].as_str().unwrap().to_string();
    let desktop = |[r, g, b]: [u8; 3]| r.min(b).saturating_sub(g);
    let mut seams = Vec::new();
    for (rounding, power, optimized, opacity) in [
        (6, 3.0, true, 1.0),
        (6, 3.0, false, 1.0),
        (12, 2.0, true, 1.0),
        (12, 2.0, false, 1.0),
        (20, 2.0, false, 1.0),
        (6, 3.0, false, 0.6),
        (12, 2.0, false, 0.6),
        (12, 2.0, false, 0.9),
    ] {
        let out = on(
            &sig,
            &[
                "eval",
                &format!(
                    "hl.config({{ general = {{ border_size = 0 }}, plugin = {{ custardbars = {{ bar_blur = true }} }}, decoration = {{ \
                     rounding = {rounding}, rounding_power = {power}, dim_inactive = false, \
                     active_opacity = {opacity}, inactive_opacity = {opacity}, shadow = {{ enabled = false }}, \
                     blur = {{ enabled = true, size = 6, passes = 3, noise = 0, ignore_opacity = true, new_optimizations = {optimized} }} }} }})"
                ),
            ],
        );
        assert!(!out.starts_with("error"), "{out}");
        std::thread::sleep(Duration::from_millis(1200));
        let c = clients().into_iter().find(|c| c["address"] == address.as_str()).unwrap();
        let n = |k: &str, i: usize| c[k][i].as_f64().unwrap().round() as usize;
        let (x, y, w) = (n("at", 0), n("at", 1), n("size", 0));
        let frame = std::fs::read(preview.capture().expect("a frame")).unwrap();
        let name = format!("titlebars-corner-{rounding}-{optimized}-{opacity}.png");
        std::fs::write(out_dir().join(name), &frame).unwrap();
        // How much of the magenta desktop is in the worst pixel around each
        // of the window's two top corners, the bar's own edge left out.
        let reach = rounding + 4;
        let worst = [x + 1, x + w - 1 - reach]
            .into_iter()
            .flat_map(|left| (0..reach).map(move |dx| left + dx))
            .flat_map(|px| (0..reach + 6).map(move |dy| (px, y - 6 + dy)))
            .map(|at| desktop(pixel(&frame, at)))
            .max()
            .unwrap();
        // A see-through window shows some of it everywhere.
        let plain = desktop(pixel(&frame, (x + w / 2, y - 3)))
            .max(desktop(pixel(&frame, (x + w / 2, y + 3))));
        let worst = worst.saturating_sub(plain);
        eprintln!("rounding {rounding}, power {power}, {optimized}, opacity {opacity}: {worst} of the desktop in a corner pixel");
        // And outside the curve the corner is the bar's own color.
        if rounding >= 12 && opacity == 1.0 {
            let (corner, bar) = (pixel(&frame, (x + 1, y + 1)), pixel(&frame, (x + 1, y - 4)));
            assert_eq!(corner, bar, "rounding {rounding}");
        }
        if worst > 12 {
            seams.push((rounding, power, opacity, worst));
        }
    }
    preview.stop();
    assert!(seams.is_empty(), "the desktop shows through: {seams:?}");
}

/// Hyprland blurs less behind a see-through window the more see-through it
/// is, so a bar that always blurred in full had its own, softer picture of
/// the desktop, with a step where it met the window.
#[test]
#[ignore = "starts a nested Hyprland; needs a session, CustardBars and grim"]
fn a_bars_blur_carries_on_into_its_windows() {
    let plugin_so = std::env::var_os("CUSTARDBARS_SO")
        .map(PathBuf::from)
        .or_else(|| custard_core::hyprpm::plugin_so(titlebars::PLUGIN))
        .expect("CustardBars built, by hyprpm or at $CUSTARDBARS_SO");
    let mut preview = Preview::new();
    let request = Request {
        original: PathBuf::from("titlebars.lua"),
        source: bars_lua("#20ff0000"),
        is_animation: false,
        is_motion_driven: false,
        plugin_so,
        size: (1000, 640),
        hold_secs: 0.0,
        background: 0xffffff,
        desktop_backdrop: false,
        bars: true,
        border: false,
    };
    preview.start(&request).expect("the preview should start");
    std::thread::sleep(Duration::from_secs(3));
    let sig = preview.signature().expect("running").to_string();
    let clients = || -> Vec<serde_json::Value> {
        serde_json::from_str(&on(&sig, &["-j", "clients"])).unwrap()
    };
    // One window floats over the other's left edge, so that a hard line of
    // the desktop's white against it runs down behind the bar and the body.
    let floating = clients()[0]["address"].as_str().unwrap().to_string();
    let under = clients()[1]["address"].as_str().unwrap().to_string();
    let place = |address: &str, (x, y, w, h): (i32, i32, i32, i32)| {
        let win = format!("window = \"address:{address}\"");
        for call in [
            format!("hl.dsp.window.float({{ action = \"on\", {win} }})"),
            format!("hl.dsp.window.resize({{ x = {w}, y = {h}, {win} }})"),
            format!("hl.dsp.window.move({{ x = {x}, y = {y}, {win} }})"),
        ] {
            let out = on(&sig, &["eval", &format!("hl.dispatch({call})")]);
            assert!(!out.starts_with("error"), "{call}: {out}");
        }
    };
    place(&under, (500, 60, 460, 540));
    place(&floating, (300, 240, 400, 300));
    let front =
        format!("hl.dispatch(hl.dsp.window.bring_to_top({{ window = \"address:{floating}\" }}))");
    on(&sig, &["eval", &front]);
    // A row's green, from the window's left side to its right, as a share of
    // the way between its darkest and its lightest; and how far apart those are.
    let along = |frame: &[u8], y: usize| -> (Vec<f64>, f64) {
        let row: Vec<f64> = (310..690).map(|x| f64::from(pixel(frame, (x, y))[1])).collect();
        let (lo, hi) = row.iter().fold((255.0_f64, 0.0_f64), |(l, h), v| (l.min(*v), h.max(*v)));
        let range = (hi - lo).max(1.0);
        (row.iter().map(|v| (v - lo) / range).collect(), range)
    };
    let mut steps = Vec::new();
    for (opacity, ignore) in [(1.0, true), (0.9, true), (0.6, true), (0.3, true), (0.6, false)] {
        let out = on(
            &sig,
            &[
                "eval",
                &format!(
                    "hl.config({{ general = {{ border_size = 0 }}, plugin = {{ custardbars = {{ bar_blur = true }} }}, decoration = {{ \
                     rounding = 6, dim_inactive = false, active_opacity = {opacity}, inactive_opacity = {opacity}, \
                     shadow = {{ enabled = false }}, blur = {{ enabled = true, size = 6, passes = 3, noise = 0, \
                     contrast = 1, brightness = 1, vibrancy = 0, ignore_opacity = {ignore} }} }} }})"
                ),
            ],
        );
        assert!(!out.starts_with("error"), "{out}");
        std::thread::sleep(Duration::from_millis(1200));
        let frame = std::fs::read(preview.capture().expect("a frame")).unwrap();
        let name = format!("titlebars-blur-{opacity}-{ignore}.png");
        std::fs::write(out_dir().join(name), &frame).unwrap();
        // The same colors run down behind both, so from left to right the
        // lowest row of the bar and the top one of the body, which is plain
        // there, should go from dark to light in the same way.
        let ((low, low_range), (top, range)) = (along(&frame, 238), along(&frame, 242));
        let worst = low.iter().zip(&top).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        eprintln!(
            "opacity {opacity}, ignore_opacity {ignore}: {:.1}% apart at most",
            worst * 100.0
        );
        // The bar goes on a little way under the window, to fill its round
        // corners, and is not to show through it there.
        let (above, below) = (pixel(&frame, (302, 250)), pixel(&frame, (302, 270)));
        let under = above.iter().zip(&below).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(under <= 2, "opacity {opacity}: the bar shows through: {above:?}, {below:?}");
        assert!(low_range > 20.0, "the bar shows the desktop: {low_range}");
        // How much of the blur the body shows is the terminal's to say as
        // well: too little, and there is nothing to compare. Otherwise a
        // level and a half of it is only rounding.
        if range < 15.0 {
            assert!(opacity > 0.6, "opacity {opacity}: the body shows no desktop");
            continue;
        }
        if worst > 0.05 + 1.5 / range {
            steps.push((opacity, ignore, worst));
        }
    }
    preview.stop();
    assert!(steps.is_empty(), "the bar's blur is not the window's: {steps:?}");
}
