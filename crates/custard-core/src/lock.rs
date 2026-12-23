//! The lock screen: hyprlock in hyprcustard's look.
//!
//! hyprlock draws what its config says: a background, rectangles with a
//! border and a soft shadow, text and one password field. That is enough
//! for the app's three styles, on a card in the middle of the screen:
//!
//! - neumorphic: a sheet in the background color, rounded, over one soft
//!   shadow to the bottom right, as the bar casts on the wallpaper, with a
//!   pressed-in field;
//! - neubrutalism: a lifted face in thick black ink over a hard shadow;
//! - acrylic: a see-through sheet with a lit rim over the blurred picture.
//!
//! What was found out by trying hyprlock 0.9.8 in a nested Hyprland:
//!
//! - Sizes are the screen's own pixels, whatever its scale, so a screen at
//!   scale 2 needs everything twice as large. One block can name a screen,
//!   but none can mean "every other screen": with screens at different
//!   scales each is named, and one plugged in later shows the picture
//!   alone until the file is written again. Its keyboard still unlocks.
//! - A shadow's strength is its `shadow_boost`; the alpha of its color does
//!   nothing. It is drawn under the whole shape, so a see-through one is
//!   darkened by it.
//! - A shadow has no offset, so one to the bottom right is cast by a second
//!   shape behind the card.
//! - A picture that is gone leaves the color, and the screen stays locked.
//! - With `--grace`, moving the pointer or pressing a key in that time
//!   unlocks; without it, neither does.
//!
//! hyprlock cannot show a video or ask which wallpaper is up, so the app
//! keeps a still of each screen's wallpaper ([`make_pictures`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use material_colors::color::Rgb;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::colors::hyprtoolkit::{num, pop, rgb, shade, Look};
use crate::colors::{scheme, wallpaper};
use crate::error::{Error, Result};
use crate::hypr_conf::{self, Conf, Owner};
use crate::paths;

/// What can be behind the card.
pub const BACKGROUNDS: &[&str] = &["wallpaper", "desktop", "color"];

/// The strongest blur.
pub const BLUR_MAX: u8 = 10;

/// The Lock page's choices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LockSettings {
    /// What is behind the card: the `wallpaper`, the `desktop` as it was
    /// when it locked, or the theme's background `color`.
    pub background: String,
    /// How much it is blurred, 0 (not at all) to [`BLUR_MAX`].
    pub blur: u8,
    /// Show the time.
    pub clock: bool,
    /// The time in 24 hours rather than 12.
    pub clock_24: bool,
    /// Show the date.
    pub date: bool,
    /// Show whose session it is.
    pub name: bool,
    /// Unlock with a fingerprint too, through fprintd.
    pub fingerprint: bool,
}

impl Default for LockSettings {
    fn default() -> Self {
        LockSettings {
            background: BACKGROUNDS[0].into(),
            blur: 4,
            clock: true,
            clock_24: false,
            date: true,
            name: false,
            fingerprint: false,
        }
    }
}

impl LockSettings {
    /// The same, with anything out of range brought back in.
    pub fn sanitized(mut self) -> Self {
        if !BACKGROUNDS.contains(&self.background.as_str()) {
            self.background = BACKGROUNDS[0].into();
        }
        self.blur = self.blur.min(BLUR_MAX);
        self
    }
}

/// hyprlock's config.
pub fn conf() -> Conf {
    Conf::of("hyprlock")
}

// ---------------------------------------------------------------------------
// The colors
// ---------------------------------------------------------------------------

/// A color and how opaque it is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ink(Rgb, f64);

impl Ink {
    fn alpha(self) -> u8 {
        (self.1.clamp(0.0, 1.0) * 255.0).round() as u8
    }

    /// hyprlang's spelling.
    fn conf(self) -> String {
        let Ink(c, _) = self;
        format!("rgba({:02x}{:02x}{:02x}{:02x})", c.red, c.green, c.blue, self.alpha())
    }

    /// QML's: `#aarrggbb`.
    fn qml(self) -> String {
        let Ink(c, _) = self;
        format!("#{:02x}{:02x}{:02x}{:02x}", self.alpha(), c.red, c.green, c.blue)
    }
}

/// How the card is drawn: what the config and the page's sketch share.
#[derive(Debug, Clone, PartialEq)]
struct Paint {
    /// Behind everything, where there is no picture.
    ground: Ink,
    face: Ink,
    border: Option<(i64, Ink)>,
    radius: i64,
    /// The shadow: its color, how far it is moved right and down, and
    /// whether it is soft.
    shadow: (Ink, i64, bool),
    text: Ink,
    dim: Ink,
    field: Ink,
    field_border: (i64, Ink),
    field_radius: i64,
    /// The field's outline while the password is checked, after a wrong
    /// one, and with caps lock on.
    check: Ink,
    fail: Ink,
    caps: Ink,
}

const BLACK: Rgb = Rgb { red: 0, green: 0, blue: 0 };
const WHITE: Rgb = Rgb { red: 255, green: 255, blue: 255 };

/// The app's corner rounding, as `Theme.qml` has it for cards and for small
/// shapes; the lock screen's card is larger, and rounder with it.
const RADIUS: (i64, i64) = (16, 10);

fn paint(look: &Look) -> Paint {
    let c = &look.colors;
    let dark = look.dark;
    let bg = rgb(&c.bg);
    let solid = |hex: &str| Ink(rgb(hex), 1.0);
    let base = Paint {
        ground: Ink(shade(bg, num("neu", "well_shade", dark)), 1.0),
        face: Ink(bg, 1.0),
        border: None,
        radius: RADIUS.0,
        shadow: (Ink(BLACK, num("neu", "float_alpha", dark)), 6, true),
        text: solid(&c.fg),
        dim: solid(&c.fg_dim),
        field: Ink(shade(bg, num("neu", "well_shade", dark)), 1.0),
        field_border: (2, solid(&c.bg)),
        field_radius: RADIUS.1,
        check: solid(&c.accent),
        fail: solid(&c.error),
        caps: solid(&c.warn),
    };
    match look.style.as_str() {
        "neubrutalism" => {
            let width = num("brutal", "ink_width", dark).round() as i64;
            let radius = num("brutal", "radius", dark).round() as i64;
            let ink = Ink(shade(bg, num("brutal", "ink_shade", dark)), 1.0);
            let offset = num("brutal", "shadow_large", dark).round() as i64;
            let loud =
                |hex: &str| Ink(pop(rgb(hex), num("brutal", "pop_fill_luminance", dark)), 1.0);
            Paint {
                face: Ink(shade(bg, num("brutal", "face_shade", dark)), 1.0),
                border: Some((width, ink)),
                radius,
                shadow: (ink, offset, false),
                // The style keeps its text at full strength.
                dim: base.text,
                field: Ink(bg, 1.0),
                field_border: (width, ink),
                field_radius: radius,
                check: loud(&c.accent),
                fail: loud(&c.error),
                caps: loud(&c.warn),
                ..base
            }
        }
        "acrylic" => {
            let tint = look.frost.clamp(0.3, 0.95);
            let well = (tint + num("acrylic", "well_extra", dark)).min(1.0);
            let rim = Ink(WHITE, num("acrylic", "rim_alpha", dark));
            Paint {
                face: Ink(shade(bg, num("acrylic", "face_shade", dark)), tint),
                border: Some((1, rim)),
                // hyprlock draws a shadow under the whole shape, where it
                // grays a see-through one: a third as strong as the app's.
                shadow: (Ink(BLACK, num("acrylic", "drop_alpha", dark) * 0.35), 0, true),
                field: Ink(shade(bg, num("acrylic", "well_shade", dark)), well),
                field_border: (1, rim),
                ..base
            }
        }
        _ => {
            // The well's shading, as one line around it.
            let edge = shade(bg, num("neu", "inner_dark_shade", dark));
            let edge = scheme::mix(edge, base.field.0, 0.25);
            Paint { field_border: (2, Ink(edge, 1.0)), ..base }
        }
    }
}

// ---------------------------------------------------------------------------
// What is on the card, and where
// ---------------------------------------------------------------------------

/// The card's width, and the room inside its edge.
const WIDTH: i64 = 380;
const PAD: i64 = 30;
/// The password field's height.
const FIELD: i64 = 46;

/// A line of text on the card, or the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Clock,
    Date,
    Name,
    Field,
    Layout,
}

impl Row {
    /// Font size in points, and the height its line takes.
    fn size(self) -> (i64, i64) {
        match self {
            Row::Clock => (54, 84),
            Row::Date => (13, 22),
            Row::Name => (14, 24),
            Row::Field => (12, FIELD),
            Row::Layout => (10, 18),
        }
    }
}

/// The card's rows with the top of each from the card's top, and the card's
/// height.
fn rows(settings: &LockSettings, layouts: bool) -> (Vec<(Row, i64)>, i64) {
    let shown = [
        (Row::Clock, settings.clock, 0),
        (Row::Date, settings.date, 0),
        (Row::Name, settings.name, 14),
        (Row::Field, true, if settings.name { 10 } else { 22 }),
        (Row::Layout, layouts, 10),
    ];
    let mut out = Vec::new();
    let mut y = PAD;
    for (row, _, gap) in shown.into_iter().filter(|(_, on, _)| *on) {
        // The room above a row is between it and another, not the edge.
        y += if out.is_empty() { 0 } else { gap };
        out.push((row, y));
        y += row.size().1;
    }
    (out, y + PAD)
}

// ---------------------------------------------------------------------------
// The config
// ---------------------------------------------------------------------------

/// One screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// Its connector: `DP-1`.
    pub name: String,
    /// How many of its pixels make a logical one.
    pub scale: f64,
}

/// What the config depends on besides the choices and the look.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Facts {
    /// The screens that are on.
    pub screens: Vec<Screen>,
    /// Stills of the wallpapers: one for every screen, under `None`, and
    /// one for each screen whose wallpaper is another.
    pub pictures: Vec<(Option<String>, PathBuf)>,
    /// Whether there is more than one keyboard layout to type in.
    pub layouts: bool,
}

impl Facts {
    /// Ask Hyprland, and see which pictures there are.
    pub fn read() -> Facts {
        let pictures = pictures();
        if cfg!(test) {
            return Facts { pictures, ..Default::default() };
        }
        let screens = crate::hyprctl::monitors()
            .unwrap_or_default()
            .into_iter()
            .map(|m| Screen { name: m.name, scale: m.scale })
            .collect();
        let layouts = crate::hyprctl::run_args(&["getoption", "input:kb_layout", "-j"])
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v["str"].as_str().map(|s| s.contains(',')))
            .unwrap_or(false);
        Facts { screens, pictures, layouts }
    }
}

/// One `name { … }` of the config, for one screen or, with an empty
/// `monitor`, for all.
fn block(out: &mut String, name: &str, monitor: &str, keys: &[(&str, String)]) {
    out.push_str(&format!("\n{name} {{\n    monitor ={}{monitor}\n", blank(monitor)));
    for (k, v) in keys {
        out.push_str(&format!("    {k} = {v}\n"));
    }
    out.push_str("}\n");
}

fn blank(monitor: &str) -> &'static str {
    if monitor.is_empty() {
        ""
    } else {
        " "
    }
}

/// hyprlock's blur for a strength: how many passes, and how wide each is.
/// A pass doubles how far one before it reaches.
fn blur(strength: u8) -> (u32, u32) {
    let s = u32::from(strength.min(BLUR_MAX));
    let passes = match s {
        0 => return (0, 1),
        1..=3 => 1,
        4..=7 => 2,
        _ => 3,
    };
    (passes, (3 * s).div_ceil(1 << (passes - 1)))
}

/// The app's hyprlock config.
pub fn render(look: &Look, settings: &LockSettings, facts: &Facts) -> String {
    let p = paint(look);
    let mut out = format!(
        "# hyprlock in hyprcustard's look: the colors of {}, in the {} style.\n\
         # Rewritten when the look, the wallpaper or a choice on the Lock and idle page\n\
         # changes, so change it there. Settings of your own go in hyprlock.conf, below\n\
         # the line that loads this file.\n\
         \n\
         general {{\n    hide_cursor = true\n    ignore_empty_input = true\n}}\n",
        look.name.replace('\n', " "),
        look.style
    );
    if settings.fingerprint {
        out.push_str("\nauth {\n    fingerprint {\n        enabled = true\n    }\n}\n");
    }

    // The picture every screen has, then the ones of their own over it.
    let (passes, size) = blur(settings.blur);
    let ground = |picture: Option<String>, z: i32| {
        let mut keys = vec![("color", p.ground.conf())];
        if let Some(path) = picture {
            keys.splice(0..0, [("path", path)]);
            keys.extend([
                ("blur_passes", passes.to_string()),
                ("blur_size", size.to_string()),
                // hyprlock dims a blurred picture a good deal by itself.
                ("brightness", "0.9".into()),
                ("contrast", "1.0".into()),
            ]);
        }
        keys.push(("zindex", z.to_string()));
        keys
    };
    match settings.background.as_str() {
        "desktop" => block(&mut out, "background", "", &ground(Some("screenshot".into()), -2)),
        "color" => block(&mut out, "background", "", &ground(None, -2)),
        _ => {
            let file = |p: &Path| hypr_conf::value(&p.to_string_lossy());
            let all = facts.pictures.iter().find(|(m, _)| m.is_none()).map(|(_, p)| file(p));
            block(&mut out, "background", "", &ground(all, -2));
            for (monitor, path) in &facts.pictures {
                if let Some(m) = monitor {
                    block(&mut out, "background", m, &ground(Some(file(path)), -1));
                }
            }
        }
    }

    // One card for all where they share a scale, else one for each.
    let first = facts.screens.first().map_or(1.0, |s| s.scale);
    if facts.screens.iter().all(|s| (s.scale - first).abs() < 0.001) {
        card(&mut out, "", first, look, &p, settings, facts.layouts);
    } else {
        for s in &facts.screens {
            card(&mut out, &s.name, s.scale, look, &p, settings, facts.layouts);
        }
    }
    out
}

/// The card on one screen, or on all of them.
fn card(
    out: &mut String,
    monitor: &str,
    scale: f64,
    look: &Look,
    p: &Paint,
    settings: &LockSettings,
    layouts: bool,
) {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let px = |v: i64| (v as f64 * scale).round() as i64;
    let (rows, height) = rows(settings, layouts);
    let centered = |keys: Vec<(&'static str, String)>, x: i64, y: i64| {
        let mut keys = keys;
        keys.extend([
            ("position", format!("{}, {}", px(x), px(y))),
            ("halign", "center".into()),
            ("valign", "center".into()),
        ]);
        keys
    };
    let sized = |w: i64, h: i64| format!("{}, {}", px(w), px(h));
    // hyprlock ignores how see-through a shadow's color is: how strong it
    // is goes by the boost.
    let soft = |ink: Ink, full: f64| {
        [
            ("shadow_passes", "3".to_string()),
            ("shadow_size", px(8).max(1).to_string()),
            ("shadow_color", Ink(ink.0, 1.0).conf()),
            ("shadow_boost", format!("{:.2}", ink.1 * full)),
        ]
    };

    // The shadow's own shape, when it is not straight behind the card.
    let (shadow, moved, is_soft) = p.shadow;
    if moved != 0 {
        // A soft one is drawn smaller, so that only its blur shows past the
        // card, and more of it to one side.
        let inset = if is_soft { moved * 2 } else { 0 };
        let color = if is_soft { Ink(shadow.0, shadow.1 * 0.3) } else { shadow };
        let mut keys = vec![
            ("size", sized(WIDTH - inset, height - inset)),
            ("color", color.conf()),
            ("rounding", px(p.radius).to_string()),
        ];
        if is_soft {
            keys.extend(soft(shadow, 2.0));
        }
        block(out, "shape", monitor, &centered(keys, moved, -moved));
    }
    let mut keys = vec![
        ("size", sized(WIDTH, height)),
        ("color", p.face.conf()),
        ("rounding", px(p.radius).to_string()),
    ];
    if let Some((width, ink)) = p.border {
        keys.push(("border_size", px(width).max(1).to_string()));
        keys.push(("border_color", ink.conf()));
    }
    if moved == 0 {
        keys.extend(soft(shadow, 1.0));
    }
    block(out, "shape", monitor, &centered(keys, 0, 0));

    let font = look.font.clone().filter(|f| !f.trim().is_empty()).unwrap_or_else(|| "Sans".into());
    let font = hypr_conf::value(&font);
    for (row, top) in rows {
        let (points, tall) = row.size();
        // hyprlock counts up from the middle.
        let y = height / 2 - (top + tall / 2);
        if row == Row::Field {
            let dim = scheme::hex(p.dim.0).replace('#', "##");
            let hint = if settings.fingerprint { "Password or fingerprint" } else { "Password" };
            let keys = vec![
                ("size", sized(WIDTH - 2 * PAD, tall)),
                ("outline_thickness", px(p.field_border.0).max(1).to_string()),
                ("inner_color", p.field.conf()),
                ("outer_color", p.field_border.1.conf()),
                ("check_color", p.check.conf()),
                ("fail_color", p.fail.conf()),
                ("capslock_color", p.caps.conf()),
                ("font_color", p.text.conf()),
                ("font_family", font.clone()),
                ("rounding", px(p.field_radius).to_string()),
                ("dots_size", "0.25".into()),
                ("dots_spacing", "0.3".into()),
                ("fade_on_empty", "false".into()),
                ("placeholder_text", format!("<span foreground=\"{dim}\">{hint}</span>")),
                // PAM's own words: after a few wrong ones they say for how
                // long the account is closed.
                ("fail_text", "$PAMFAIL$FPRINTFAIL".into()),
            ];
            block(out, "input-field", monitor, &centered(keys, 0, y));
            continue;
        }
        let (text, color) = match row {
            Row::Clock if settings.clock_24 => ("$TIME", p.text),
            // Without hyprlock's leading zero, and without AM and PM, which
            // would not fit beside it at this size.
            Row::Clock => ("cmd[update:2000] date +%-I:%M", p.text),
            Row::Date => ("cmd[update:10000] date +\"%A, %B %-d\"", p.dim),
            Row::Name => ("$USER", p.text),
            _ => ("$LAYOUT", p.dim),
        };
        let mut keys = vec![
            ("text", text.to_string()),
            ("font_size", px(points).to_string()),
            ("font_family", font.clone()),
            ("color", color.conf()),
        ];
        if row == Row::Layout {
            keys.push(("onclick", "hyprctl switchxkblayout all next".into()));
        }
        block(out, "label", monitor, &centered(keys, 0, y));
    }
}

/// What the page needs to draw the card itself.
pub fn sketch(look: &Look, settings: &LockSettings, layouts: bool) -> serde_json::Value {
    let p = paint(look);
    let (rows, height) = rows(settings, layouts);
    let (shadow, moved, soft) = p.shadow;
    json!({
        "width": WIDTH,
        "height": height,
        "pad": PAD,
        "ground": p.ground.qml(),
        "face": p.face.qml(),
        "border": p.border.map_or(0, |(w, _)| w),
        "borderColor": p.border.map_or("transparent".into(), |(_, c)| c.qml()),
        "radius": p.radius,
        "shadow": shadow.qml(),
        "shadowMoved": moved,
        "shadowSoft": soft,
        "text": p.text.qml(),
        "dim": p.dim.qml(),
        "field": p.field.qml(),
        "fieldBorder": p.field_border.0,
        "fieldBorderColor": p.field_border.1.qml(),
        "fieldRadius": p.field_radius,
        "font": look.font.clone().unwrap_or_default(),
        "rows": rows.iter().map(|(row, top)| json!({
            "is": match row {
                Row::Clock => "clock",
                Row::Date => "date",
                Row::Name => "name",
                Row::Field => "field",
                Row::Layout => "layout",
            },
            "top": top,
            "points": row.size().0,
            "height": row.size().1,
        })).collect::<Vec<_>>(),
    })
}

// ---------------------------------------------------------------------------
// The pictures
// ---------------------------------------------------------------------------

/// Where the stills are kept. Not the cache: a lock screen should not lose
/// its picture to a cleanup.
pub fn picture_dir() -> PathBuf {
    if cfg!(test) {
        return paths::app_config_dir().join("lock");
    }
    paths::data_home().join("hyprcustard").join("lock")
}

/// The file every screen without one of its own shows.
const ALL: &str = "all";

/// The stills made, by [`make_pictures`].
fn pictures() -> Vec<(Option<String>, PathBuf)> {
    let dir = picture_dir();
    sources(&dir)
        .into_keys()
        .map(|name| (Some(name.clone()).filter(|n| n != ALL), dir.join(format!("{name}.jpg"))))
        .filter(|(_, p)| p.is_file())
        .collect()
}

/// The still every screen falls back to, for the page, and when it was
/// made: the file keeps its name when the picture changes.
pub fn picture() -> Option<(String, i64)> {
    use std::os::unix::fs::MetadataExt;
    let all = picture_dir().join(format!("{ALL}.jpg"));
    let made = all.metadata().ok()?.mtime();
    Some((all.to_string_lossy().into_owned(), made))
}

/// What each still was made from, so one is not made twice.
fn sources(dir: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(dir.join("sources.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// A wallpaper, by its file and when that last changed.
fn mark(file: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(file).ok()?;
    Some(format!("{}|{}|{}", file.display(), m.len(), m.mtime()))
}

/// Which file each still comes from: the one for `main` (or the first
/// screen with a wallpaper) for every screen, and one for each screen that
/// shows another.
fn wanted(found: &wallpaper::Found, main: &str) -> BTreeMap<String, PathBuf> {
    let mut out = BTreeMap::new();
    let Some(all) = found.for_monitor(main).and_then(|w| w.file()) else { return out };
    out.insert(ALL.to_string(), all.to_path_buf());
    for m in &found.monitors {
        let own = found.wallpapers.iter().find(|w| w.monitor.as_deref() == Some(m));
        match own.and_then(|w| w.file()) {
            // A name is a file's here; a connector has no slash in it.
            Some(f) if f != all && !m.contains('/') => {
                out.insert(m.clone(), f.to_path_buf());
            }
            _ => {}
        }
    }
    out
}

/// Keep a still of the wallpaper on each screen now: of a video, from two
/// seconds in. `main` is the screen whose wallpaper the rest fall back to,
/// or empty. Runs ffmpeg where a wallpaper changed since the last time, so
/// not on the window's thread. With no wallpaper to be found, the stills
/// there are stay. Returns whether anything changed.
pub fn make_pictures(main: &str) -> Result<bool> {
    // The page and a change of wallpaper can ask at the same time.
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock();
    make_from(&wanted(&wallpaper::detect(), main), &picture_dir())
}

fn make_from(wanted: &BTreeMap<String, PathBuf>, dir: &Path) -> Result<bool> {
    if wanted.is_empty() {
        return Ok(false);
    }
    let before = sources(dir);
    let mut now = BTreeMap::new();
    let mut failed = None;
    for (name, file) in wanted {
        let out = dir.join(format!("{name}.jpg"));
        // A wallpaper whose file is gone, or on a drive not mounted, keeps
        // the still it had.
        let Some(mark) = mark(file) else {
            if let Some(old) = before.get(name) {
                now.insert(name.clone(), old.clone());
            }
            continue;
        };
        if before.get(name) == Some(&mark) && out.is_file() {
            now.insert(name.clone(), mark);
            continue;
        }
        match still(file, &out) {
            Ok(()) => {
                now.insert(name.clone(), mark);
            }
            // The old still is better than none.
            Err(e) => {
                if let Some(old) = before.get(name) {
                    now.insert(name.clone(), old.clone());
                }
                failed = Some(e);
            }
        }
    }
    let changed = now != before;
    if changed {
        paths::write_atomic(&dir.join("sources.json"), &serde_json::to_string_pretty(&now)?)?;
        for name in before.keys().filter(|n| !now.contains_key(*n)) {
            let _ = std::fs::remove_file(dir.join(format!("{name}.jpg")));
        }
    }
    match failed {
        Some(e) => Err(e),
        None => Ok(changed),
    }
}

/// One frame of `file` as a JPEG, no wider than a 4K screen.
fn still(file: &Path, out: &Path) -> Result<()> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    let part = out.with_extension("part.jpg");
    let attempt = |seek: &[&str]| {
        Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y"])
            .args(seek)
            .arg("-i")
            .arg(file)
            .args(["-vf", "scale='min(3840,iw)':-2", "-frames:v", "1", "-q:v", "2"])
            .args(["-f", "image2"])
            .arg(&part)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
            && part.metadata().is_ok_and(|m| m.len() > 0)
    };
    let video = crate::walls::library::video(file);
    if !((video && attempt(&["-ss", "2"])) || attempt(&[])) {
        let _ = std::fs::remove_file(&part);
        return Err(Error::other(format!(
            "ffmpeg could not make a still of {} for the lock screen",
            paths::contract(file)
        )));
    }
    std::fs::rename(&part, out).map_err(|e| Error::io(out, e))
}

// ---------------------------------------------------------------------------
// Keeping it in step
// ---------------------------------------------------------------------------

/// Write the config again when hyprlock uses it. `pictures` makes the
/// stills first, where the background is the wallpaper.
pub fn refresh(look: &Look, settings: &LockSettings, main: &str, pictures: bool) -> Result<()> {
    let conf = conf();
    if conf.owner() != Owner::Ours {
        return Ok(());
    }
    // A still that could not be made leaves the rest to be written.
    let made = if pictures && settings.background == "wallpaper" {
        make_pictures(main).map(|_| ())
    } else {
        Ok(())
    };
    conf.write(&render(look, settings, &Facts::read()))?;
    made
}

/// [`refresh`] with the stills, on a thread. Where several are asked for at
/// once only the last one runs, so an older look is never written over a
/// newer one.
pub fn refresh_later(look: Look, settings: LockSettings, main: String) {
    static ASKED: AtomicU64 = AtomicU64::new(0);
    static TURN: Mutex<()> = Mutex::new(());
    if cfg!(test) || conf().owner() != Owner::Ours {
        return;
    }
    let mine = ASKED.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        let _turn = TURN.lock();
        if ASKED.load(Ordering::SeqCst) == mine {
            let _ = refresh(&look, &settings, &main, true);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::STYLES;

    fn look(style: &str) -> Look {
        let mut l = Look::plain(&crate::colors::named::builtins()[0].scheme());
        l.style = style.into();
        l
    }

    #[test]
    fn a_wallpaper_file_gone_keeps_its_still() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("DP-1.jpg"), "still").unwrap();
        std::fs::write(dir.path().join("sources.json"), r#"{ "DP-1": "/gone.png|1|1" }"#).unwrap();
        let wanted = BTreeMap::from([("DP-1".to_string(), PathBuf::from("/nowhere/gone.png"))]);
        assert!(!make_from(&wanted, dir.path()).unwrap(), "nothing changed");
        assert!(dir.path().join("DP-1.jpg").is_file());
    }

    fn screens(scales: &[f64]) -> Vec<Screen> {
        let name = |i: usize| format!("DP-{}", i + 1);
        scales.iter().enumerate().map(|(i, s)| Screen { name: name(i), scale: *s }).collect()
    }

    /// Every `name {` block's text.
    fn blocks<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
        text.split(&format!("\n{name} {{\n"))
            .skip(1)
            .map(|b| b.split("\n}").next().unwrap())
            .collect()
    }

    fn value<'a>(block: &'a str, key: &str) -> &'a str {
        block
            .lines()
            .find_map(|l| l.trim().strip_prefix(&format!("{key} =")))
            .unwrap_or_else(|| panic!("no {key} in\n{block}"))
            .trim()
    }

    #[test]
    fn every_style_has_a_card_and_a_field() {
        let s = LockSettings::default();
        for style in STYLES {
            let text = render(&look(style), &s, &Facts::default());
            assert_eq!(blocks(&text, "input-field").len(), 1, "{style}");
            assert_eq!(blocks(&text, "label").len(), 2, "{style}: the clock and the date");
            assert_eq!(text.matches('{').count(), text.matches('}').count(), "{style}");
            let shapes = blocks(&text, "shape");
            // Acrylic's shadow is straight behind it; the others' is moved.
            assert_eq!(shapes.len(), if *style == "acrylic" { 1 } else { 2 }, "{style}");
            let card = shapes.last().unwrap();
            assert_eq!(value(card, "position"), "0, 0");
            match *style {
                "neubrutalism" => {
                    assert_eq!(value(card, "rounding"), "0");
                    assert_eq!(value(card, "border_color"), "rgba(000000ff)");
                    assert!(!text.contains("shadow_passes"), "a hard shadow");
                }
                "acrylic" => assert!(!value(card, "color").ends_with("ff)"), "see-through"),
                _ => assert!(value(card, "color").ends_with("ff)")),
            }
        }
    }

    #[test]
    fn rows_follow_the_choices_and_stay_on_the_card() {
        let mut s = LockSettings { name: true, ..Default::default() };
        for layouts in [false, true] {
            let (r, height) = rows(&s, layouts);
            assert_eq!(r.len(), 4 + usize::from(layouts));
            // In order, apart, and inside the padding.
            for pair in r.windows(2) {
                assert!(pair[0].1 + pair[0].0.size().1 <= pair[1].1);
            }
            let (last, top) = *r.last().unwrap();
            assert_eq!(top + last.size().1 + PAD, height);
        }
        s = LockSettings { clock: false, date: false, ..Default::default() };
        let (r, height) = rows(&s, false);
        assert_eq!((r.as_slice(), height), (&[(Row::Field, PAD)][..], FIELD + 2 * PAD));
    }

    #[test]
    fn screens_at_one_scale_share_a_card_and_others_get_their_own() {
        let s = LockSettings::default();
        let at = |scales: &[f64]| {
            let facts = Facts { screens: screens(scales), ..Default::default() };
            render(&look("acrylic"), &s, &facts)
        };
        let one = at(&[2.0, 2.0]);
        let fields = blocks(&one, "input-field");
        assert_eq!(fields.len(), 1);
        assert_eq!(value(fields[0], "monitor"), "", "for every screen");
        assert_eq!(value(fields[0], "size"), "640, 92");
        let two = at(&[1.0, 1.5]);
        let fields = blocks(&two, "input-field");
        let on: Vec<_> = fields.iter().map(|f| (value(f, "monitor"), value(f, "size"))).collect();
        assert_eq!(on, [("DP-1", "320, 46"), ("DP-2", "480, 69")]);
        // Every screen has a background, whatever it is called.
        assert_eq!(value(blocks(&two, "background")[0], "monitor"), "");
    }

    #[test]
    fn the_background_is_what_was_asked_for() {
        let mut s = LockSettings::default();
        let facts = Facts {
            pictures: vec![
                (None, "/d/all.jpg".into()),
                (Some("DP-2".into()), "/d/#1/DP-2.jpg".into()),
            ],
            ..Default::default()
        };
        let of = |s: &LockSettings, f: &Facts| render(&look("neumorphic"), s, f);
        let text = of(&s, &facts);
        let b = blocks(&text, "background");
        assert_eq!(value(b[0], "path"), "/d/all.jpg");
        assert_eq!((value(b[1], "monitor"), value(b[1], "path")), ("DP-2", "/d/##1/DP-2.jpg"));
        // No picture yet: the color, not a broken path.
        let none = of(&s, &Facts::default());
        assert!(!none.contains("path ="), "{none}");
        s.background = "desktop".into();
        assert_eq!(value(blocks(&of(&s, &facts), "background")[0], "path"), "screenshot");
        s.background = "color".into();
        assert!(!of(&s, &facts).contains("path ="));
    }

    #[test]
    fn blur_grows_with_its_strength() {
        assert_eq!(blur(0).0, 0);
        let reach: Vec<u32> = (0..=BLUR_MAX).map(blur).map(|(p, s)| s << p).collect();
        assert!(reach.windows(2).skip(1).all(|w| w[0] <= w[1]), "{reach:?}");
        assert!((1..=BLUR_MAX).all(|s| blur(s).1 <= 11));
    }

    #[test]
    fn choices_out_of_range_come_back_in() {
        let s: LockSettings = toml::from_str("background = \"tv\"\nblur = 99\n").unwrap();
        let s = s.sanitized();
        assert_eq!((s.background.as_str(), s.blur), ("wallpaper", BLUR_MAX));
    }

    #[test]
    fn a_fingerprint_is_asked_for_only_when_wanted() {
        let mut s = LockSettings::default();
        let text = render(&look("acrylic"), &s, &Facts::default());
        assert!(!text.contains("fingerprint"));
        s.fingerprint = true;
        let text = render(&look("acrylic"), &s, &Facts::default());
        assert!(text.contains("fingerprint {\n        enabled = true"));
        assert!(text.contains("Password or fingerprint"));
    }

    #[test]
    fn each_screen_with_another_wallpaper_gets_its_own_still() {
        let dir = tempfile::tempdir().unwrap();
        let file = |n: &str| {
            let p = dir.path().join(n);
            std::fs::write(&p, n).unwrap();
            p
        };
        let (a, b) = (file("a.png"), file("b.png"));
        let on = |m: Option<&str>, p: &Path| wallpaper::Wallpaper {
            program: "swaybg".into(),
            monitor: m.map(String::from),
            path: p.into(),
            showing: None,
        };
        let found = |wallpapers| wallpaper::Found {
            wallpapers,
            monitors: vec!["DP-1".into(), "DP-2".into()],
            ..Default::default()
        };
        let names = |w: &BTreeMap<String, PathBuf>| w.keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(&wanted(&found(vec![on(None, &a)]), "")), ["all"]);
        let two = found(vec![on(Some("DP-1"), &a), on(Some("DP-2"), &b)]);
        assert_eq!(names(&wanted(&two, "")), ["DP-2", "all"]);
        assert_eq!(wanted(&two, "DP-2")["all"], b);
        assert!(wanted(&found(vec![]), "").is_empty());
    }

    #[test]
    fn stills_are_made_once_and_again_after_a_change() {
        if paths::which("ffmpeg").is_none() {
            eprintln!("ffmpeg is not installed; skipped");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let draw = |name: &str, color: &str| {
            let p = dir.path().join(name);
            let ok = Command::new("ffmpeg")
                .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
                .arg(format!("color=c={color}:s=64x36"))
                .args(["-frames:v", "1"])
                .arg(&p)
                .status()
                .unwrap();
            assert!(ok.success());
            p
        };
        let (a, b) = (draw("a.png", "red"), draw("b.png", "blue"));
        let out = dir.path().join("lock");
        let mut want: BTreeMap<String, PathBuf> =
            [("all".to_string(), a), ("DP-2".to_string(), b.clone())].into();
        assert!(make_from(&want, &out).unwrap());
        assert!(out.join("all.jpg").is_file() && out.join("DP-2.jpg").is_file());
        assert!(!make_from(&want, &out).unwrap(), "nothing changed");
        // The same wallpaper everywhere: the other still goes.
        want = [("all".to_string(), b)].into();
        assert!(make_from(&want, &out).unwrap());
        assert!(!out.join("DP-2.jpg").exists());
        // Not a picture at all: said, and the old still kept.
        let broken = dir.path().join("broken.png");
        std::fs::write(&broken, "no").unwrap();
        assert!(make_from(&[("all".to_string(), broken)].into(), &out).is_err());
        assert!(out.join("all.jpg").is_file());
        // Nothing found leaves them too.
        assert!(!make_from(&BTreeMap::new(), &out).unwrap());
        assert!(out.join("all.jpg").is_file());
    }
}
