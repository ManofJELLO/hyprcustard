//! What every key of the running Hyprland does, in words: the bar's hotkey
//! list.
//!
//! `hyprctl binds` names the keys, but under a Lua config it says little of
//! what they do (`HL.Dispatcher(exec_cmd) 53`). The number is where Lua
//! keeps the dispatcher, and the dispatcher keeps what it was given, so
//! `hyprctl repl` can read that back: the command, the workspace, the
//! direction. It comes from the running session rather than from the text of
//! the config, so keys bound in a loop or through a variable are all there,
//! and as they really are. Nothing is changed by looking.
//!
//! Several keys doing one thing by number or direction (SUPER + 1, 2, 3...)
//! become one line of the list.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::desktop_keys;
use crate::error::{Error, Result};
use crate::hyprctl;
use crate::walls::startup::has_word;

/// What has custard-watch print the list for the bar, as JSON.
pub const FLAG: &str = "--hotkeys";

/// Something a dispatcher was given.
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    /// A string.
    Text(String),
    /// A number.
    Number(f64),
    /// True or false.
    Bool(bool),
    /// Anything else, nothing included.
    Other,
}

/// One key binding of the running Hyprland.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Live {
    /// The modifiers, as bits.
    pub mods: u32,
    /// The key's name; empty when it is bound by its code.
    pub key: String,
    /// The key's code, or 0.
    pub code: u32,
    /// What it runs: `HL.Dispatcher(focus)`, or `movefocus` from a
    /// hyprland.conf.
    pub dispatcher: String,
    /// What the dispatcher was given, from Lua.
    pub values: Vec<Arg>,
    /// What it was given, from a hyprland.conf.
    pub arg: String,
    /// The description its config gives it.
    pub description: String,
    /// The submap it is in, if any.
    pub submap: String,
    /// Runs when the key is let go.
    pub release: bool,
    /// For a Lua function: its file, and its first and last line.
    pub function: Option<(String, usize, usize)>,
}

impl Live {
    /// The command it runs, when it runs one.
    pub fn command(&self) -> Option<&str> {
        match self.name() {
            "exec_cmd" | "exec_raw" => match self.values.first() {
                Some(Arg::Text(c)) => Some(c),
                _ => None,
            },
            "exec" | "execr" => Some(&self.arg),
            _ => None,
        }
    }

    /// The dispatcher's own name.
    fn name(&self) -> &str {
        self.dispatcher
            .strip_prefix("HL.Dispatcher(")
            .and_then(|d| d.strip_suffix(')'))
            .unwrap_or(&self.dispatcher)
    }
}

/// `hyprctl binds -j`, as far as it is used.
#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct Raw {
    modmask: u32,
    key: String,
    keycode: u32,
    dispatcher: String,
    arg: String,
    description: String,
    submap: String,
    release: bool,
    catch_all: bool,
}

/// Between a dispatcher's values, and between dispatchers, in what
/// [`query`] prints.
const VALUE: char = '\u{1f}';
const BIND: char = '\u{1e}';

/// The Lua that prints what the dispatchers at these places were given:
/// each value after a letter for its type, or a function's file and lines.
fn query(refs: &[u32]) -> String {
    let refs = refs.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    format!(
        "local R, out = debug.getregistry(), {{}} \
         for _, i in ipairs({{{refs}}}) do \
         local f, s = R[i], {{}} \
         if type(f) == 'function' then \
         local d = debug.getinfo(f, 'S') \
         if d.what == 'Lua' then \
         s = {{ 'f' .. d.source, 'n' .. d.linedefined, 'n' .. d.lastlinedefined }} \
         else for n = 1, 8 do \
         local k, v = debug.getupvalue(f, n) \
         if not k then break end \
         local t = type(v) \
         s[n] = (t == 'string' and 's' or t == 'number' and 'n' or t == 'boolean' and 'b' or '-') \
         .. tostring(v) end end end \
         out[#out + 1] = table.concat(s, '\\31') end \
         return table.concat(out, '\\30')"
    )
}

/// The keys of the running Hyprland, in the order they were bound.
pub fn read() -> Result<Vec<Live>> {
    read_with(&hyprctl::run_args)
}

/// [`read`], with `run` standing in for `hyprctl`.
pub fn read_with(run: &dyn Fn(&[&str]) -> Result<String>) -> Result<Vec<Live>> {
    let raw: Vec<Raw> = serde_json::from_str(&run(&["binds", "-j"])?)
        .map_err(|e| Error::other(format!("hyprctl binds: {e}")))?;
    let lua = |r: &Raw| {
        let ours =
            r.dispatcher.starts_with("HL.Dispatcher(") || r.dispatcher.starts_with("function");
        ours.then(|| r.arg.parse::<u32>().ok()).flatten()
    };
    let refs: Vec<u32> = raw.iter().filter_map(lua).collect();
    // Without this the keys are still listed, by their dispatchers' names.
    let told = if refs.is_empty() {
        String::new()
    } else {
        run(&["repl", &query(&refs)]).unwrap_or_default()
    };
    let mut told = told.trim_end_matches('\n').split(BIND);
    Ok(raw
        .into_iter()
        .filter_map(|r| {
            // Taken for every one that was asked about, so each gets its own.
            let said = lua(&r).and_then(|_| told.next()).unwrap_or("");
            if r.catch_all {
                return None;
            }
            let mut function = None;
            let mut values = Vec::new();
            for v in said.split(VALUE).filter(|v| !v.is_empty()) {
                let (kind, rest) = v.split_at(v.chars().next().map_or(0, char::len_utf8));
                match kind {
                    "s" => values.push(Arg::Text(rest.to_string())),
                    "n" => values.push(rest.parse().map_or(Arg::Other, Arg::Number)),
                    "b" => values.push(Arg::Bool(rest == "true")),
                    "f" => function = Some(rest.trim_start_matches('@').to_string()),
                    _ => values.push(Arg::Other),
                }
            }
            let line = |i: usize| match values.get(i) {
                Some(Arg::Number(n)) if *n > 0.0 => *n as usize,
                _ => 0,
            };
            let function = function.map(|f| (f, line(0), line(1)));
            Some(Live {
                mods: r.modmask,
                key: r.key,
                code: r.keycode,
                dispatcher: r.dispatcher,
                values: if function.is_some() { Vec::new() } else { values },
                arg: r.arg,
                description: r.description.trim().to_string(),
                submap: r.submap,
                release: r.release,
                function,
            })
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Keys
// ---------------------------------------------------------------------------

/// The modifier a word of a key combination is, as Hyprland's bit for it.
pub fn modifier(word: &str) -> Option<u32> {
    Some(match word.to_ascii_uppercase().as_str() {
        "SHIFT" => 1,
        "CAPS" => 2,
        "CTRL" | "CONTROL" => 4,
        "ALT" | "MOD1" => 8,
        "MOD2" => 16,
        "MOD3" => 32,
        "SUPER" | "WIN" | "LOGO" | "MOD4" | "META" => 64,
        "MOD5" => 128,
        _ => return None,
    })
}

/// A combination's modifiers and its key: `SUPER + SHIFT + S`.
pub fn split_key(key: &str) -> Option<(u32, String)> {
    let (mut mods, mut name) = (0, None);
    for part in key.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match modifier(part) {
            Some(bit) => mods |= bit,
            None => name = Some(part.to_string()),
        }
    }
    Some((mods, name?))
}

/// The modifiers' names, in the order they are usually said.
const MODIFIERS: &[(u32, &str)] = &[
    (64, "Super"),
    (4, "Ctrl"),
    (8, "Alt"),
    (1, "Shift"),
    (2, "Caps"),
    (16, "Mod2"),
    (32, "Mod3"),
    (128, "Mod5"),
];

/// What a key is called on a keyboard, where its name says something else.
const KEYS: &[(&str, &str)] = &[
    ("return", "Enter"),
    ("kp_enter", "Keypad Enter"),
    ("space", "Space"),
    ("backspace", "Backspace"),
    ("escape", "Esc"),
    ("tab", "Tab"),
    ("iso_left_tab", "Tab"),
    ("delete", "Delete"),
    ("insert", "Insert"),
    ("home", "Home"),
    ("end", "End"),
    ("prior", "Page Up"),
    ("page_up", "Page Up"),
    ("next", "Page Down"),
    ("page_down", "Page Down"),
    ("print", "Print"),
    ("menu", "Menu"),
    ("left", "\u{2190}"),
    ("right", "\u{2192}"),
    ("up", "\u{2191}"),
    ("down", "\u{2193}"),
    ("super_l", "Super"),
    ("super_r", "Right Super"),
    ("alt_l", "Alt"),
    ("alt_r", "Right Alt"),
    ("control_l", "Ctrl"),
    ("control_r", "Right Ctrl"),
    ("shift_l", "Shift"),
    ("shift_r", "Right Shift"),
    ("slash", "/"),
    ("backslash", "\\"),
    ("question", "?"),
    ("comma", ","),
    ("period", "."),
    ("minus", "-"),
    ("equal", "="),
    ("plus", "+"),
    ("semicolon", ";"),
    ("apostrophe", "'"),
    ("grave", "`"),
    ("bracketleft", "["),
    ("bracketright", "]"),
    ("mouse:272", "Left click"),
    ("mouse:273", "Right click"),
    ("mouse:274", "Middle click"),
    ("mouse:275", "Back button"),
    ("mouse:276", "Forward button"),
    ("mouse_up", "Scroll down"),
    ("mouse_down", "Scroll up"),
    ("mouse_left", "Scroll left"),
    ("mouse_right", "Scroll right"),
    ("xf86audioraisevolume", "Volume up key"),
    ("xf86audiolowervolume", "Volume down key"),
    ("xf86audiomute", "Mute key"),
    ("xf86audiomicmute", "Mic mute key"),
    ("xf86audioplay", "Play key"),
    ("xf86audiopause", "Pause key"),
    ("xf86audiostop", "Stop key"),
    ("xf86audionext", "Next key"),
    ("xf86audioprev", "Previous key"),
    ("xf86monbrightnessup", "Brightness up key"),
    ("xf86monbrightnessdown", "Brightness down key"),
    ("xf86calculator", "Calculator key"),
    ("xf86mail", "Mail key"),
    ("xf86homepage", "Home page key"),
    ("xf86search", "Search key"),
    ("xf86explorer", "Files key"),
    ("xf86tools", "Tools key"),
    ("xf86poweroff", "Power key"),
    ("xf86sleep", "Sleep key"),
];

/// One key's name, without its modifiers.
fn key_name(key: &str, code: u32) -> String {
    if key.is_empty() {
        // The number row, which layouts without digits there bind by code.
        return match code {
            10..=18 => (code - 9).to_string(),
            19 => "0".into(),
            _ => format!("Key {code}"),
        };
    }
    let lower = key.to_ascii_lowercase();
    if let Some((_, name)) = KEYS.iter().find(|(k, _)| *k == lower) {
        return name.to_string();
    }
    if let Some(name) = lower.strip_prefix("xf86").map(|_| &key[4..]) {
        return format!("{name} key");
    }
    if let Some(on) = lower.strip_prefix("switch:") {
        let on = on.trim_start_matches("on:").trim_start_matches("off:");
        return if on.contains("lid") { "The lid".into() } else { format!("Switch {on}") };
    }
    if key.chars().count() == 1 {
        return key.to_uppercase();
    }
    let mut c = key.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn modifier_names(mods: u32) -> Vec<String> {
    MODIFIERS.iter().filter(|(b, _)| mods & b != 0).map(|(_, n)| n.to_string()).collect()
}

/// A binding's keys as they are named on a keyboard, modifiers first.
pub fn key_names(l: &Live) -> Vec<String> {
    let mut out = modifier_names(l.mods);
    let key = key_name(&l.key, l.code);
    // SUPER + Super_L is the Super key on its own.
    if !out.contains(&key) {
        out.push(key);
    }
    out
}

// ---------------------------------------------------------------------------
// What they do
// ---------------------------------------------------------------------------

/// The list's groups, in order.
const GROUPS: &[&str] = &["Desktop", "Apps", "Windows", "Workspaces", "Sound and screen", "Other"];

/// Where a key of several that differ only by a number or a direction
/// stands among them.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Number(i64),
    /// Left, down, up, right: 0 to 3, the order of H, J, K and L.
    Side(usize),
}

/// What a key does, in words.
#[derive(Debug, Clone, PartialEq)]
pub struct Does {
    /// "Open kitty", "Move focus left".
    pub label: String,
    group: &'static str,
    /// What its neighbors by number or direction share with it: "Move
    /// focus", and which of them it is.
    series: Option<(String, Step)>,
}

fn does(group: &'static str, label: impl Into<String>) -> Does {
    Does { label: label.into(), group, series: None }
}

const SIDES: [&str; 4] = ["left", "down", "up", "right"];

/// Hyprland's number for a direction, as one of [`SIDES`].
fn side(n: f64) -> Option<usize> {
    match n as i64 {
        0 => Some(2),
        1 => Some(3),
        2 => Some(1),
        3 => Some(0),
        _ => None,
    }
}

/// A direction's letter or word, as one of [`SIDES`].
fn side_of(word: &str) -> Option<usize> {
    match word.trim().chars().next()? {
        'l' => Some(0),
        'd' | 'b' => Some(1),
        'u' | 't' => Some(2),
        'r' => Some(3),
        _ => None,
    }
}

fn toward(stem: &str, side: usize) -> Does {
    Does {
        label: format!("{stem} {}", SIDES[side]),
        group: "Windows",
        series: Some((stem.to_string(), Step::Side(side))),
    }
}

/// Where a workspace's name leads: `(its words, its number)`.
fn workspace(name: &str) -> (String, Option<i64>) {
    let name = name.trim();
    if let Ok(n) = name.parse::<i64>() {
        if !name.starts_with(['+', '-']) {
            return (format!("workspace {n}"), Some(n));
        }
    }
    let relative = name.trim_start_matches(['e', 'm', 'r']);
    let words = match relative.chars().next() {
        Some('+') if relative[1..].parse::<u32>().is_ok() => "the next workspace".into(),
        Some('-') if relative[1..].parse::<u32>().is_ok() => "the previous workspace".into(),
        _ if name.starts_with("previous") => "the last workspace used".into(),
        _ if name.starts_with("empty") => "an empty workspace".into(),
        _ => match name.strip_prefix("special") {
            Some("") => "the special workspace".to_string(),
            Some(rest) => format!("the special workspace {}", rest.trim_start_matches(':')),
            None => format!("workspace {}", name.trim_start_matches("name:")),
        },
    };
    (words, None)
}

fn to_workspace(stem: &str, name: &str, after: &str) -> Does {
    let (words, number) = workspace(name);
    Does {
        label: format!("{stem} {words}{after}"),
        group: "Workspaces",
        series: number.map(|n| (format!("{stem} workspace{after}"), Step::Number(n))),
    }
}

/// Whether a string that was focused names a monitor (`DP-1`,
/// `HDMI-A-1`, `desc:...`), or a window (`class:kitty`).
fn is_monitor(s: &str) -> bool {
    s.starts_with("desc:")
        || s.rsplit_once('-').is_some_and(|(kind, n)| {
            kind.starts_with(|c: char| c.is_ascii_uppercase())
                && kind.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                && n.parse::<u32>().is_ok()
        })
}

fn is_window(s: &str) -> bool {
    ["class:", "title:", "initialclass:", "initialtitle:", "tag:", "pid:", "address:"]
        .iter()
        .any(|p| s.to_lowercase().starts_with(p))
}

fn resized(x: f64, y: f64) -> Does {
    let (stem, side) = if x < 0.0 && y == 0.0 {
        ("Make the window narrower", 0)
    } else if x > 0.0 && y == 0.0 {
        ("Make the window wider", 3)
    } else if x == 0.0 && y < 0.0 {
        ("Make the window shorter", 2)
    } else if x == 0.0 && y > 0.0 {
        ("Make the window taller", 1)
    } else {
        return does("Windows", "Resize the window");
    };
    Does {
        label: stem.into(),
        group: "Windows",
        series: Some(("Resize the window".into(), Step::Side(side))),
    }
}

/// What a binding does, in words.
pub fn explain(l: &Live) -> Does {
    let mut d = match &l.function {
        Some((file, first, last)) => function(file, *first, *last),
        None if l.dispatcher.starts_with("function") => does("Other", "A function of your own"),
        None => match l.command() {
            Some(c) => command(c),
            None => dispatcher(l),
        },
    };
    if !l.description.is_empty() {
        d.label = l.description.clone();
        // Its own words, so it is not folded in with its neighbors.
        d.series = None;
    }
    d
}

/// What a dispatcher other than a command does.
fn dispatcher(l: &Live) -> Does {
    use Arg::{Bool, Number, Text};
    let window = |label: &str| does("Windows", label);
    let name = l.name();
    if l.name() == l.dispatcher {
        return from_conf(name, l.arg.trim());
    }
    match (name, l.values.as_slice()) {
        ("focus", [Number(n), ..]) if side(*n).is_some() => {
            toward("Move focus", side(*n).unwrap_or(0))
        }
        ("focus", [Text(s), ..]) if is_window(s) => {
            let what = s.split_once(':').map_or(s.as_str(), |(_, w)| w);
            window(&format!("Go to the window {what}"))
        }
        ("focus", [Text(s), ..]) if is_monitor(s) => {
            does("Workspaces", format!("Go to monitor {}", s.trim_start_matches("desc:")))
        }
        ("focus", [Text(s), ..]) => to_workspace("Go to", s, ""),
        ("focus", _) => window("Go to another window"),
        ("move", [Number(_), Number(_)]) => does("Other", "Move the pointer"),
        ("move", [Number(_), Number(_), Bool(_), ..]) => window("Move the window a step"),
        ("move", [Number(n), ..]) => match side(*n) {
            Some(s) => toward("Move the window", s),
            None => window("Take the window out of its group"),
        },
        ("move", [Text(s)]) => does(
            "Workspaces",
            format!("Move the workspace to monitor {}", s.trim_start_matches("desc:")),
        ),
        ("move", [Text(s), silent, ..]) => {
            let stay = if *silent == Bool(true) { ", and stay here" } else { "" };
            if is_monitor(s) {
                window(&format!(
                    "Move the window to monitor {}{stay}",
                    s.trim_start_matches("desc:")
                ))
            } else {
                to_workspace("Move the window to", s, stay)
            }
        }
        ("swap", [Number(n), ..]) if side(*n).is_some() => {
            toward("Swap the window", side(*n).unwrap_or(0))
        }
        ("swap", [Bool(next), ..]) => window(if *next {
            "Swap with the next window"
        } else {
            "Swap with the previous window"
        }),
        ("resize", [Number(x), Number(y), Bool(true), ..]) => resized(*x, *y),
        ("resize", [Number(_), Number(_), ..]) => window("Set the window's size"),
        ("resize", _) => window("Resize a window by dragging"),
        ("drag", _) => window("Move a window by dragging"),
        ("float", [Number(n), ..]) => window(match *n as i64 {
            1 => "Float the window",
            2 => "Tile the window",
            _ => "Float or tile the window",
        }),
        ("fullscreen", [Number(n), ..]) if *n == 1.0 => window("Maximize the window"),
        ("cycle_next", [Bool(false), ..]) => window("Previous window"),
        ("toggle_special", [Text(s), ..]) => {
            does("Workspaces", format!("Show or hide the special workspace {s}"))
        }
        ("submap", [Text(s)]) if s == "reset" => does("Other", "Back to the usual keys"),
        ("submap", [Text(s)]) => does("Other", format!("Switch to the {s} keys")),
        ("layout", [Text(s)]) => window(&layout(s)),
        ("dpms", [Number(n), ..]) => does(
            "Desktop",
            match *n as i64 {
                1 => "Turn the screens on",
                2 => "Turn the screens off",
                _ => "Turn the screens on or off",
            },
        ),
        ("global", [Text(s)]) => does("Apps", global(s)),
        ("pass", [Text(s), ..]) => does(
            "Apps",
            format!("Pass the key to {}", s.split_once(':').map_or(s.as_str(), |(_, w)| w)),
        ),
        ("send_shortcut", [Text(mods), Text(key), ..]) => {
            let keys = format!("{mods}+{key}")
                .split(['+', ' '])
                .filter(|w| !w.is_empty())
                .map(|w| match modifier(w) {
                    Some(b) => modifier_names(b).concat(),
                    None => key_name(w, 0),
                })
                .collect::<Vec<_>>()
                .join(" + ");
            does("Other", format!("Press {keys}"))
        }
        _ => plain(name),
    }
}

/// The dispatchers whose name says it all.
fn plain(name: &str) -> Does {
    let window = |label: &str| does("Windows", label);
    match name {
        "close" => window("Close the window"),
        "kill" => window("Force the window to quit"),
        "float" => window("Float or tile the window"),
        "fullscreen" => window("Full screen"),
        "fullscreen_state" => window("Change the window's full screen"),
        "pseudo" => window("Let the window keep its size in its tile"),
        "pin" => window("Keep the window on every workspace"),
        "center" => window("Center the window"),
        "cycle_next" => window("Next window"),
        "bring_to_top" | "alter_zorder" => window("Bring the window to the front"),
        "toggle_swallow" => window("Show or hide the swallowed window"),
        "toggle" => window("Group or ungroup the window"),
        "next" => window("Next window in the group"),
        "prev" => window("Previous window in the group"),
        "active" => window("Pick a window in the group"),
        "lock" | "lock_active" => window("Lock the group"),
        "move_window" => window("Move the window in its group"),
        "toggle_special" => does("Workspaces", "Show or hide the special workspace"),
        "swap_monitors" => does("Workspaces", "Swap two monitors' workspaces"),
        "rename" => does("Workspaces", "Rename the workspace"),
        "exit" => does("Desktop", "Log out"),
        "reload_config" => does("Desktop", "Read Hyprland's config again"),
        "move_to_corner" => does("Other", "Move the pointer to a corner"),
        "no_op" => does("Other", "Nothing"),
        _ => {
            let words = name.replace(['_', '.'], " ");
            let mut c = words.chars();
            let words = c.next().map(|f| f.to_uppercase().chain(c).collect::<String>());
            does("Other", words.unwrap_or_default())
        }
    }
}

/// What a layout is told, in words.
fn layout(message: &str) -> String {
    let word = message.split_whitespace().next().unwrap_or("");
    match word {
        "swapwithmaster" => "Swap with the main window",
        "focusmaster" => "Go to the main window",
        "cyclenext" => "Next window",
        "cycleprev" => "Previous window",
        "swapnext" => "Swap with the next window",
        "swapprev" => "Swap with the previous window",
        "addmaster" => "One more main window",
        "removemaster" => "One main window fewer",
        "mfact" | "splitratio" => "Change how the space is split",
        "togglesplit" => "Split the other way",
        "swapsplit" => "Swap the two halves",
        "preselect" => "Pick where the next window goes",
        w if w.starts_with("orientation") => "Move the main window's side",
        _ => return format!("Layout: {message}"),
    }
    .into()
}

/// A global shortcut, `app:name`.
fn global(s: &str) -> String {
    match s.split_once(':') {
        Some((app, name)) if !app.is_empty() && !name.is_empty() => {
            let app = app.rsplit('.').next().unwrap_or(app);
            format!("{}: {}", app, name.replace(['_', '-'], " "))
        }
        _ => s.trim_matches(':').replace(['_', '-'], " "),
    }
}

/// A dispatcher of a hyprland.conf, from before Lua configs.
fn from_conf(name: &str, arg: &str) -> Does {
    let window = |label: &str| does("Windows", label);
    let sided = |stem: &str| match side_of(arg) {
        Some(s) => toward(stem, s),
        None => window(stem),
    };
    match name {
        "killactive" => window("Close the window"),
        "forcekillactive" => window("Force the window to quit"),
        "togglefloating" => window("Float or tile the window"),
        "fullscreen" if arg.starts_with('1') => window("Maximize the window"),
        "fullscreen" => window("Full screen"),
        "movefocus" => sided("Move focus"),
        "swapwindow" => sided("Swap the window"),
        "movewindow" if arg.is_empty() => window("Move a window by dragging"),
        "movewindow" if arg.starts_with("mon:") => {
            window(&format!("Move the window to monitor {}", &arg[4..]))
        }
        "movewindow" => sided("Move the window"),
        "resizewindow" => window("Resize a window by dragging"),
        "mouse" if arg.starts_with("resize") => window("Resize a window by dragging"),
        "mouse" => window("Move a window by dragging"),
        "resizeactive" => {
            let mut n = arg.split_whitespace().map(|n| n.parse::<f64>().unwrap_or(0.0));
            resized(n.next().unwrap_or(0.0), n.next().unwrap_or(0.0))
        }
        "workspace" | "focusworkspaceoncurrentmonitor" => to_workspace("Go to", arg, ""),
        "movetoworkspace" => to_workspace("Move the window to", arg, ""),
        "movetoworkspacesilent" => to_workspace("Move the window to", arg, ", and stay here"),
        "togglespecialworkspace" if arg.is_empty() => plain("toggle_special"),
        "togglespecialworkspace" => {
            does("Workspaces", format!("Show or hide the special workspace {arg}"))
        }
        "focusmonitor" => does("Workspaces", format!("Go to monitor {arg}")),
        "cyclenext" if arg.contains("prev") => window("Previous window"),
        "cyclenext" => window("Next window"),
        "togglegroup" => plain("toggle"),
        "changegroupactive" if arg.starts_with('b') => plain("prev"),
        "changegroupactive" => plain("next"),
        "centerwindow" => plain("center"),
        "layoutmsg" => window(&layout(arg)),
        "togglesplit" | "swapsplit" | "splitratio" => window(&layout(name)),
        "submap" if arg == "reset" => does("Other", "Back to the usual keys"),
        "submap" => does("Other", format!("Switch to the {arg} keys")),
        "global" => does("Apps", global(arg)),
        _ => plain(name),
    }
}

/// What a command does: one of the desktop's actions by whatever program,
/// or the app it opens.
fn command(c: &str) -> Does {
    use desktop_keys::Action;
    if let Some(action) = desktop_keys::recognize(c) {
        let group = match action.group() {
            "sound" | "screen" => "Sound and screen",
            _ => "Desktop",
        };
        return does(
            group,
            match action {
                Action::Launcher => "Open the launcher",
                Action::PowerMenu => "Open the power menu",
                Action::Notifications => "Open the notifications",
                a => a.label(),
            },
        );
    }
    let word = |w: &str| has_word(c, w);
    if word("systemctl") || word("loginctl") {
        for (verb, label) in [
            ("suspend", "Suspend"),
            ("hibernate", "Hibernate"),
            ("reboot", "Restart the computer"),
            ("poweroff", "Shut down"),
            ("terminate-user", "Log out"),
            ("terminate-session", "Log out"),
        ] {
            if word(verb) {
                return does("Desktop", label);
            }
        }
    }
    let words: Vec<&str> = c.split_whitespace().collect();
    match words.as_slice() {
        ["fsc", "type", ..] => return does("Desktop", "Type to the assistant"),
        ["fsc", "listen", ..] => return does("Desktop", "Talk to the assistant"),
        ["fsc", "look", ..] => return does("Desktop", "Show the assistant your screen"),
        ["fsc", rest @ ..] => return does("Desktop", format!("Assistant: {}", rest.join(" "))),
        ["hyprctl", "reload", ..] => return plain("reload_config"),
        ["hyprctl", "kill", ..] => return does("Windows", "Click a window to force it to quit"),
        ["hyprpicker", ..] => return does("Desktop", "Pick a color from the screen"),
        _ => {}
    }
    match program(c) {
        Some(p) => does("Apps", format!("Open {p}")),
        None => {
            let line = c.split('\n').next().unwrap_or(c).trim();
            let short: String = line.chars().take(48).collect();
            let more = if short.len() < line.len() { "\u{2026}" } else { "" };
            does("Apps", format!("Run {short}{more}"))
        }
    }
}

/// Terminals, which can run another program.
const TERMINALS: &[&str] = &[
    "kitty",
    "ghostty",
    "foot",
    "footclient",
    "alacritty",
    "wezterm",
    "konsole",
    "gnome-terminal",
    "xterm",
    "st",
    "rio",
    "ptyxis",
    "xfce4-terminal",
];

/// The program a command opens, by the name it is known by; none when it
/// is a script's worth of shell.
fn program(c: &str) -> Option<String> {
    // `[float] kitty`: rules for the window it opens.
    let mut rest = c.trim();
    if rest.starts_with('[') {
        rest = rest.split_once(']')?.1.trim();
    }
    if rest.contains(['|', ';', '`', '\n', '<']) || rest.contains("$(") || rest.contains("&&") {
        return None;
    }
    let base = |w: &str| {
        let w = w.trim_matches(|c| c == '"' || c == '\'');
        w.rsplit('/').next().unwrap_or(w).to_string()
    };
    let mut words = rest.split_whitespace().peekable();
    let first = loop {
        let w = words.next()?;
        let assignment = w.split_once('=').is_some_and(|(k, _)| {
            !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        if assignment {
            continue;
        }
        match base(w).as_str() {
            "exec" | "env" | "nohup" | "setsid" | "uwsm-app" | "app2unit" | "gtk-launch" | "--" => {
                continue
            }
            "uwsm" => {
                words.next_if(|w| *w == "app");
                while words.next_if(|w| w.starts_with('-')).is_some() {}
                continue;
            }
            "flatpak" => {
                words.next_if(|w| *w == "run");
                while words.next_if(|w| w.starts_with('-')).is_some() {}
                let id = base(words.next()?);
                return Some(id.rsplit('.').next().unwrap_or(&id).to_lowercase());
            }
            _ => break base(w),
        }
    };
    if ["pkill", "killall", "kill", "hyprctl", "sh", "bash", "echo", "notify-send", "sleep", "test"]
        .contains(&first.as_str())
    {
        return None;
    }
    if TERMINALS.contains(&first.as_str()) {
        let rest: Vec<&str> = words.collect();
        // What it runs, after the option that says so.
        let at = rest.iter().position(|w| ["-e", "-x", "--", "--command", "start"].contains(w));
        let inner = at.and_then(|i| rest[i + 1..].iter().find(|w| !w.starts_with('-')));
        if let Some(inner) = inner {
            let inner = base(inner);
            if !["sh", "bash", "fish", "zsh"].contains(&inner.as_str()) {
                return Some(inner);
            }
        }
        // kitty and foot take it without one; nothing but a program there.
        if let [only] = rest.as_slice() {
            if !only.starts_with('-') {
                return Some(base(only));
            }
        }
    }
    (!first.is_empty()).then_some(first)
}

/// What a function in the config does: what HyprWindowShade is asked in it,
/// the comment by it, or where it is.
fn function(file: &str, first: usize, last: usize) -> Does {
    let name = Path::new(file)
        .file_name()
        .map_or_else(|| file.to_string(), |n| n.to_string_lossy().into_owned());
    let text = std::fs::read_to_string(file).unwrap_or_default();
    function_in(&text, &name, first, last)
}

/// [`function`], from the file's text.
fn function_in(text: &str, name: &str, first: usize, last: usize) -> Does {
    let lines: Vec<&str> = text.lines().collect();
    let at = |n: usize| lines.get(n.wrapping_sub(1)).copied().unwrap_or("");
    // A comment at the end of the line, else one just above it.
    let beside = |l: &str| l.rsplit_once(" -- ").map(|(_, c)| c.trim().to_string());
    let above = at(first.wrapping_sub(1)).trim();
    let above = above.strip_prefix("--").map(str::trim).filter(|c| {
        // Not code that is commented out, a managed block's line or a rule.
        !c.is_empty()
            && !c.contains("hl.")
            && !c.starts_with(['[', '>', '<', '-', '='])
            && !c.ends_with("--")
            && c.len() <= 60
            // The end of a paragraph says little on its own.
            && !at(first.wrapping_sub(2)).trim().starts_with("--")
    });
    let last = last.min(lines.len());
    let body = lines.get(first.saturating_sub(1)..last).unwrap_or(&[]).join("\n");
    // hyprcustard's own, from the Keys page.
    if body.contains("hyprcustard:switch-") {
        return does("Desktop", "Window switcher");
    }
    let said = beside(at(first)).or_else(|| beside(at(last))).or(above.map(str::to_string));
    if let Some(said) = said.filter(|s| !s.is_empty()) {
        return does("Other", said.trim_end_matches('.').to_string());
    }
    for (call, label) in [
        ("togglewindowshader(", "Turn the window's shader on or off"),
        ("toggleclassshader(", "Turn an app's shader on or off"),
        ("togglelayershader(", "Turn a layer's shader on or off"),
        ("classshader(", "Set an app's shader"),
        ("layershader(", "Set a layer's shader"),
        ("reloadshaders(", "Read the shaders again"),
        ("bordershader(", "Turn the window's border shader on or off"),
        ("classbordershader(", "Set an app's border shader"),
        ("activebordershader(", "Set the focused window's border shader"),
        ("activewindowshader(", "Set the shader inside the focused window"),
    ] {
        if body.contains(&format!(".{call}")) {
            return does("Desktop", label);
        }
    }
    does("Other", format!("A function of your own ({name}, line {first})"))
}

// ---------------------------------------------------------------------------
// The list
// ---------------------------------------------------------------------------

/// One line of the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// The keys, each as it is named on a keyboard.
    pub keys: Vec<String>,
    /// What they do.
    pub label: String,
}

/// A heading and its lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    /// The heading.
    pub name: String,
    /// The lines.
    pub keys: Vec<Entry>,
}

/// The list the bar shows, from the keys Hyprland has.
pub fn list(live: &[Live]) -> Vec<Group> {
    struct Row<'a> {
        live: &'a Live,
        does: Does,
    }
    let pressed = |l: &Live| {
        live.iter().any(|o| {
            !o.release
                && o.mods == l.mods
                && o.key == l.key
                && o.code == l.code
                && o.submap == l.submap
        })
    };
    let mut rows: Vec<Row> = Vec::new();
    for l in live {
        // The let-go half of a key that does something when pressed.
        if l.release && pressed(l) {
            continue;
        }
        let does = explain(l);
        let again = rows.iter().any(|r| {
            r.does.label == does.label
                && r.live.submap == l.submap
                && key_names(r.live) == key_names(l)
        });
        if !again {
            rows.push(Row { live: l, does });
        }
    }

    let mut out: Vec<Group> = Vec::new();
    let mut add = |name: String, entry: Entry| match out.iter_mut().find(|g| g.name == name) {
        Some(g) => g.keys.push(entry),
        None => out.push(Group { name, keys: vec![entry] }),
    };
    let mut done = vec![false; rows.len()];
    for i in 0..rows.len() {
        if done[i] {
            continue;
        }
        let row = &rows[i];
        let heading = if row.live.submap.is_empty() {
            row.does.group.to_string()
        } else {
            format!("In the {} keys", row.live.submap)
        };
        // Its neighbors: the same thing by number or direction, with the
        // same keys held.
        let mut family: Vec<usize> = match &row.does.series {
            Some((stem, _)) => (i..rows.len())
                .filter(|&j| {
                    let r = &rows[j];
                    !done[j]
                        && r.live.mods == row.live.mods
                        && r.live.submap == row.live.submap
                        && r.does.series.as_ref().is_some_and(|(s, _)| s == stem)
                })
                .collect(),
            None => Vec::new(),
        };
        let step = |j: &usize| rows[*j].does.series.as_ref().map(|(_, s)| *s);
        family.sort_by_key(|j| match step(j) {
            Some(Step::Number(n)) => n,
            Some(Step::Side(n)) => n as i64,
            None => 0,
        });
        let key = |j: usize| key_name(&rows[j].live.key, rows[j].live.code);
        let together = match family.first().and_then(&step) {
            Some(Step::Number(first)) if family.len() >= 3 => {
                let run = family
                    .iter()
                    .enumerate()
                    .all(|(n, j)| step(j) == Some(Step::Number(first + n as i64)));
                run.then(|| {
                    let (a, b) = (family[0], family[family.len() - 1]);
                    let stem = row.does.series.as_ref().map(|(s, _)| s.as_str()).unwrap_or("");
                    let last = first + family.len() as i64 - 1;
                    // The number goes after the word, before what follows.
                    let label =
                        stem.replacen("workspace", &format!("workspaces {first} to {last}"), 1);
                    (format!("{} \u{2026} {}", key(a), key(b)), label)
                })
            }
            Some(Step::Side(_)) if family.len() == 4 => {
                let keys: Vec<String> = family.iter().map(|&j| key(j)).collect();
                let stem = row.does.series.as_ref().map(|(s, _)| s.clone()).unwrap_or_default();
                let arrows = keys == ["\u{2190}", "\u{2193}", "\u{2191}", "\u{2192}"];
                Some((if arrows { "Arrows".into() } else { keys.join(" ") }, stem))
            }
            _ => None,
        };
        match together {
            Some((keys, label)) => {
                for j in family {
                    done[j] = true;
                }
                let mut all = modifier_names(row.live.mods);
                all.push(keys);
                add(heading, Entry { keys: all, label });
            }
            None => {
                done[i] = true;
                add(heading, Entry { keys: key_names(row.live), label: row.does.label.clone() });
            }
        }
    }
    // The usual groups in their order, then the submaps'.
    out.sort_by_key(|g| GROUPS.iter().position(|n| *n == g.name).unwrap_or(GROUPS.len()));
    out
}

/// What custard-watch prints for [`FLAG`].
pub fn json() -> Result<String> {
    Ok(serde_json::to_string(&list(&read()?))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(mods: u32, key: &str, name: &str, values: Vec<Arg>) -> Live {
        Live {
            mods,
            key: key.into(),
            dispatcher: format!("HL.Dispatcher({name})"),
            values,
            ..Default::default()
        }
    }
    fn t(s: &str) -> Arg {
        Arg::Text(s.into())
    }
    fn run(c: &str) -> String {
        command(c).label
    }

    #[test]
    fn what_hyprland_answers_is_read() {
        let binds = r#"[
            {"modmask":64,"key":"RETURN","dispatcher":"HL.Dispatcher(exec_cmd)","arg":"7"},
            {"modmask":64,"key":"up","dispatcher":"function: 0x55","arg":"9"},
            {"modmask":64,"key":"left","dispatcher":"HL.Dispatcher(focus)","arg":"12"},
            {"modmask":0,"key":"","catch_all":true,"dispatcher":"HL.Dispatcher(no_op)","arg":"14"},
            {"modmask":64,"key":"C","dispatcher":"HL.Dispatcher(close)","arg":"15"}]"#;
        let asked = std::cell::RefCell::new(String::new());
        let live = read_with(&|args| {
            Ok(if args[0] == "binds" {
                binds.to_string()
            } else {
                *asked.borrow_mut() = args[1].to_string();
                "skitty\u{1f}-nil\u{1e}f@/c/hyprland.lua\u{1f}n20\u{1f}n22\u{1e}n3.0\u{1e}\
                 \u{1e}-nil\n"
                    .to_string()
            })
        })
        .unwrap();
        assert!(asked.borrow().contains("{7,9,12,14,15}"), "{}", asked.borrow());
        assert_eq!(live.len(), 4, "a catch-all is no key");
        assert_eq!(live[0].command(), Some("kitty"));
        assert_eq!(live[1].function, Some(("/c/hyprland.lua".into(), 20, 22)));
        assert_eq!(live[2].values, [Arg::Number(3.0)]);
        // In step with Hyprland's list past the one left out.
        assert_eq!(live[3].values, [Arg::Other]);
    }

    #[test]
    fn without_lua_to_ask_the_keys_are_still_there() {
        let live = read_with(&|args| match args[0] {
            "binds" => {
                Ok(r#"[{"modmask":64,"key":"C","dispatcher":"HL.Dispatcher(close)","arg":"9"},
                {"modmask":64,"key":"1","dispatcher":"HL.Dispatcher(focus)","arg":"12"}]"#
                    .into())
            }
            _ => Err(Error::other("no debug library")),
        })
        .unwrap();
        let labels: Vec<String> = live.iter().map(|l| explain(l).label).collect();
        assert_eq!(labels, ["Close the window", "Go to another window"]);
    }

    #[test]
    fn commands_are_named_by_the_program_they_open() {
        for (c, says) in [
            ("kitty", "Open kitty"),
            ("/usr/bin/firefox --new-window", "Open firefox"),
            ("kitty -e yazi", "Open yazi"),
            ("kitty --class bluetui -e bluetui", "Open bluetui"),
            ("kitty yazi", "Open yazi"),
            ("ghostty -e bash", "Open ghostty"),
            ("[float] GTK_THEME=x uwsm app -- nautilus", "Open nautilus"),
            ("flatpak run org.mozilla.Firefox", "Open firefox"),
            ("~/.config/hypr/scripts/gamemode.sh", "Open gamemode.sh"),
            ("pkill waybar || waybar", "Run pkill waybar || waybar"),
            ("systemctl poweroff", "Shut down"),
            ("fsc listen", "Talk to the assistant"),
            ("wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle", "Mute"),
            ("rofi -show drun", "Open the launcher"),
        ] {
            assert_eq!(run(c), says, "{c}");
        }
    }

    #[test]
    fn keys_by_number_or_direction_are_one_line() {
        let mut live = Vec::new();
        for i in 1..=10 {
            let k = (i % 10).to_string();
            live.push(key(64, &k, "focus", vec![t(&i.to_string())]));
            live.push(key(65, &k, "move", vec![t(&i.to_string()), Arg::Bool(true), Arg::Other]));
        }
        for (k, n) in [("left", 3.0), ("right", 1.0), ("up", 0.0), ("down", 2.0)] {
            live.push(key(64, k, "focus", vec![Arg::Number(n)]));
        }
        for (k, n) in [("H", 3.0), ("L", 1.0), ("K", 0.0), ("J", 2.0)] {
            live.push(key(65, k, "move", vec![Arg::Number(n), Arg::Other]));
        }
        // Two of four: each on its own.
        live.push(key(72, "left", "swap", vec![Arg::Number(3.0), Arg::Other]));
        live.push(key(72, "right", "swap", vec![Arg::Number(1.0), Arg::Other]));
        let groups = list(&live);
        let lines: Vec<(String, String)> = groups
            .iter()
            .flat_map(|g| g.keys.iter().map(|k| (k.keys.join(" "), k.label.clone())))
            .collect();
        let want = [
            ("Super Arrows", "Move focus"),
            ("Super Shift H J K L", "Move the window"),
            ("Super Alt \u{2190}", "Swap the window left"),
            ("Super Alt \u{2192}", "Swap the window right"),
            ("Super 1 \u{2026} 0", "Go to workspaces 1 to 10"),
            ("Super Shift 1 \u{2026} 0", "Move the window to workspaces 1 to 10, and stay here"),
        ];
        assert_eq!(lines, want.map(|(a, b)| (a.to_string(), b.to_string())));
        assert_eq!(groups[0].name, "Windows");
    }

    #[test]
    fn a_held_key_is_one_line_and_submaps_have_their_own() {
        let talk = key(65, "A", "exec_cmd", vec![t("fsc listen")]);
        let mut live = vec![
            talk.clone(),
            Live { release: true, values: vec![t("fsc release")], ..talk },
            key(64, "R", "submap", vec![t("resize")]),
            Live { submap: "resize".into(), ..key(0, "escape", "submap", vec![t("reset")]) },
        ];
        live[0].description = "Talk".into();
        let groups = list(&live);
        let names: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Desktop", "Other", "In the resize keys"]);
        assert_eq!(groups[0].keys.len(), 1);
        assert_eq!(groups[0].keys[0].label, "Talk", "its own description first");
    }

    #[test]
    fn functions_go_by_their_comment_or_their_shader() {
        let text = "-- Keys\n\
                    hl.bind(\"A\", function()\n\
                    end)\n\
                    \n\
                    hl.bind(\"B\", function() -- Night mode\n\
                    end)\n\
                    -- Show the frame rate.\n\
                    hl.bind(\"C\", function()\n\
                    end)\n\
                    -- hl.bind(\"Z\", x)\n\
                    hl.bind(\"D\", function()\n    hws.togglelayershader(\"x\", y)\nend)\n\
                    hl.bind(\"E\", function()\nend)\n";
        let of = |a, b| function_in(text, "hyprland.lua", a, b).label;
        assert_eq!(of(5, 6), "Night mode");
        assert_eq!(of(8, 9), "Show the frame rate");
        assert_eq!(of(11, 13), "Turn a layer's shader on or off");
        assert_eq!(of(14, 15), "A function of your own (hyprland.lua, line 14)");
        assert_eq!(
            function_in("", "x.lua", 400, 900).label,
            "A function of your own (x.lua, line 400)"
        );
    }

    #[test]
    fn a_conf_is_read_by_its_dispatchers() {
        let conf = |name: &str, arg: &str| {
            explain(&Live { dispatcher: name.into(), arg: arg.into(), ..Default::default() }).label
        };
        assert_eq!(conf("exec", "kitty"), "Open kitty");
        assert_eq!(conf("killactive", ""), "Close the window");
        assert_eq!(conf("movefocus", "l"), "Move focus left");
        assert_eq!(conf("workspace", "e+1"), "Go to the next workspace");
        assert_eq!(
            conf("movetoworkspacesilent", "3"),
            "Move the window to workspace 3, and stay here"
        );
        assert_eq!(conf("resizeactive", "-10 0"), "Make the window narrower");
        assert_eq!(conf("somethingnew", ""), "Somethingnew");
    }

    #[test]
    fn keys_are_named_as_they_are_printed() {
        let of = |mods, k: &str, code| {
            key_names(&Live { mods, key: k.into(), code, ..Default::default() }).join(" ")
        };
        assert_eq!(of(69, "return", 0), "Super Ctrl Shift Enter");
        assert_eq!(of(64, "slash", 0), "Super /");
        assert_eq!(of(64, "", 10), "Super 1");
        assert_eq!(of(64, "Super_L", 0), "Super");
        assert_eq!(of(0, "XF86AudioRaiseVolume", 0), "Volume up key");
        assert_eq!(of(0, "XF86Launch1", 0), "Launch1 key");
        assert_eq!(split_key("SUPER + SHIFT + s"), Some((65, "s".into())));
        assert_eq!(split_key("SUPER"), None);
    }
}
