//! The Displays page's engine: the screens Hyprland drives, how they are
//! arranged, and the block of `hl.monitor` lines that keeps it.
//!
//! What was checked against Hyprland 0.57.2, and what the block rests on:
//!
//! - A second `hl.monitor` for the same `output` adds its fields to the
//!   first's, so the block at the end of the config wins over the user's own
//!   line and leaves what it does not name as they set it.
//! - A line for one screen takes **nothing** from the catch-all
//!   (`output = ""`). What the catch-all gives a screen — a hand-made
//!   modeline, 10-bit color — has to be written again in the screen's own
//!   line, or it is lost.
//! - A scale that does not divide the mode into whole pixels is swapped for
//!   another without a word, so only scales that do are offered.
//! - `hyprctl reload config-only` arranges the screens as the config has them
//!   again, which is how a change that is not kept goes back.

use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::block::{self, Markers};
use crate::error::{Error, Result};
use crate::look::lua_number;
use crate::model::lua_quote;

/// The block the arrangement is kept in.
pub const MARKERS: Markers = Markers {
    begin: "-- >>> HyprCustard displays (managed by hyprcustard) >>>",
    end: "-- <<< HyprCustard displays (managed by hyprcustard) <<<",
    name: "HyprCustard displays",
};

/// Where Hyprland says a screen is that was never on.
const NOWHERE: (i64, i64) = (-1, -1);

/// The fields of an `hl.monitor` line the page sets. Any other, such as
/// `cm` or `reserved`, is carried along as it was.
const FIELDS: [&str; 9] =
    ["output", "mode", "position", "scale", "transform", "vrr", "bitdepth", "mirror", "disabled"];

// ---------------------------------------------------------------------------
// What is connected
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Raw {
    id: i64,
    name: String,
    description: String,
    make: String,
    model: String,
    width: i64,
    height: i64,
    physical_width: i64,
    physical_height: i64,
    refresh_rate: f64,
    x: i64,
    y: i64,
    scale: f64,
    transform: i64,
    disabled: bool,
    mirror_of: String,
    current_format: String,
    available_modes: Vec<String>,
    color_management_preset: String,
    sdr_brightness: Option<f64>,
    sdr_saturation: Option<f64>,
    hardware_details: RawHardware,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RawHardware {
    vrr_capable: Option<bool>,
}

/// A resolution and refresh rate.
#[derive(Debug, Clone, PartialEq)]
pub struct Mode {
    /// Pixels across.
    pub width: i64,
    /// Pixels down.
    pub height: i64,
    /// Times a second.
    pub rate: f64,
}

impl Mode {
    /// `2560x1080@99.94Hz`, as Hyprland lists it.
    fn parse(text: &str) -> Option<Mode> {
        let (size, rate) = text.trim().trim_end_matches("Hz").split_once('@')?;
        let (w, h) = size.split_once('x')?;
        let mode = Mode {
            width: w.parse().ok()?,
            height: h.parse().ok()?,
            rate: rate.parse().ok().filter(|r: &f64| r.is_finite() && *r > 0.0)?,
        };
        (mode.width > 0 && mode.height > 0).then_some(mode)
    }

    /// A hand-made `modeline <MHz> <4 across> <4 down> ...`, as a mode.
    fn of_modeline(text: &str) -> Option<Mode> {
        let mut words = text.split_whitespace();
        if !words.next()?.eq_ignore_ascii_case("modeline") {
            return None;
        }
        let n: Vec<f64> = words.map_while(|w| w.parse().ok()).collect();
        let [clock, width, _, _, across, height, _, _, down, ..] = n[..] else { return None };
        let dots = across * down;
        (dots > 0.0).then_some(Mode {
            width: width as i64,
            height: height as i64,
            rate: clock * 1_000_000.0 / dots,
        })
    }

    /// As `hl.monitor` takes it.
    fn text(&self) -> String {
        format!("{}x{}@{}", self.width, self.height, lua_number(round(self.rate, 2)))
    }

    /// The same resolution, at the same rate give or take rounding.
    fn same_as(&self, other: &Mode) -> bool {
        self.width == other.width
            && self.height == other.height
            && (self.rate - other.rate).abs() < 0.02
    }
}

/// How one screen is set up, now or as staged on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    /// Whether it is used at all.
    pub on: bool,
    /// The screen whose picture it repeats; empty when it has its own.
    pub mirror: String,
    /// Its resolution and refresh rate.
    pub mode: Mode,
    /// The mode as it is written, when that is not plain `WxH@rate`: the
    /// user's own modeline.
    pub own_mode: Option<String>,
    /// Where its left edge is.
    pub x: i64,
    /// Where its top edge is.
    pub y: i64,
    /// How many of its pixels make one.
    pub scale: f64,
    /// Hyprland's number for how it is turned and flipped, 0 to 7.
    pub transform: i64,
    /// Adaptive sync, for this screen alone; `None` follows the Behavior
    /// page's.
    pub vrr: Option<i64>,
    /// Whether it gets 10 bits a color instead of 8.
    pub ten_bit: bool,
}

impl Setup {
    /// Whether it has a place of its own in the arrangement.
    pub fn placed(&self) -> bool {
        self.on && self.mirror.is_empty()
    }

    /// Whether the desktop would be the same either way: two that are off
    /// are, whatever else is set on them.
    pub fn same_as(&self, other: &Setup) -> bool {
        (!self.on && !other.on) || self == other
    }

    /// How large the desktop on it is: turned, and scaled.
    pub fn size(&self) -> (i64, i64) {
        let (w, h) = if self.transform % 2 == 1 {
            (self.mode.height, self.mode.width)
        } else {
            (self.mode.width, self.mode.height)
        };
        let scaled = |v: i64| ((v as f64 / self.scale.max(0.1)).round() as i64).max(1);
        (scaled(w), scaled(h))
    }

    /// Its place, for the arrangement.
    pub fn rect(&self, name: &str) -> Rect {
        let (w, h) = self.size();
        Rect { name: name.to_string(), x: self.x, y: self.y, w, h }
    }
}

/// A screen that is connected.
#[derive(Debug, Clone, PartialEq)]
pub struct Display {
    /// The connector: `DP-2`.
    pub name: String,
    /// Maker, model and serial number, as `desc:` in a config matches them.
    pub description: String,
    /// What to call it: the model, else the connector.
    pub label: String,
    /// Inches from corner to corner, when it says.
    pub inches: Option<f64>,
    /// Every mode it offers; the first is the one it prefers.
    pub modes: Vec<Mode>,
    /// Whether it can do adaptive sync; `None` when Hyprland does not say.
    pub vrr_capable: Option<bool>,
    /// How it is set up now.
    pub now: Setup,
    /// What is set on it now beyond what the page sets, for a config that
    /// cannot be read.
    live_extra: Map<String, Value>,
}

/// The screens in `hyprctl monitors all -j`.
pub fn parse(text: &str) -> Result<Vec<Display>> {
    let raw: Vec<Raw> = serde_json::from_str(text)
        .map_err(|e| Error::Hyprctl(format!("could not read the screens: {e}")))?;
    let by_id = |id: &str| {
        raw.iter().find(|r| r.id.to_string() == id || r.name == id).map(|r| r.name.clone())
    };
    let mut out: Vec<Display> = raw
        .iter()
        .map(|r| {
            let mut modes: Vec<Mode> = Vec::new();
            for m in r.available_modes.iter().filter_map(|m| Mode::parse(m)) {
                if !modes.iter().any(|have| have.same_as(&m)) {
                    modes.push(m);
                }
            }
            let mut mode = Mode { width: r.width, height: r.height, rate: r.refresh_rate };
            if mode.width <= 0 || mode.height <= 0 {
                // One that is off has no mode until it is on.
                mode = modes.first().cloned().unwrap_or(Mode {
                    width: 1920,
                    height: 1080,
                    rate: 60.0,
                });
            } else if let Some(listed) = modes.iter().find(|m| m.same_as(&mode)) {
                mode = listed.clone();
            }
            let mut live_extra = Map::new();
            if !matches!(r.color_management_preset.as_str(), "" | "srgb") {
                live_extra.insert("cm".into(), json!(r.color_management_preset));
            }
            for (key, v) in
                [("sdrbrightness", r.sdr_brightness), ("sdrsaturation", r.sdr_saturation)]
            {
                if let Some(v) = v.filter(|v| (v - 1.0).abs() > 0.001) {
                    live_extra.insert(key.into(), json!(round(v, 3)));
                }
            }
            let (pw, ph) = (r.physical_width as f64, r.physical_height as f64);
            Display {
                name: r.name.clone(),
                description: r.description.clone(),
                label: label(r),
                inches: (pw > 0.0 && ph > 0.0).then(|| (pw * pw + ph * ph).sqrt() / 25.4),
                modes,
                vrr_capable: r.hardware_details.vrr_capable,
                now: Setup {
                    on: !r.disabled,
                    mirror: match r.mirror_of.as_str() {
                        "" | "none" => String::new(),
                        id => by_id(id).unwrap_or_default(),
                    },
                    mode,
                    own_mode: None,
                    x: r.x,
                    y: r.y,
                    scale: if r.scale > 0.0 { r.scale } else { 1.0 },
                    transform: r.transform.clamp(0, 7),
                    vrr: None,
                    ten_bit: r.current_format.contains("2101010"),
                },
                live_extra,
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn label(r: &Raw) -> String {
    // Some screens give a number for a model: the maker says more.
    let model = r.model.trim();
    let make = r.make.trim();
    if model.is_empty() || model.starts_with("0x") {
        if make.is_empty() {
            r.name.clone()
        } else {
            make.to_string()
        }
    } else {
        model.to_string()
    }
}

/// The screens connected now.
pub fn read() -> Result<Vec<Display>> {
    parse(&crate::hyprctl::run_args(&["monitors", "all", "-j"])?)
}

fn round(v: f64, places: i32) -> f64 {
    let p = 10f64.powi(places);
    (v * p).round() / p
}

// ---------------------------------------------------------------------------
// Scales
// ---------------------------------------------------------------------------

/// The scales worth offering for a mode: near each quarter step from 50% to
/// 400%, the closest one that divides it into whole pixels. Hyprland counts
/// scales in 120ths and swaps any other for one that does.
pub fn scales(width: i64, height: i64) -> Vec<f64> {
    let fits = |n: i64| (width * 120) % n == 0 && (height * 120) % n == 0;
    let mut out: Vec<i64> = Vec::new();
    for want in (60..=480).step_by(30) {
        // No further than halfway to the next step, and not smaller than a
        // desktop anyone could use.
        let near = (0..15).flat_map(|d| [want - d, want + d]).find(|n| *n >= 60 && fits(*n));
        if let Some(n) = near {
            let room = width * 120 / n >= 640 && height * 120 / n >= 360;
            if (n <= 120 || room) && !out.contains(&n) {
                out.push(n);
            }
        }
    }
    if !out.contains(&120) {
        out.push(120);
    }
    out.sort_unstable();
    out.into_iter().map(|n| n as f64 / 120.0).collect()
}

/// `scale` as a mode of this size takes it: itself when it divides it into
/// whole pixels, else the closest offered.
pub fn fitting_scale(width: i64, height: i64, scale: f64) -> f64 {
    let n = (scale * 120.0).round() as i64;
    if n > 0 && (width * 120) % n == 0 && (height * 120) % n == 0 {
        return n as f64 / 120.0;
    }
    scales(width, height)
        .into_iter()
        .min_by(|a, b| (a - scale).abs().total_cmp(&(b - scale).abs()))
        .unwrap_or(1.0)
}

// ---------------------------------------------------------------------------
// The arrangement
// ---------------------------------------------------------------------------

/// A screen's place in the arrangement, in the desktop's own pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rect {
    /// Whose it is.
    pub name: String,
    /// Left edge.
    pub x: i64,
    /// Top edge.
    pub y: i64,
    /// Width.
    pub w: i64,
    /// Height.
    pub h: i64,
}

impl Rect {
    fn at(&self, x: i64, y: i64) -> Rect {
        Rect { x, y, ..self.clone() }
    }

    fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }

    /// How much edge the two share, where the pointer can cross.
    fn shared(&self, o: &Rect) -> i64 {
        let along = |a: i64, al: i64, b: i64, bl: i64| (a + al).min(b + bl) - a.max(b);
        if self.x + self.w == o.x || o.x + o.w == self.x {
            along(self.y, self.h, o.y, o.h).max(0)
        } else if self.y + self.h == o.y || o.y + o.h == self.y {
            along(self.x, self.w, o.x, o.w).max(0)
        } else {
            0
        }
    }

    /// How far apart the two are; 0 when they touch or overlap.
    fn gap(&self, o: &Rect) -> f64 {
        let dx = (o.x - (self.x + self.w)).max(self.x - (o.x + o.w)).max(0) as f64;
        let dy = (o.y - (self.y + self.h)).max(self.y - (o.y + o.h)).max(0) as f64;
        dx.hypot(dy)
    }
}

/// Where a screen let go at `want` lands: the closest place beside another,
/// touching it and on top of none, so the pointer can always cross. Near
/// another's edge or middle, it lines up with it.
pub fn landing(others: &[Rect], want: &Rect) -> (i64, i64) {
    if others.is_empty() {
        return (want.x, want.y);
    }
    let mut best: Option<(f64, (i64, i64))> = None;
    for o in others {
        // Along a shared edge: where it was let go, as long as enough edge
        // is shared, or lined up with any of the others.
        let spots =
            |at: i64, len: i64, o_at: i64, o_len: i64, ends: &dyn Fn(&Rect) -> (i64, i64)| {
                let keep = (len.min(o_len) / 5).max(1);
                let (lo, hi) = (o_at - len + keep, o_at + o_len - keep);
                let mut out = vec![(at.clamp(lo, hi), false)];
                for r in others {
                    let (s, l) = ends(r);
                    out.extend(
                        [s, s + l - len, s + (l - len) / 2]
                            .into_iter()
                            .filter(|v| (lo..=hi).contains(v))
                            .map(|v| (v, true)),
                    );
                }
                out
            };
        let rows = spots(want.y, want.h, o.y, o.h, &|r| (r.y, r.h));
        let columns = spots(want.x, want.w, o.x, o.w, &|r| (r.x, r.w));
        let beside = [o.x - want.w, o.x + o.w]
            .into_iter()
            .flat_map(|x| rows.iter().map(move |(y, lined)| ((x, *y), *lined, false)));
        let stacked = [o.y - want.h, o.y + o.h]
            .into_iter()
            .flat_map(|y| columns.iter().map(move |(x, lined)| ((*x, y), *lined, true)));
        for ((x, y), lined, along_x) in beside.chain(stacked) {
            let spot = want.at(x, y);
            if others.iter().any(|r| r.overlaps(&spot)) {
                continue;
            }
            let (mut dx, mut dy) = ((x - want.x).abs() as f64, (y - want.y).abs() as f64);
            let mut bonus = 0.0;
            if lined {
                let free = if along_x { &mut dx } else { &mut dy };
                let near = if along_x { want.w.min(o.w) } else { want.h.min(o.h) } as f64 * 0.12;
                if *free <= near {
                    // The closer of two edges it could line up with.
                    bonus = 1.0 - *free / (near + 1.0);
                    *free = 0.0;
                }
            }
            let cost = dx.hypot(dy) - bonus;
            if best.is_none_or(|(c, _)| cost < c) {
                best = Some((cost, (x, y)));
            }
        }
    }
    best.map_or((want.x, want.y), |(_, at)| at)
}

/// Close what a change opened: every screen ends up touching another, none
/// over another, and `fixed` stays where it is. Ones that still touch stay
/// together.
pub fn settle(all: &mut [Rect], fixed: &str) {
    let Some(first) = all.iter().position(|r| r.name == fixed).or((!all.is_empty()).then_some(0))
    else {
        return;
    };
    let mut done = vec![first];
    loop {
        // Everything already in order beside what is placed.
        while let Some(i) = (0..all.len()).find(|i| {
            !done.contains(i)
                && done.iter().any(|d| all[*d].shared(&all[*i]) > 0)
                && !done.iter().any(|d| all[*d].overlaps(&all[*i]))
        }) {
            done.push(i);
        }
        let placed: Vec<Rect> = done.iter().map(|d| all[*d].clone()).collect();
        let away = |r: &Rect| placed.iter().map(|p| p.gap(r)).fold(f64::MAX, f64::min);
        let Some(next) = (0..all.len())
            .filter(|i| !done.contains(i))
            .min_by(|a, b| away(&all[*a]).total_cmp(&away(&all[*b])))
        else {
            return;
        };
        let (x, y) = landing(&placed, &all[next]);
        let (dx, dy) = (x - all[next].x, y - all[next].y);
        // The ones beside it come along, when there is room for them.
        let mut group = vec![next];
        while let Some(i) = (0..all.len()).find(|i| {
            !done.contains(i)
                && !group.contains(i)
                && group.iter().any(|g| all[*g].shared(&all[*i]) > 0)
        }) {
            group.push(i);
        }
        let room = group.iter().all(|g| {
            let r = all[*g].at(all[*g].x + dx, all[*g].y + dy);
            !placed.iter().any(|p| p.overlaps(&r))
        });
        for g in if room { group } else { vec![next] } {
            all[g].x += dx;
            all[g].y += dy;
        }
        done.push(next);
    }
}

/// Give `name` a new size in place. The screens past its right and bottom
/// edges move with those edges, so what was beside it still is.
pub fn resize(all: &mut [Rect], name: &str, w: i64, h: i64) {
    let Some(i) = all.iter().position(|r| r.name == name) else { return };
    let old = all[i].clone();
    all[i].w = w;
    all[i].h = h;
    for (j, r) in all.iter_mut().enumerate() {
        if j == i {
            continue;
        }
        if r.x >= old.x + old.w {
            r.x += w - old.w;
        }
        if r.y >= old.y + old.h {
            r.y += h - old.h;
        }
    }
    settle(all, name);
}

// ---------------------------------------------------------------------------
// The config
// ---------------------------------------------------------------------------

/// An `hl.monitor` line in the config.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// The screen it is for: a connector, `desc:…`, or empty for any.
    pub output: String,
    /// Its fields; `None` when they are worked out as Hyprland runs.
    pub fields: Option<Map<String, Value>>,
    /// The line it starts on, from 1.
    pub line: usize,
    /// The file it is in, as `config_tree` names it.
    pub file: String,
    /// Whether it comes after hyprcustard's block in that file, and so wins
    /// over it.
    pub after_block: bool,
}

impl Line {
    fn is_for(&self, d: &Display) -> bool {
        selects(&self.output, d)
    }
}

/// Whether `output` picks this screen, and not any screen.
fn selects(output: &str, d: &Display) -> bool {
    match output.strip_prefix("desc:") {
        Some(desc) => !desc.trim().is_empty() && d.description.starts_with(desc.trim()),
        None => output == d.name,
    }
}

/// The user's own `hl.monitor` lines in one file, hyprcustard's left out.
pub fn lines(text: &str) -> Vec<Line> {
    let begin = text.find(MARKERS.begin);
    let end = begin.and_then(|b| text[b..].find(MARKERS.end).map(|e| b + e));
    let code = crate::import::strip_comments(text);
    calls(&code)
        .into_iter()
        .filter(|(at, _)| !matches!((begin, end), (Some(b), Some(e)) if *at > b && *at < e))
        .map(|(at, body)| {
            let fields = table(&body);
            Line {
                output: output_of(&fields, &body),
                fields,
                line: text[..at].matches('\n').count() + 1,
                file: String::new(),
                after_block: end.is_some_and(|e| at > e),
            }
        })
        .collect()
}

/// What hyprcustard's block holds, screen by screen.
pub fn kept(text: &str) -> Vec<(String, Map<String, Value>)> {
    let Ok(Some(split)) = block::split_with(text, &MARKERS) else { return Vec::new() };
    calls(&crate::import::strip_comments(&split.inner))
        .into_iter()
        .filter_map(|(_, body)| {
            let fields = table(&body)?;
            Some((output_of(&Some(fields.clone()), &body), fields))
        })
        .collect()
}

/// Each `hl.monitor({ ... })` in `code`: where it is, and the table's inside.
fn calls(code: &str) -> Vec<(usize, String)> {
    crate::import::call_spans(code, "hl.monitor")
        .into_iter()
        .filter_map(|(at, end)| {
            let open = at + code[at..end].find('{')?;
            let close = at + code[at..end].rfind('}')?;
            Some((at, code[open + 1..close].to_string()))
        })
        .collect()
}

fn table(body: &str) -> Option<Map<String, Value>> {
    match crate::rules::literal_table_json(body)? {
        Value::Object(m) => Some(m),
        // `{}` reads as an empty list.
        Value::Array(a) if a.is_empty() => Some(Map::new()),
        _ => None,
    }
}

/// The `output` of a line, which is usually plain even when the rest is not.
fn output_of(fields: &Option<Map<String, Value>>, body: &str) -> String {
    if let Some(m) = fields {
        return m.get("output").and_then(Value::as_str).unwrap_or_default().trim().to_string();
    }
    body.find("output")
        .map(|i| body[i + "output".len()..].trim_start())
        .and_then(|rest| rest.strip_prefix('='))
        .map(str::trim_start)
        .and_then(|rest| {
            let q = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            rest[1..].split(q).next()
        })
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// What the config sets for one screen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Base {
    /// How the config names the screen, for the block to name it the same:
    /// only then are the fields of both put together.
    pub output: String,
    /// Its fields, hyprcustard's block over the user's own.
    pub fields: Map<String, Value>,
    /// The user's own modeline for it, if there is one.
    pub modeline: Option<String>,
}

/// Work out what the config sets for `d`: from the user's own line for it,
/// or the catch-all, and hyprcustard's block over that.
pub fn base(d: &Display, theirs: &[Line], kept: &[(String, Map<String, Value>)]) -> Base {
    let own: Vec<&Line> = theirs.iter().filter(|l| l.is_for(d)).collect();
    let ours = kept.iter().rev().find(|(o, _)| selects(o, d));
    let output = own
        .last()
        .map(|l| l.output.clone())
        .or(ours.map(|(o, _)| o.clone()))
        .unwrap_or_else(|| d.name.clone());
    let from: Vec<&Line> = if own.is_empty() {
        theirs.iter().filter(|l| l.output.is_empty()).collect()
    } else {
        own.into_iter().filter(|l| l.output == output).collect()
    };
    let mut fields = Map::new();
    if from.iter().any(|l| l.fields.is_none()) {
        fields = d.live_extra.clone();
    }
    for l in &from {
        fields.extend(l.fields.clone().unwrap_or_default());
    }
    let modeline = fields
        .get("mode")
        .and_then(Value::as_str)
        .filter(|m| Mode::of_modeline(m).is_some())
        .map(str::to_string);
    if let Some((_, f)) = ours {
        fields.extend(f.clone());
    }
    Base { output, fields, modeline }
}

impl Base {
    /// How `d` is set up now, with what only the config says: its own
    /// modeline, and adaptive sync.
    pub fn setup(&self, d: &Display) -> Setup {
        let mut s = d.now.clone();
        s.vrr = match self.fields.get("vrr") {
            Some(Value::Bool(b)) => Some(i64::from(*b)),
            Some(v) => v.as_f64().map(|n| n as i64).filter(|n| (0..=3).contains(n)),
            None => None,
        };
        let text = |k: &str| self.fields.get(k).and_then(Value::as_str).unwrap_or_default();
        let number = |k: &str| self.fields.get(k).and_then(Value::as_f64);
        let set = text("mode");
        // Off, Hyprland says little about it; the config may say more.
        if !s.on {
            s.ten_bit = number("bitdepth") == Some(10.0);
            s.scale = number("scale").filter(|v| *v > 0.0).unwrap_or(1.0);
            s.transform = number("transform").map_or(0, |v| (v as i64).clamp(0, 7));
            (s.x, s.y) = text("position")
                .split_once('x')
                .and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)))
                .unwrap_or(NOWHERE);
            if let Some(m) = Mode::parse(set).and_then(|m| d.modes.iter().find(|l| l.same_as(&m))) {
                s.mode = m.clone();
            }
            s.mirror.clear();
        }
        let listed = d.modes.iter().any(|m| m.same_as(&s.mode));
        if !listed
            && Mode::of_modeline(set)
                .is_some_and(|m| m.width == s.mode.width && m.height == s.mode.height)
        {
            s.own_mode = Some(set.to_string());
        }
        s
    }
}

/// The modeline a screen's own config has, as a mode to choose, with its
/// rate as the screen runs it when it is running it.
pub fn modeline_mode(line: &str, now: &Setup) -> Option<Mode> {
    if now.own_mode.as_deref() == Some(line) {
        return Some(now.mode.clone());
    }
    Mode::of_modeline(line)
}

/// One screen's `hl.monitor` call, everything the page sets in it.
pub fn call(base: &Base, s: &Setup) -> String {
    // Off, its place is kept for when it is on again, if it ever had one.
    let position =
        if s.on || (s.x, s.y) != NOWHERE { format!("{}x{}", s.x, s.y) } else { "auto".into() };
    let mut f: Vec<(String, String)> = vec![
        ("output".into(), lua_quote(&base.output)),
        ("disabled".into(), (!s.on).to_string()),
        ("mode".into(), lua_quote(&s.own_mode.clone().unwrap_or_else(|| s.mode.text()))),
        ("position".into(), lua_quote(&position)),
        ("scale".into(), scale_text(s.scale)),
        ("transform".into(), s.transform.to_string()),
        ("mirror".into(), lua_quote(&s.mirror)),
        ("bitdepth".into(), if s.ten_bit { "10" } else { "8" }.into()),
    ];
    if let Some(v) = s.vrr {
        f.push(("vrr".into(), v.to_string()));
    }
    f.extend(
        base.fields
            .iter()
            .filter(|(k, _)| !FIELDS.contains(&k.as_str()))
            .filter_map(|(k, v)| Some((k.clone(), lua_value(v)?))),
    );
    let body: Vec<String> = f.into_iter().map(|(k, v)| format!("    {k} = {v},\n")).collect();
    format!("hl.monitor({{\n{}}})\n", body.concat())
}

/// A scale with the digits Hyprland needs to find the 120th meant.
fn scale_text(scale: f64) -> String {
    let text = format!("{scale:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn lua_value(v: &Value) -> Option<String> {
    Some(match v {
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => lua_number(n.as_f64()?),
        Value::String(s) => lua_quote(s),
        Value::Object(m) => {
            let parts: Vec<String> = m
                .iter()
                .map(|(k, v)| Some(format!("{k} = {}", lua_value(v)?)))
                .collect::<Option<_>>()?;
            format!("{{ {} }}", parts.join(", "))
        }
        // Named sides are read as four numbers in this order, and Hyprland
        // takes them only by name.
        Value::Array(a) if a.len() == 4 => {
            let sides: Vec<String> = ["top", "right", "bottom", "left"]
                .iter()
                .zip(a)
                .map(|(k, v)| Some(format!("{k} = {}", lua_value(v)?)))
                .collect::<Option<_>>()?;
            format!("{{ {} }}", sides.join(", "))
        }
        _ => return None,
    })
}

/// `text` with the block holding `calls`, and the lines it already had for
/// screens that are not connected now: a dock's, say.
pub fn set_block(text: &str, calls: &[String], connected: &[Display]) -> Result<String> {
    let mut body = String::from(
        "-- Where each screen is and how it runs, from hyprcustard's Displays page.\n\
         -- These come after your own hl.monitor lines, so they win over them.\n",
    );
    for (output, fields) in kept(text) {
        if !connected.iter().any(|d| selects(&output, d)) {
            let f: Vec<String> = std::iter::once(format!("    output = {},\n", lua_quote(&output)))
                .chain(
                    fields
                        .iter()
                        .filter(|(k, _)| *k != "output")
                        .filter_map(|(k, v)| Some(format!("    {k} = {},\n", lua_value(v)?))),
                )
                .collect();
            body.push_str(&format!("hl.monitor({{\n{}}})\n", f.concat()));
        }
    }
    for c in calls {
        body.push_str(c);
    }
    block::splice_with(text, &body, &MARKERS)
}

/// `text` without the block.
pub fn take_out(text: &str) -> Result<String> {
    block::remove_with(text, &MARKERS)
}

/// Three made-up screens: a laptop's own, a wide one with a rate only a
/// modeline gives, and one that is off.
#[cfg(test)]
pub(crate) const SAMPLE: &str = r#"[
 {"id":0,"name":"eDP-1","description":"BOE 0x0A1B","make":"BOE","model":"0x0A1B","width":1920,
  "height":1200,"physicalWidth":300,"physicalHeight":190,"refreshRate":60.00100,"x":0,"y":0,
  "scale":1.25,"transform":0,"disabled":false,"mirrorOf":"none","currentFormat":"XRGB8888",
  "availableModes":["1920x1200@60.00Hz","1920x1200@48.00Hz","1920x1080@60.00Hz","1920x1080@60.00Hz"],
  "colorManagementPreset":"srgb","sdrBrightness":1,"sdrSaturation":1,
  "hardwareDetails":{"vrrCapable":false}},
 {"id":1,"name":"DP-2","description":"LG Electronics LG ULTRAWIDE 123","make":"LG Electronics",
  "model":"LG ULTRAWIDE","width":2560,"height":1080,"physicalWidth":670,"physicalHeight":280,
  "refreshRate":89.88300,"x":1536,"y":0,"scale":1,"transform":0,"disabled":false,
  "mirrorOf":"none","currentFormat":"XRGB2101010",
  "availableModes":["2560x1080@59.98Hz","2560x1080@99.94Hz","1920x1080@60.00Hz"],
  "colorManagementPreset":"srgb","sdrBrightness":1.5,"sdrSaturation":1,
  "hardwareDetails":{"vrrCapable":true}},
 {"id":2,"name":"HDMI-A-1","description":"Acme TV 9","make":"Acme","model":"TV","width":0,
  "height":0,"refreshRate":0,"x":-1,"y":-1,"scale":0,"transform":0,"disabled":true,
  "mirrorOf":"none","currentFormat":"","availableModes":["3840x2160@60.00Hz","1920x1080@60.00Hz"]}
]"#;

#[cfg(test)]
mod tests {
    use super::*;

    const MODELINE: &str = "modeline 277.36 2560 2608 2640 2720 1080 1083 1093 1133 +hsync -vsync";

    fn rect(name: &str, x: i64, y: i64, w: i64, h: i64) -> Rect {
        Rect { name: name.into(), x, y, w, h }
    }

    fn named<'a>(all: &'a [Rect], name: &str) -> &'a Rect {
        all.iter().find(|r| r.name == name).unwrap()
    }

    /// Every screen touches another and none is over another, so the
    /// pointer reaches all of them.
    fn in_order(all: &[Rect]) {
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(!a.overlaps(b), "{a:?} over {b:?}");
            }
        }
        let mut seen = vec![0];
        while let Some(i) = (0..all.len())
            .find(|i| !seen.contains(i) && seen.iter().any(|s| all[*s].shared(&all[*i]) > 0))
        {
            seen.push(i);
        }
        assert_eq!(seen.len(), all.len(), "not all joined: {all:?}");
    }

    #[test]
    fn the_screens_are_read_as_hyprland_reports_them() {
        let d = parse(SAMPLE).unwrap();
        assert_eq!(
            d.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(),
            ["DP-2", "HDMI-A-1", "eDP-1"]
        );
        let (wide, tv, laptop) = (&d[0], &d[1], &d[2]);
        // A model that is only a number is no name.
        assert_eq!((laptop.label.as_str(), wide.label.as_str()), ("BOE", "LG ULTRAWIDE"));
        assert_eq!(laptop.modes.len(), 3, "the repeated mode is listed once");
        assert_eq!(laptop.now.mode.rate, 60.0, "the listed rate, not the measured one");
        assert_eq!(laptop.now.size(), (1536, 960));
        assert_eq!(wide.now.mode.rate, 89.883);
        assert!(wide.now.ten_bit && !laptop.now.ten_bit);
        assert_eq!(wide.inches.unwrap().round(), 29.0);
        // Off, it still has a mode to come on with.
        assert!(!tv.now.on);
        assert_eq!((tv.now.mode.width, tv.now.scale), (3840, 1.0));
    }

    #[test]
    fn only_scales_hyprland_keeps_are_offered() {
        for (w, h) in
            [(1920, 1080), (2560, 1080), (2560, 1440), (3840, 2160), (2256, 1504), (1366, 768)]
        {
            let all = scales(w, h);
            assert!(all.contains(&1.0), "{w}x{h}: {all:?}");
            for s in &all {
                let n = (s * 120.0).round() as i64;
                assert_eq!((w * 120 % n, h * 120 % n), (0, 0), "{w}x{h} at {s}");
            }
            assert!(all.windows(2).all(|p| p[0] < p[1]), "{all:?}");
        }
        assert!(scales(3840, 2160).contains(&1.5) && scales(3840, 2160).contains(&2.0));
        // 1.3 is one Hyprland swapped for another.
        assert_eq!(fitting_scale(1920, 1080, 1.3), 1.25);
        assert_eq!(fitting_scale(1920, 1080, 1.25), 1.25);
    }

    #[test]
    fn a_screen_lands_beside_another_and_lines_up_with_it() {
        let a = rect("a", 0, 0, 1920, 1080);
        let b = |x, y| rect("b", x, y, 1920, 1080);
        let at = |x, y| landing(std::slice::from_ref(&a), &b(x, y));
        // A little off to the right: touching, tops in line.
        assert_eq!(at(1990, 40), (1920, 0));
        assert_eq!(at(-1800, -60), (-1920, 0));
        assert_eq!(at(30, 1000), (0, 1080));
        // Lower down on purpose: it stays there.
        assert_eq!(at(2000, 500), (1920, 500));
        // Let go on top of it: the nearest side.
        assert_eq!(at(1500, 0), (1920, 0));
        // Far off at a corner: still enough edge to cross by.
        let (x, y) = at(4000, 4000);
        assert!(a.shared(&b(x, y)) >= 216, "{x},{y}");
        // Nothing to land beside.
        assert_eq!(landing(&[], &b(7, 9)), (7, 9));
        // A smaller one lines up with the bottom, too.
        assert_eq!(
            landing(std::slice::from_ref(&a), &rect("c", 1930, 250, 1280, 800)),
            (1920, 280)
        );
    }

    #[test]
    fn a_screen_never_lands_on_a_third() {
        let others = [rect("a", 0, 0, 1920, 1080), rect("c", 1920, 0, 1920, 1080)];
        for x in (-2500..5000).step_by(313) {
            for y in (-1500..2500).step_by(271) {
                let want = rect("b", x, y, 1080, 1920);
                let (lx, ly) = landing(&others, &want);
                let mut all = others.to_vec();
                all.push(want.at(lx, ly));
                in_order(&all);
            }
        }
    }

    #[test]
    fn taking_out_the_middle_one_closes_the_gap() {
        // a | b | c, and b dropped above a.
        let mut all = [
            rect("a", 0, 0, 1000, 1000),
            rect("b", 0, -1000, 1000, 1000),
            rect("c", 2000, 0, 1000, 1000),
        ];
        settle(&mut all, "b");
        in_order(&all);
        assert_eq!((named(&all, "b").x, named(&all, "b").y), (0, -1000), "what was dropped stays");
        assert_eq!((named(&all, "a").x, named(&all, "a").y), (0, 0), "and what was fine");
        assert_eq!((named(&all, "c").x, named(&all, "c").y), (1000, 0));
        // Two that belong together move together.
        let mut all = [
            rect("a", 0, 0, 1000, 1000),
            rect("c", 2000, 0, 1000, 1000),
            rect("d", 3000, 0, 1000, 1000),
        ];
        settle(&mut all, "a");
        assert_eq!((named(&all, "c").x, named(&all, "d").x), (1000, 2000));
        in_order(&all);
    }

    #[test]
    fn a_screen_that_changes_size_keeps_its_neighbors() {
        let row = [
            rect("a", 0, 0, 1920, 1080),
            rect("b", 1920, 0, 2560, 1440),
            rect("c", 0, 1080, 1920, 1080),
        ];
        // Turned on its side: narrower and taller.
        let mut all = row.clone();
        resize(&mut all, "a", 1080, 1920);
        in_order(&all);
        assert_eq!(named(&all, "b").x, 1080);
        assert_eq!(named(&all, "c").y, 1920);
        // And back again.
        resize(&mut all, "a", 1920, 1080);
        assert_eq!(all, row);
    }

    #[test]
    fn a_line_for_one_screen_carries_what_the_catch_all_gave_it() {
        let config = format!(
            "-- hl.monitor({{ output = \"DP-2\", scale = 3 }})\n\
             hl.monitor({{\n    output   = \"\",\n    -- why this mode\n    mode     = \"{MODELINE}\",\n\
             \x20   position = \"auto\",\n    scale    = 1,\n--    cm = \"hdr\",\n    bitdepth = 10,\n\
             \x20   reserved = {{ top = 4 }},\n}})\n"
        );
        let theirs = lines(&config);
        assert_eq!(theirs.len(), 1, "a commented line is not one: {theirs:?}");
        assert_eq!((theirs[0].output.as_str(), theirs[0].line), ("", 2));
        let d = &parse(SAMPLE).unwrap()[0];
        let b = base(d, &theirs, &[]);
        assert_eq!(b.output, "DP-2");
        let s = b.setup(d);
        assert_eq!(s.own_mode.as_deref(), Some(MODELINE), "the modeline it is running");
        let lua = call(&b, &s);
        assert!(lua.contains(&format!("mode = \"{MODELINE}\"")), "{lua}");
        assert!(lua.contains("bitdepth = 10") && lua.contains("position = \"1536x0\""), "{lua}");
        assert!(lua.contains("reserved = { top = 4, right = 0, bottom = 0, left = 0 }"), "{lua}");
        // A screen on a mode it lists is not on the modeline.
        let laptop = &parse(SAMPLE).unwrap()[2];
        let s = base(laptop, &theirs, &[]).setup(laptop);
        assert_eq!(s.own_mode, None);
        assert!(call(&base(laptop, &theirs, &[]), &s).contains("mode = \"1920x1200@60\""));
    }

    #[test]
    fn their_own_line_names_the_screen_and_adds_its_fields() {
        let config = "hl.monitor({ output = \"\", bitdepth = 10, cm = \"wide\" })\n\
                      hl.monitor({ output = \"desc:LG Electronics LG ULTRAWIDE\", vrr = 2, cm = \"hdr\" })\n\
                      hl.monitor({ output = \"eDP-1\", scale = laptop_scale, cm = \"dcip3\" })\n";
        let theirs = lines(config);
        let d = parse(SAMPLE).unwrap();
        let b = base(&d[0], &theirs, &[]);
        assert_eq!(b.output, "desc:LG Electronics LG ULTRAWIDE");
        assert_eq!(b.fields.get("cm"), Some(&json!("hdr")), "not the catch-all's");
        assert_eq!(b.setup(&d[0]).vrr, Some(2));
        // One that is worked out as Hyprland runs: the screen it is for is
        // known, and what is on the screen stands in for the rest.
        assert_eq!((theirs[2].output.as_str(), theirs[2].fields.is_none()), ("eDP-1", true));
        let mut unread = theirs[2].clone();
        unread.output = "DP-2".into();
        assert_eq!(base(&d[0], &[unread], &[]).fields.get("sdrbrightness"), Some(&json!(1.5)));
    }

    #[test]
    fn the_block_goes_in_reads_back_and_comes_out() {
        let mine = "hl.monitor({ output = \"\", mode = \"preferred\", scale = \"auto\" })\n";
        let d = parse(SAMPLE).unwrap();
        let theirs = lines(mine);
        let calls: Vec<String> = d
            .iter()
            .map(|d| {
                let b = base(d, &theirs, &[]);
                call(&b, &b.setup(d))
            })
            .collect();
        let with = set_block(mine, &calls, &d).unwrap();
        assert_eq!(lines(&with), theirs, "the block's lines are not theirs");
        let back = kept(&with);
        assert_eq!(back.len(), 3);
        let tv = base(&d[1], &theirs, &back);
        assert_eq!(tv.fields.get("disabled"), Some(&json!(true)));
        assert_eq!(tv.fields.get("position"), Some(&json!("auto")), "it never had a place");
        // Nothing changes by writing it again.
        assert_eq!(set_block(&with, &calls, &d).unwrap(), with);
        assert_eq!(take_out(&with).unwrap(), mine);

        // With only the laptop's own screen there, the others are kept.
        let alone = set_block(&with, &calls[2..], &d[2..]).unwrap();
        let mut names: Vec<String> = kept(&alone).into_iter().map(|(o, _)| o).collect();
        names.sort();
        assert_eq!(names, ["DP-2", "HDMI-A-1", "eDP-1"]);
        assert_eq!(
            kept(&alone).iter().find(|(o, _)| o == "DP-2"),
            back.iter().find(|(o, _)| o == "DP-2")
        );

        // A line of theirs after the block wins over it, which the page says.
        let after = format!("{with}hl.monitor({{ output = \"DP-2\", scale = 2 }})\n");
        assert_eq!(lines(&after).iter().map(|l| l.after_block).collect::<Vec<_>>(), [false, true]);
    }

    #[test]
    fn a_modeline_says_its_own_rate() {
        let m = Mode::of_modeline(MODELINE).unwrap();
        assert_eq!((m.width, m.height), (2560, 1080));
        assert!((m.rate - 90.0).abs() < 0.1, "{}", m.rate);
        assert_eq!(Mode::of_modeline("preferred"), None);
        assert_eq!(Mode::of_modeline("modeline 1 2 3"), None);
    }
}
