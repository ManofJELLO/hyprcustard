//! Title bars on windows, drawn by the hyprbars plugin.
//!
//! hyprbars is one of hyprwm's own plugins, from the `hyprland-plugins`
//! repository. Its options are ordinary `plugin.hyprbars.*` config keys, so
//! the Title bars page sets them through the look block like any other
//! option (see [`crate::look`]). Its buttons are not options: each is an
//! `hl.plugin.hyprbars.add_button({...})` call, and the plugin only forgets
//! them when the config is re-read. They are kept here, as a list.
//!
//! Everything written for the plugin sits behind
//! `if hl.plugin and hl.plugin.hyprbars then`. A plugin loads after the
//! config is first read (hyprpm loads it at session start), and until then
//! Hyprland calls `plugin.hyprbars.*` an unknown key and puts an error
//! banner over the screen. On loading, hyprbars has Hyprland read the config
//! again, and the guarded lines take effect then.

use std::path::{Path, PathBuf};

use material_colors::color::Rgb;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::colors::hyprtoolkit::{self as toolkit, Look as AppLook};
use crate::colors::scheme;
use crate::look::{hypr_color, LookValue};
use crate::model::lua_quote;

/// The plugin's name, as hyprpm and `hyprctl plugin list` give it.
pub const PLUGIN: &str = "hyprbars";

/// Where hyprpm installs it from.
pub const REPO_URL: &str = "https://github.com/hyprwm/hyprland-plugins";

/// The repository's name in hyprpm, which `hyprpm remove` would take — and
/// which would take hyprwm's other plugins with it.
pub const REPO_NAME: &str = "hyprland-plugins";

/// Loads the plugins hyprpm has enabled at login, for a config with nothing
/// else doing it. Written to the file only: run live, it would reload every
/// plugin.
pub const LOADER: &str = "-- Load the plugins hyprpm has enabled, hyprbars among them, at login.\n\
                          hl.on(\"hyprland.start\", function()\n    \
                          hl.exec_cmd(\"hyprpm reload\")\nend)\n";

/// What the page hands the preview in place of a shader's path, to ask for
/// title bars instead.
pub const PREVIEW: &str = "hyprbars:titlebars";

/// The Lua test that the plugin is loaded.
pub const GUARD: &str = "if hl.plugin and hl.plugin.hyprbars then";

/// One button on the bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Button {
    /// Its circle's color, as `#aarrggbb`.
    pub bg: String,
    /// The icon's color, as `#aarrggbb`.
    pub fg: String,
    /// Diameter in pixels.
    pub size: i64,
    /// Text drawn on it, in the bar's font: a letter, a symbol, or a Nerd
    /// Font glyph.
    pub icon: String,
    /// The command a click runs. The plugin focuses the window first, so a
    /// dispatcher acting on the active window acts on this one.
    pub action: String,
}

impl Button {
    /// The `add_button` call, without the guard.
    pub fn lua(&self) -> String {
        format!(
            "hl.plugin.hyprbars.add_button({{ bg_color = {}, fg_color = {}, size = {}, icon = {}, \
             action = {} }})",
            lua_quote(&hypr_color(&self.bg)),
            lua_quote(&hypr_color(&self.fg)),
            self.size,
            lua_quote(&self.icon),
            lua_quote(&self.action),
        )
    }

    /// Check a button the page sent before keeping it.
    pub fn from_json(value: &Value) -> crate::error::Result<Button> {
        let text = |k: &str| value.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let color = |k: &str| -> crate::error::Result<String> {
            crate::look::parse_color(&text(k)).map_err(|_| {
                crate::error::Error::other(format!("the button's {k} color is not a color"))
            })
        };
        let size = value.get("size").and_then(Value::as_f64).unwrap_or(14.0).round() as i64;
        Ok(Button {
            bg: color("bg")?,
            fg: color("fg")?,
            size: size.clamp(4, 64),
            icon: text("icon"),
            action: text("action"),
        })
    }

    /// The button as the page edits it.
    pub fn to_json(&self) -> Value {
        json!({
            "bg": self.bg,
            "fg": self.fg,
            "size": self.size,
            "icon": self.icon,
            "action": self.action,
            "actionName": action_named(&self.action).unwrap_or("custom"),
        })
    }
}

/// What a button can do, by name, and the command for it.
///
/// `hyprctl dispatch` takes Lua under a Lua config. These were each tried on
/// Hyprland 0.57.2.
pub const ACTIONS: &[(&str, &str, &str)] = &[
    ("close", "Close", "hyprctl dispatch 'hl.dsp.window.close()'"),
    (
        "maximize",
        "Maximize",
        "hyprctl dispatch 'hl.dsp.window.fullscreen({ mode = \"maximized\", action = \"toggle\" })'",
    ),
    (
        "fullscreen",
        "Fullscreen",
        "hyprctl dispatch 'hl.dsp.window.fullscreen({ mode = \"fullscreen\", action = \"toggle\" })'",
    ),
    ("float", "Float or tile", "hyprctl dispatch 'hl.dsp.window.float({ action = \"toggle\" })'"),
    ("pin", "Pin on every workspace", "hyprctl dispatch 'hl.dsp.window.pin()'"),
    (
        "minimize",
        "Hide away",
        "hyprctl dispatch 'hl.dsp.window.move({ workspace = \"special:minimized\", follow = false })'",
    ),
];

/// The name of the action `command` runs, when it is one of [`ACTIONS`].
pub fn action_named(command: &str) -> Option<&'static str> {
    ACTIONS.iter().find(|(_, _, c)| *c == command.trim()).map(|(n, _, _)| *n)
}

/// The file the title bars in the app's style are written to, beside
/// hyprland.lua. The look block loads it ahead of its own settings, so
/// anything set on the page wins over the style. The app rewrites it when
/// the style, the theme or the scheme changes.
pub const STYLE_FILE: &str = "hyprcustard-titlebars.lua";

/// The global the style file sets. The colors file leaves the bar's colors
/// to the style while it is set, wherever the two lines are. Each reload
/// starts Lua afresh, so it is never left over.
pub const STYLED: &str = "hyprcustard_titlebars";

/// Set to false ahead of the style file when the page sets the buttons, so
/// the style's are left out and none is drawn twice.
pub const STYLE_BUTTONS: &str = "hyprcustard_titlebar_buttons";

/// Title bars only on floating windows: a tiled window gets none. Hyprland
/// checks the rule again when a window floats or tiles, so the bar comes and
/// goes with it.
pub const FLOATING_ONLY: &str = "-- Title bars on floating windows only.\n\
                                 if hl.plugin and hl.plugin.hyprbars then\n    \
                                 hl.window_rule({ match = { float = false }, [\"hyprbars:no_bar\"] = true })\n\
                                 end\n";

/// The family of the app's own font for the buttons' marks. hyprbars draws a
/// button's icon as text in the bar's font and can show no picture, so the
/// marks the bar draws in QML reach it as glyphs: the crunchbang's hash for
/// close, a diamond parted across the middle for maximize, and Hyprland's
/// drop for float. `scripts/marks-font.py` draws them.
pub const MARKS_FAMILY: &str = "Hyprcustard Marks";

const MARKS_FONT: &[u8] = include_bytes!("../fonts/HyprcustardMarks.ttf");
const MARKS_FILE: &str = "HyprcustardMarks.ttf";

/// Close, maximize and float: each mark, as the Lua escape that writes it,
/// and the plain stand-in a bar wears until Hyprland can draw the mark.
/// The marks sit in Supplementary Private Use Area-B, clear of Nerd Fonts.
pub const MARKS: [(&str, &str); 3] =
    [("\\u{100A01}", "×"), ("\\u{100A02}", "+"), ("\\u{100A03}", "◇")];

/// A button's size with a mark on it: hyprbars draws the icon at 0.62 of
/// the size, and 21 gives the 13 pixels the marks are drawn on, so at
/// scale 1 every edge lands on a pixel.
const MARK_BUTTON: i64 = 21;

/// A mark's character, from its Lua escape.
pub fn mark_char(escape: &str) -> char {
    let hex = escape.trim_start_matches("\\u{").trim_end_matches('}');
    u32::from_str_radix(hex, 16).ok().and_then(char::from_u32).unwrap_or('?')
}

/// The marks font, installed for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marks {
    /// The installed file.
    pub path: PathBuf,
    /// When it was written, in Unix seconds.
    pub since: i64,
}

impl Marks {
    /// Where the font goes: the user's own font folder, which fontconfig
    /// reads by default.
    pub fn path() -> PathBuf {
        crate::paths::data_home().join("fonts").join("hyprcustard").join(MARKS_FILE)
    }

    /// The font, when this version's is installed.
    pub fn installed() -> Option<Marks> {
        if cfg!(test) {
            return None;
        }
        Self::at(&Self::path())
    }

    fn at(path: &Path) -> Option<Marks> {
        if std::fs::read(path).ok()? != MARKS_FONT {
            return None;
        }
        let since = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs() as i64;
        Some(Marks { path: path.to_path_buf(), since })
    }

    /// Install the font unless this version's is there, and say where it is.
    /// fontconfig is asked to take note; a font folder it has not cached
    /// yet is read anyway when a program starts.
    pub fn install() -> Option<Marks> {
        if cfg!(test) {
            return None;
        }
        let path = Self::path();
        if let Some(m) = Self::at(&path) {
            return Some(m);
        }
        crate::paths::write_atomic_bytes(&path, MARKS_FONT).ok()?;
        if let Some(dir) = path.parent() {
            let _ = std::process::Command::new("fc-cache")
                .arg(dir)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        }
        Self::at(&path)
    }

    /// Take the font away again, and its folder when that is left empty.
    pub fn remove() {
        if cfg!(test) {
            return;
        }
        let path = Self::path();
        if std::fs::remove_file(&path).is_ok() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::remove_dir(dir);
            }
        }
    }

    /// Whether the running Hyprland can draw the marks: it reads the font
    /// folders once, as it starts, so only one started after the font was
    /// installed has them. Two seconds' grace for the boot time's rounding.
    pub fn live(&self) -> bool {
        compositor_started().is_some_and(|t| t > self.since + 2)
    }

    /// The style file's test of the same, run by Hyprland's Lua as it reads
    /// the file: when Hyprland itself started, from `/proc`, against when the
    /// font was installed. The start time is in clock ticks after boot, 100
    /// a second on Linux.
    fn lua_test(&self) -> String {
        format!(
            "-- The buttons' marks are drawn in the {MARKS_FAMILY} font, which Hyprland\n\
             -- sees only from its first start after the font was installed; until\n\
             -- then the buttons wear plain stand-ins.\n\
             local marks = (function()\n    \
             local ok, ready = pcall(function()\n        \
             local font = io.open({path})\n        \
             if not font then return false end\n        \
             font:close()\n        \
             local stat, own = io.open(\"/proc/stat\"), io.open(\"/proc/self/stat\")\n        \
             local boot = tonumber(stat:read(\"a\"):match(\"btime (%d+)\"))\n        \
             local fields = own:read(\"a\"):match(\"%) (.*)\")\n        \
             stat:close()\n        \
             own:close()\n        \
             local n = 0\n        \
             for field in fields:gmatch(\"%S+\") do\n            \
             n = n + 1\n            \
             if n == 20 then return boot + tonumber(field) / 100 > {since} end\n        \
             end\n        \
             return false\n    \
             end)\n    \
             return ok and ready\n\
             end)()\n",
            path = lua_quote(&self.path.to_string_lossy()),
            since = self.since + 2,
        )
    }
}

/// When the Hyprland this app runs under started, in Unix seconds. Read
/// once: it cannot change while the app runs.
fn compositor_started() -> Option<i64> {
    static STARTED: std::sync::OnceLock<Option<i64>> = std::sync::OnceLock::new();
    *STARTED.get_or_init(read_compositor_started)
}

fn read_compositor_started() -> Option<i64> {
    if cfg!(test) {
        return None;
    }
    let signature = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let pid = crate::hyprctl::instances().ok()?.into_iter().find(|i| i.instance == signature)?.pid;
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let ticks: i64 = stat.rsplit_once(") ")?.1.split_whitespace().nth(19)?.parse().ok()?;
    let boot: i64 = std::fs::read_to_string("/proc/stat")
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix("btime "))?
        .trim()
        .parse()
        .ok()?;
    Some(boot + ticks / 100)
}

/// `#aarrggbb`, as [`LookValue::Color`] holds a color.
fn argb(c: Rgb, alpha: f64) -> String {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{a:02x}{:02x}{:02x}{:02x}", c.red, c.green, c.blue)
}

/// The bar and its buttons in the app's style and colors, as the renders
/// the user chose them from:
///
/// - neumorphic: the bar in the window's own color, so a window reads as one
///   card; a quiet title in the middle, and buttons that are lit dots whose
///   icons show on hover;
/// - neubrutalism: the accent at full strength with a bold black title on
///   the left, and black buttons;
/// - acrylic: the bar see-through and blurred like the app's window, with
///   frosted buttons.
///
/// Every style joins the bar to its window and runs the border around both.
/// The window's own border, corners and shadow stay the user's.
///
/// With `marks`, the buttons carry the app's marks (see [`MARKS_FAMILY`]),
/// sized to draw them sharp, and the bar's font names the marks' font after
/// its own; without, the plain stand-ins.
pub fn styled(look: &AppLook, marks: bool) -> (Vec<(&'static str, LookValue)>, Vec<Button>) {
    use LookValue::{Bool, Color, Int, Text};
    let c = &look.colors;
    let dark = look.dark;
    let bg = toolkit::rgb(&c.bg);
    let fg = toolkit::rgb(&c.fg);
    let mut values: Vec<(&'static str, LookValue)> = vec![
        ("plugin.hyprbars.bar_part_of_window", Bool(true)),
        ("plugin.hyprbars.bar_precedence_over_border", Bool(true)),
    ];
    // Button faces and icons, close first.
    let (faces, icons, size): ([Rgb; 3], [Rgb; 3], i64);
    let mut face_alpha = 1.0;
    match look.style.as_str() {
        "neubrutalism" => {
            let ink = toolkit::shade(bg, toolkit::num("brutal", "ink_shade", dark));
            let bar = toolkit::pop(
                toolkit::rgb(&c.accent),
                toolkit::num("brutal", "pop_fill_luminance", dark),
            );
            values.extend([
                ("plugin.hyprbars.bar_height", Int(32)),
                ("plugin.hyprbars.bar_color", Color(argb(bar, 1.0))),
                ("plugin.hyprbars.col.text", Color(argb(ink, 1.0))),
                ("plugin.hyprbars.bar_text_size", Int(12)),
                ("plugin.hyprbars.bar_text_weight", Text("bold".into())),
                ("plugin.hyprbars.bar_text_align", Text("left".into())),
                ("plugin.hyprbars.bar_padding", Int(12)),
                ("plugin.hyprbars.bar_button_padding", Int(6)),
                ("plugin.hyprbars.bar_blur", Bool(false)),
                ("plugin.hyprbars.icon_on_hover", Bool(false)),
            ]);
            faces = [ink; 3];
            icons = [Rgb::new(255, 255, 255); 3];
            size = 17;
        }
        "acrylic" => {
            let tint = look.frost.clamp(0.3, 0.95) * toolkit::num("acrylic", "window_tint", dark);
            values.extend([
                ("plugin.hyprbars.bar_height", Int(30)),
                ("plugin.hyprbars.bar_color", Color(argb(bg, tint))),
                ("plugin.hyprbars.col.text", Color(argb(fg, 1.0))),
                ("plugin.hyprbars.bar_text_size", Int(11)),
                ("plugin.hyprbars.bar_text_weight", Text("normal".into())),
                ("plugin.hyprbars.bar_text_align", Text("center".into())),
                ("plugin.hyprbars.bar_padding", Int(12)),
                ("plugin.hyprbars.bar_button_padding", Int(7)),
                ("plugin.hyprbars.bar_blur", Bool(true)),
                ("plugin.hyprbars.icon_on_hover", Bool(false)),
            ]);
            // Frosted: white over the blur, as the app's rim.
            face_alpha = if dark { 0.2 } else { 0.55 };
            faces = [Rgb::new(255, 255, 255); 3];
            icons = [fg; 3];
            size = 15;
        }
        _ => {
            // The lit edge of a raised shape, laid over the background.
            let lit = toolkit::shade(bg, toolkit::num("neu", "shadow_light_shade", dark));
            let face = scheme::mix(lit, bg, toolkit::num("neu", "shadow_light_alpha", dark) * 0.25);
            values.extend([
                ("plugin.hyprbars.bar_height", Int(30)),
                ("plugin.hyprbars.bar_color", Color(argb(bg, 1.0))),
                ("plugin.hyprbars.col.text", Color(argb(toolkit::rgb(&c.fg_dim), 1.0))),
                ("plugin.hyprbars.bar_text_size", Int(11)),
                ("plugin.hyprbars.bar_text_weight", Text("normal".into())),
                ("plugin.hyprbars.bar_text_align", Text("center".into())),
                ("plugin.hyprbars.bar_padding", Int(12)),
                ("plugin.hyprbars.bar_button_padding", Int(7)),
                ("plugin.hyprbars.bar_blur", Bool(false)),
                ("plugin.hyprbars.icon_on_hover", Bool(true)),
            ]);
            faces = [face; 3];
            icons = [toolkit::rgb(&c.error), fg, fg];
            size = 14;
        }
    }
    let font = look.font.as_deref().map(str::trim).filter(|f| !f.is_empty());
    match (font, marks) {
        // Pango takes a family list and draws each character in the first
        // that has it, so titles stay in their font. hyprbars' own default
        // is Sans.
        (f, true) => values.push((
            "plugin.hyprbars.bar_text_font",
            Text(format!("{}, {MARKS_FAMILY}", f.unwrap_or("Sans"))),
        )),
        (Some(f), false) => values.push(("plugin.hyprbars.bar_text_font", Text(f.to_string()))),
        (None, false) => {}
    }
    let buttons = starter()
        .into_iter()
        .zip(faces.iter().zip(icons.iter()))
        .zip(MARKS)
        .map(|((b, (face, icon)), (mark, plain))| Button {
            bg: argb(*face, face_alpha),
            fg: argb(*icon, 1.0),
            size: if marks { MARK_BUTTON } else { size },
            icon: if marks { mark_char(mark).to_string() } else { plain.to_string() },
            ..b
        })
        .collect();
    (values, buttons)
}

/// The style file's text: the options, then the buttons unless the page
/// sets its own, all behind the plugin check. With the marks font
/// installed, the file itself checks, each time Hyprland reads it, whether
/// Hyprland can draw the marks yet, and the buttons wear the stand-ins until
/// it can: a session started before the font was installed never sees it.
pub fn style_file(look: &AppLook, marks: Option<&Marks>) -> String {
    let (values, buttons) = styled(look, marks.is_some());
    let mut out = format!(
        "-- Title bars in hyprcustard's look: the {} style, in the colors of {}.\n\
         -- Rewritten when the style, the theme or the scheme changes, so change\n\
         -- them in hyprcustard. Settings made on its Title bars page win over these.\n",
        look.style,
        look.name.replace('\n', " ")
    );
    out.push_str(&format!("{STYLED} = true\n"));
    if let Some(m) = marks {
        out.push_str(&m.lua_test());
    }
    out.push_str(GUARD);
    out.push('\n');
    let refs: Vec<(&str, &LookValue)> = values.iter().map(|(k, v)| (*k, v)).collect();
    for line in crate::look::plain_config_call(&refs).lines() {
        out.push_str("    ");
        out.push_str(line);
        out.push('\n');
    }
    out.push_str(&format!("    if {STYLE_BUTTONS} ~= false then\n"));
    for (b, (mark, plain)) in buttons.iter().zip(MARKS) {
        let mut line = b.lua();
        if marks.is_some() {
            line = line.replacen(
                &format!("icon = {}", lua_quote(&b.icon)),
                &format!("icon = marks and \"{mark}\" or {}", lua_quote(plain)),
                1,
            );
        }
        out.push_str("        ");
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("    end\nend\n");
    out
}

/// The look block's lines loading the style file; `own_buttons` when the
/// page sets the buttons.
pub fn style_line(file: &Path, own_buttons: bool) -> String {
    let mut out =
        String::from("-- Title bars in the app's style, from a file the app keeps up to date.\n");
    if own_buttons {
        out.push_str(&format!("{STYLE_BUTTONS} = false\n"));
    }
    out.push_str(&format!(
        "pcall(dofile, {})  -- hyprcustard title bars\n",
        lua_quote(&file.to_string_lossy())
    ));
    out
}

/// The usual three, for someone starting from nothing: close, maximize, and
/// float, from the edge inward.
pub fn starter() -> Vec<Button> {
    let button = |bg: &str, icon: &str, name: &str| Button {
        bg: bg.to_string(),
        fg: "#ff1e1e1e".to_string(),
        size: 14,
        icon: icon.to_string(),
        action: ACTIONS
            .iter()
            .find(|(n, _, _)| *n == name)
            .map(|(_, _, c)| c.to_string())
            .unwrap_or_default(),
    };
    vec![
        button("#ffe06c75", "×", "close"),
        button("#ff98c379", "+", "maximize"),
        button("#ffe5c07b", "◇", "float"),
    ]
}

/// The buttons as they go into the look block: one guarded section, or
/// nothing for an empty list.
pub fn buttons_lua(buttons: &[Button]) -> String {
    if buttons.is_empty() {
        return String::new();
    }
    let mut out = String::from(
        "-- hyprbars' buttons, from the edge of the bar inward. Added once the plugin\n\
         -- has loaded: it re-reads this file then.\n",
    );
    out.push_str(GUARD);
    out.push('\n');
    for b in buttons {
        out.push_str("    ");
        out.push_str(&b.lua());
        out.push('\n');
    }
    out.push_str("end\n");
    out
}

/// Whether a config runs `hyprpm reload` at login, the app's
/// HyprWindowShade block included: that is what loads the plugins hyprpm has
/// enabled, hyprbars among them. Only inside an `hl.on("hyprland.start", …)`
/// counts; one bound to a key, say, does not run by itself.
pub fn runs_hyprpm(document: &str) -> bool {
    let code = crate::import::strip_comments(document);
    let spans = start_handlers(&code);
    code.match_indices("hyprpm reload")
        .any(|(at, _)| spans.iter().any(|(a, b)| (*a..*b).contains(&at)))
}

/// The bodies of `hl.on("hyprland.start", function … end)` in `code`, which
/// has its comments blanked: from `function` to its `end`, found by counting
/// the words that open a block (`function`, `if`, `do`) against `end`,
/// outside strings.
fn start_handlers(code: &str) -> Vec<(usize, usize)> {
    let b = code.as_bytes();
    let word = |at: usize, w: &str| {
        code[at..].starts_with(w)
            && (at == 0 || !(b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_'))
            && b.get(at + w.len()).is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'_'))
    };
    let mut out = Vec::new();
    for (on, _) in code.match_indices("hl.on") {
        let rest = code[on + 5..].trim_start();
        let Some(rest) = rest.strip_prefix('(') else { continue };
        let rest = rest.trim_start();
        if !(rest.starts_with("\"hyprland.start\"") || rest.starts_with("'hyprland.start'")) {
            continue;
        }
        let Some(f) = code[on..].find("function").map(|i| on + i) else { continue };
        let (mut depth, mut i, mut quote) = (0i32, f, None::<u8>);
        while i < b.len() {
            let c = b[i];
            if let Some(q) = quote {
                if c == b'\\' {
                    i += 1;
                } else if c == q {
                    quote = None;
                }
            } else if c == b'"' || c == b'\'' {
                quote = Some(c);
            } else if word(i, "function") || word(i, "if") || word(i, "do") {
                depth += 1;
            } else if word(i, "end") {
                depth -= 1;
                if depth == 0 {
                    out.push((f, i));
                    break;
                }
            }
            i += 1;
        }
    }
    out
}

/// One `add_button` call in the user's own config.
#[derive(Debug, Clone, PartialEq)]
pub struct HandButton {
    /// The call as written.
    pub text: String,
    /// Its first line, counting from 1.
    pub line: usize,
    /// The button, when everything in the call is a literal the app can
    /// read; `None` for one built from variables, say.
    pub button: Option<Button>,
    /// Whether Save can comment it out: it has its lines to itself, or a
    /// line of its own inside a plugin check.
    pub movable: bool,
    /// The file it is in, from the config's folder: empty for
    /// `hyprland.lua` itself. Set by [`crate::config_tree::Tree::gather`].
    pub file: String,
}

impl HandButton {
    /// As the page lists it.
    pub fn view(&self) -> Value {
        json!({
            "line": self.line,
            "file": self.file,
            "text": self.text,
            "button": self.button.as_ref().map(Button::to_json),
            "movable": self.movable,
        })
    }
}

/// The user's own `add_button` calls, outside the app's blocks and comments,
/// in file order.
pub fn hand_buttons(document: &str) -> Vec<HandButton> {
    let outside = crate::rules::outside_blocks(document);
    let code = crate::import::strip_comments(&outside);
    crate::import::call_spans(&code, "hl.plugin.hyprbars.add_button")
        .into_iter()
        .map(|(at, end)| {
            let text = document[at..end].to_string();
            let line = document[..at].matches('\n').count() + 1;
            let button = code[at..end]
                .find('{')
                .and_then(|open| {
                    let body = &code[at + open..end];
                    let close = body.rfind('}')?;
                    crate::rules::literal_table_json(&body[1..close])
                })
                .and_then(|v| hand_button(&v));
            let movable = take_button(document, &text).is_some();
            HandButton { text, line, button, movable, file: String::new() }
        })
        .collect()
}

/// `document` with the user's button call `text` commented out, marked, the
/// way [`crate::rules::comment_out`] does a call with its lines to itself.
/// A call on one line inside its own plugin check, `if … then <calls> end`,
/// takes the whole line with it. `None` when it is not found as live code,
/// or shares its line with something else.
pub fn take_button(document: &str, text: &str) -> Option<String> {
    if let Some(next) = crate::rules::comment_out(document, text) {
        return Some(next);
    }
    let outside = crate::rules::outside_blocks(document);
    let code = crate::import::strip_comments(&outside);
    let mut from = 0;
    while let Some(rel) = document[from..].find(text) {
        let at = from + rel;
        from = at + text.len();
        if code.get(at..at + 3) != Some("hl.") {
            continue;
        }
        let start = document[..at].rfind('\n').map_or(0, |i| i + 1);
        let end = document[at..].find('\n').map_or(document.len(), |i| at + i);
        // The line's code with its button calls taken out has to be a bare
        // `if … then end`.
        let line = &code[start..end];
        let mut rest = String::new();
        let mut last = 0;
        for (a, b) in crate::import::call_spans(line, "hl.plugin.hyprbars.add_button") {
            rest.push_str(&line[last..a]);
            last = b;
        }
        rest.push_str(&line[last..]);
        let words: Vec<&str> = rest.split_whitespace().collect();
        let guarded = words.first() == Some(&"if")
            && words.last() == Some(&"end")
            && words.get(words.len().saturating_sub(2)) == Some(&"then");
        if !guarded {
            continue;
        }
        let indent: String = document[start..].chars().take_while(|c| c.is_whitespace()).collect();
        let mut out = String::with_capacity(document.len() + 80);
        out.push_str(&document[..start]);
        out.push_str(&format!("{indent}-- Moved into the HyprCustard look block:\n"));
        out.push_str(&format!("-- {}\n", &document[start..end]));
        if end < document.len() {
            out.push_str(&document[end + 1..]);
        }
        return Some(out);
    }
    None
}

/// Whether the call `text` is still live code in `document`.
pub fn still_live(document: &str, text: &str) -> bool {
    let outside = crate::rules::outside_blocks(document);
    let code = crate::import::strip_comments(&outside);
    document.match_indices(text).any(|(at, _)| code.get(at..at + 3) == Some("hl."))
}

/// A button from the literal table of the user's own call.
fn hand_button(table: &Value) -> Option<Button> {
    let color = |k: &str| {
        table.get(k).and_then(Value::as_str).and_then(|s| crate::look::parse_color(s).ok())
    };
    Some(Button {
        bg: color("bg_color")?,
        // The plugin draws a missing icon color in the bar's text color; a
        // literal here is close enough to show and to move.
        fg: color("fg_color").unwrap_or_else(|| "#ffffffff".to_string()),
        size: table.get("size").and_then(Value::as_f64)?.round() as i64,
        icon: table.get("icon").and_then(Value::as_str)?.to_string(),
        action: table.get("action").and_then(Value::as_str)?.to_string(),
    })
}

/// The options and buttons the preview should draw with, as the guarded Lua
/// the preview instance runs. `values` is every option with a value to show.
pub fn preview_lua(values: &[(&str, &crate::look::LookValue)], buttons: &[Button]) -> String {
    let mut out = String::new();
    // The preview's own copy is not the user's config: write the options
    // straight, without splitting them out the way the look block does.
    out.push_str(GUARD);
    out.push('\n');
    if !values.is_empty() {
        for line in crate::look::plain_config_call(values).lines() {
            out.push_str("    ");
            out.push_str(line);
            out.push('\n');
        }
    }
    for b in buttons {
        out.push_str("    ");
        out.push_str(&b.lua());
        out.push('\n');
    }
    out.push_str("end\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guarded_button_line_is_taken_whole() {
        let doc = "x = 1\nif hl.plugin and hl.plugin.hyprbars then hl.plugin.hyprbars.add_button({ bg_color = \"rgb(ff4040)\", size = 10, icon = \"X\", action = \"x\" }) hl.plugin.hyprbars.add_button({ bg_color = \"rgb(40ff40)\", size = 10, icon = \"Y\", action = \"y\" }) end\ny = 2\n";
        let hand = hand_buttons(doc);
        assert_eq!(hand.len(), 2);
        let next = take_button(doc, &hand[0].text).expect("taken");
        assert!(
            next.contains("-- Moved into the HyprCustard look block:\n-- if hl.plugin"),
            "{next}"
        );
        assert!(next.ends_with("y = 2\n"), "{next}");
        // The second went with the line.
        assert!(!still_live(&next, &hand[1].text));
        assert!(hand_buttons(&next).is_empty());
        // Sharing its line with other code, it is left alone.
        let shared =
            "if hl.plugin then hl.plugin.hyprbars.add_button({ icon = \"X\" }) foo() end\n";
        let h = hand_buttons(shared);
        assert!(take_button(shared, &h[0].text).is_none());
        assert!(still_live(shared, &h[0].text));
    }

    #[test]
    fn a_button_is_written_as_the_plugin_takes_it() {
        let b = &starter()[0];
        assert_eq!(
            b.lua(),
            "hl.plugin.hyprbars.add_button({ bg_color = \"rgba(e06c75ff)\", fg_color = \
             \"rgba(1e1e1eff)\", size = 14, icon = \"×\", action = \"hyprctl dispatch \
             'hl.dsp.window.close()'\" })"
        );
    }

    #[test]
    fn buttons_wait_for_the_plugin() {
        let lua = buttons_lua(&starter());
        assert!(lua.contains(GUARD), "{lua}");
        assert_eq!(lua.matches("add_button").count(), 3);
        assert!(lua.trim_end().ends_with("end"));
        assert_eq!(buttons_lua(&[]), "");
    }

    #[test]
    fn the_starter_buttons_run_named_actions() {
        let names: Vec<_> = starter().iter().map(|b| action_named(&b.action)).collect();
        assert_eq!(names, vec![Some("close"), Some("maximize"), Some("float")]);
        assert_eq!(action_named("notify-send hi"), None);
    }

    #[test]
    fn their_own_buttons_are_found_and_read() {
        let doc = "hl.config({ general = { gaps_in = 2 } })\n\
                   hl.plugin.hyprbars.add_button({\n    bg_color = \"rgb(ff4040)\",\n    \
                   fg_color = \"rgb(ffffff)\",\n    size = 10,\n    icon = \"X\",\n    \
                   action = \"hyprctl dispatch 'hl.dsp.window.close()'\",\n})\n\
                   -- hl.plugin.hyprbars.add_button({ bg_color = \"rgb(000000)\", size = 1, icon = \"\", action = \"\" })\n\
                   hl.plugin.hyprbars.add_button({ bg_color = c, fg_color = \"rgb(000000)\", size = 10, icon = \"_\", action = \"x\" })\n";
        let found = hand_buttons(doc);
        assert_eq!(found.len(), 2, "the commented-out one does not count: {found:?}");
        assert_eq!(found[0].line, 2);
        let b = found[0].button.as_ref().expect("all literals");
        assert_eq!(b.bg, "#ffff4040");
        assert_eq!(b.size, 10);
        assert_eq!(action_named(&b.action), Some("close"));
        assert_eq!(found[1].line, 10);
        assert!(found[1].button.is_none(), "a variable cannot be read");
    }

    #[test]
    fn hyprpm_at_login_is_found_only_in_live_code() {
        assert!(runs_hyprpm(
            "hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"hyprpm reload\")\nend)\n"
        ));
        assert!(!runs_hyprpm("-- hl.exec_cmd(\"hyprpm reload\")\n"));
        assert!(!runs_hyprpm("hl.config({})\n"));
        // Bound to a key, or loose at the top: not at login.
        assert!(!runs_hyprpm("hl.bind(\"SUPER + R\", hl.dsp.exec_cmd(\"hyprpm reload -n\"))\n"));
        assert!(!runs_hyprpm(
            "hl.on('workspace.active', function() hl.exec_cmd('hyprpm reload') end)\n"
        ));
        assert!(runs_hyprpm(
            "hl.on('hyprland.start', function() hl.exec_cmd('hyprpm reload -n') end)\n"
        ));
    }

    fn app_look(style: &str) -> AppLook {
        let mut look = AppLook::plain(&crate::colors::named::builtins()[0].scheme());
        look.style = style.into();
        look
    }

    #[test]
    fn each_style_gives_the_bar_its_own_look() {
        let value = |values: &[(&str, LookValue)], key: &str| {
            values.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()).expect(key)
        };
        let (neu, neu_buttons) = styled(&app_look("neumorphic"), false);
        let (brutal, brutal_buttons) = styled(&app_look("neubrutalism"), false);
        let (acrylic, _) = styled(&app_look("acrylic"), false);
        let look = app_look("neumorphic");
        // Neumorphic: the bar is the window's own color, icons on hover.
        assert_eq!(
            value(&neu, "plugin.hyprbars.bar_color"),
            LookValue::Color(format!("#ff{}", look.colors.bg.trim_start_matches('#')))
        );
        assert_eq!(value(&neu, "plugin.hyprbars.icon_on_hover"), LookValue::Bool(true));
        // Neubrutalism: black ink on the accent, bold, on the left.
        assert_eq!(
            value(&brutal, "plugin.hyprbars.col.text"),
            LookValue::Color("#ff000000".into())
        );
        assert_eq!(
            value(&brutal, "plugin.hyprbars.bar_text_align"),
            LookValue::Text("left".into())
        );
        assert!(brutal_buttons.iter().all(|b| b.bg == "#ff000000" && b.size == 17));
        // Acrylic: see-through and blurred.
        assert_eq!(value(&acrylic, "plugin.hyprbars.bar_blur"), LookValue::Bool(true));
        let LookValue::Color(bar) = value(&acrylic, "plugin.hyprbars.bar_color") else { panic!() };
        assert!(!bar.starts_with("#ff"), "{bar}");
        // Every style joins the bar to the window, and keeps the usual three.
        for values in [&neu, &brutal, &acrylic] {
            assert_eq!(value(values, "plugin.hyprbars.bar_part_of_window"), LookValue::Bool(true));
        }
        let names: Vec<_> = neu_buttons.iter().map(|b| action_named(&b.action)).collect();
        assert_eq!(names, vec![Some("close"), Some("maximize"), Some("float")]);
    }

    #[test]
    fn the_style_file_waits_for_the_plugin_and_can_leave_its_buttons_out() {
        let text = style_file(&app_look("neubrutalism"), None);
        let guard = text.find(GUARD).expect(&text);
        assert!(text[..guard].contains("hyprcustard_titlebars = true"), "{text}");
        assert!(text.contains("bar_text_weight = \"bold\""), "{text}");
        let skip = text.find("if hyprcustard_titlebar_buttons ~= false then").expect(&text);
        assert_eq!(text[skip..].matches("add_button").count(), 3);
        assert!(text.ends_with("    end\nend\n"), "{text}");

        let path = Path::new("/home/u/.config/hypr/hyprcustard-titlebars.lua");
        let theirs = style_line(path, false);
        assert!(
            theirs.contains("pcall(dofile, \"/home/u/.config/hypr/hyprcustard-titlebars.lua\")")
        );
        assert!(!theirs.contains("= false"));
        assert!(style_line(path, true).contains("hyprcustard_titlebar_buttons = false\npcall"));
    }

    #[test]
    fn with_the_marks_the_buttons_wear_them_once_hyprland_can_draw_them() {
        let mut look = app_look("neubrutalism");
        look.font = Some("Their Font".into());
        let (values, buttons) = styled(&look, true);
        let font = values.iter().find(|(k, _)| *k == "plugin.hyprbars.bar_text_font");
        assert_eq!(font.unwrap().1, LookValue::Text("Their Font, Hyprcustard Marks".into()));
        let icons: Vec<_> = buttons.iter().map(|b| b.icon.clone()).collect();
        assert_eq!(icons, vec!["\u{100A01}", "\u{100A02}", "\u{100A03}"]);
        assert!(buttons.iter().all(|b| b.size == 21), "drawn on 13 pixels");
        // No font of their own: hyprbars' default goes first.
        let (values, _) = styled(&app_look("neumorphic"), true);
        assert!(values.contains(&(
            "plugin.hyprbars.bar_text_font",
            LookValue::Text("Sans, Hyprcustard Marks".into())
        )));
        let (_, plain) = styled(&look, false);
        assert_eq!(plain[0].icon, "×");

        let marks = Marks { path: "/home/u/.local/share/fonts/m.ttf".into(), since: 1000 };
        let text = style_file(&look, Some(&marks));
        let test = text.find("local marks = (function()").expect(&text);
        assert!(test < text.find(GUARD).unwrap(), "{text}");
        assert!(text.contains("io.open(\"/home/u/.local/share/fonts/m.ttf\")"), "{text}");
        assert!(text.contains("> 1002 end"), "{text}");
        assert!(text.contains("icon = marks and \"\\u{100A01}\" or \"×\","), "{text}");
        assert!(text.contains("icon = marks and \"\\u{100A03}\" or \"◇\","), "{text}");
        assert_eq!(text.matches("icon = marks and").count(), 3);
        // Without the font, nothing of the marks.
        assert!(!style_file(&look, None).contains("marks"));
    }

    #[test]
    fn the_marks_font_is_a_truetype_font_with_its_name() {
        assert_eq!(&MARKS_FONT[..4], &[0, 1, 0, 0]);
        let utf16: Vec<u8> = MARKS_FAMILY.encode_utf16().flat_map(|u| u.to_be_bytes()).collect();
        assert!(MARKS_FONT.windows(utf16.len()).any(|w| w == utf16.as_slice()));
    }

    #[test]
    fn the_look_block_loads_the_style_before_its_own_settings() {
        let mut look = crate::look::Look::default();
        look.values.insert("plugin.hyprbars.bar_height".into(), LookValue::Int(40));
        look.bars_style_file = Some("/c/hyprcustard-titlebars.lua".into());
        look.bars_floating_only = true;
        let lua = look.lua();
        let style = lua.find("pcall(dofile, \"/c/hyprcustard-titlebars.lua\")").expect(&lua);
        let own = lua.find("bar_height = 40").expect(&lua);
        assert!(style < own, "what is set here wins: {lua}");
        assert!(lua.contains(
            "hl.window_rule({ match = { float = false }, [\"hyprbars:no_bar\"] = true })"
        ));
        assert_eq!(look.len(), 3);
        let back: crate::look::Look =
            serde_json::from_str(&serde_json::to_string(&look).unwrap()).unwrap();
        assert_eq!(back, look);
        // Neither is written when off.
        let plain = crate::look::Look::default();
        assert!(plain.is_empty());
        assert!(!serde_json::to_string(&plain).unwrap().contains("bars_"));
    }

    #[test]
    fn a_button_from_the_page_is_checked() {
        let ok = Button::from_json(&json!({
            "bg": "#ff112233", "fg": "ffffffff", "size": 99, "icon": "x", "action": "true"
        }))
        .unwrap();
        assert_eq!(ok.size, 64, "clamped");
        assert_eq!(ok.fg, "#ffffffff");
        assert!(Button::from_json(&json!({ "bg": "nope", "fg": "#fff" })).is_err());
    }
}
