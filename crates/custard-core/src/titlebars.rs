//! Title bars on windows, drawn by CustardBars, the app's own plugin.
//!
//! CustardBars lives in the HyprWindowShade repository, beside the shader
//! plugin, and began as hyprwm's hyprbars: its options are ordinary
//! `plugin.custardbars.*` config keys, so the Title bars page sets them
//! through the look block like any other option (see [`crate::look`]). Its
//! buttons are not options: each is an `hl.plugin.custardbars.add_button`
//! call, and the plugin only forgets them when the config is re-read. They
//! are kept here, as a list.
//!
//! Everything written for the plugin sits behind
//! `if hl.plugin and hl.plugin.custardbars then`. A plugin loads after the
//! config is first read (hyprpm loads it at session start), and until then
//! Hyprland calls `plugin.custardbars.*` an unknown key and puts an error
//! banner over the screen. On loading, the plugin has Hyprland read the
//! config again, and the guarded lines take effect then.
//!
//! hyprbars, which the app drew bars with before, is left behind: a look
//! block that set it is moved over as it is read (see
//! [`crate::look::Look::migrate`]), and buttons written for it by hand can be
//! brought onto the page.

use std::path::{Path, PathBuf};

use material_colors::color::Rgb;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::colors::hyprtoolkit::{self as toolkit, Look as AppLook};
use crate::look::{hypr_color, LookValue};
use crate::model::lua_quote;

/// The plugin's name, as hyprpm and `hyprctl plugin list` give it.
pub const PLUGIN: &str = "CustardBars";

/// Where hyprpm installs it from: HyprWindowShade's repository, which holds
/// both plugins.
pub const REPO_URL: &str = "https://github.com/ManofJELLO/HyprWindowShade";

/// The repository's name in hyprpm, which `hyprpm remove` would take — and
/// which would take the shader plugin with it.
pub const REPO_NAME: &str = "HyprWindowShade";

/// The plugin the app drew title bars with before, whose bars would be drawn
/// over CustardBars' while it is still loaded.
pub const OLD_PLUGIN: &str = "hyprbars";

/// The option that keeps bars to floating windows. The plugin's default is
/// on.
pub const FLOATING_ONLY: &str = "plugin.custardbars.floating_only";

/// Loads the plugins hyprpm has enabled at login, for a config with nothing
/// else doing it. Written to the file only: run live, it would reload every
/// plugin.
pub const LOADER: &str =
    "-- Load the plugins hyprpm has enabled, CustardBars among them, at login.\n\
                          hl.on(\"hyprland.start\", function()\n    \
                          hl.exec_cmd(\"hyprpm reload\")\nend)\n";

/// What the page hands the preview in place of a shader's path, to ask for
/// title bars instead.
pub const PREVIEW: &str = "custardbars:titlebars";

/// The Lua test that the plugin is loaded.
pub const GUARD: &str = "if hl.plugin and hl.plugin.custardbars then";

/// The calls that add a button: CustardBars', then hyprbars'.
const ADD_BUTTON: [&str; 2] = ["hl.plugin.custardbars.add_button", "hl.plugin.hyprbars.add_button"];

/// Where each `add_button` call in `code` starts and ends, in order.
fn add_button_spans(code: &str) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> =
        ADD_BUTTON.iter().flat_map(|name| crate::import::call_spans(code, name)).collect();
    out.sort_unstable();
    out
}

/// What a button's second icon can follow: it shows instead of the first
/// while the window is in that state.
pub const ACTIVE_WHEN: [&str; 4] = ["maximized", "floating", "fullscreen", "pinned"];

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// One button on the bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Button {
    /// Its face's color, as `#aarrggbb`.
    pub bg: String,
    /// The icon's color, as `#aarrggbb`. A picture is drawn in it too.
    pub fg: String,
    /// Width and height in pixels.
    pub size: i64,
    /// Text drawn on it, in the bar's font: a letter, a symbol, or a Nerd
    /// Font glyph. Shown when it has no picture, or its picture is missing.
    pub icon: String,
    /// A PNG drawn on it instead of the text, in the icon's color.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub image: String,
    /// A PNG shown instead while the window is as [`Button::active_when`]
    /// says.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub image_active: String,
    /// One of [`ACTIVE_WHEN`], or empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub active_when: String,
    /// The icon's height in pixels; 0 leaves it to the plugin, 0.62 of the
    /// size.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub icon_size: i64,
    /// The command a click runs. The plugin focuses the window first, so a
    /// dispatcher acting on the active window acts on this one.
    pub action: String,
}

impl Button {
    /// The `add_button` call, without the guard.
    pub fn lua(&self) -> String {
        let mut fields = vec![
            format!("bg_color = {}", lua_quote(&hypr_color(&self.bg))),
            format!("fg_color = {}", lua_quote(&hypr_color(&self.fg))),
            format!("size = {}", self.size),
        ];
        if self.icon_size > 0 {
            fields.push(format!("icon_size = {}", self.icon_size));
        }
        fields.push(format!("icon = {}", lua_quote(&self.icon)));
        for (key, value) in [
            ("image", &self.image),
            ("image_active", &self.image_active),
            ("active_when", &self.active_when),
        ] {
            if !value.is_empty() {
                fields.push(format!("{key} = {}", lua_quote(value)));
            }
        }
        fields.push(format!("action = {}", lua_quote(&self.action)));
        format!("hl.plugin.custardbars.add_button({{ {} }})", fields.join(", "))
    }

    /// Check a button the page sent before keeping it.
    pub fn from_json(value: &Value) -> crate::error::Result<Button> {
        let text = |k: &str| value.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let color = |k: &str| -> crate::error::Result<String> {
            crate::look::parse_color(&text(k)).map_err(|_| {
                crate::error::Error::other(format!("the button's {k} color is not a color"))
            })
        };
        let size = value.get("size").and_then(Value::as_f64).unwrap_or(21.0).round() as i64;
        let icon_size = value.get("iconSize").and_then(Value::as_f64).unwrap_or(0.0).round() as i64;
        let active_when = text("activeWhen");
        if !active_when.is_empty() && !ACTIVE_WHEN.contains(&active_when.as_str()) {
            return Err(crate::error::Error::other(format!(
                "a button's second icon cannot follow \"{active_when}\""
            )));
        }
        Ok(Button {
            bg: color("bg")?,
            fg: color("fg")?,
            size: size.clamp(4, 64),
            icon: text("icon"),
            image: text("image"),
            image_active: text("imageActive"),
            active_when,
            icon_size: icon_size.clamp(0, 64),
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
            "image": self.image,
            "imageActive": self.image_active,
            "activeWhen": self.active_when,
            "iconSize": self.icon_size,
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
/// Set by the look block before it loads the style file when bars are on
/// tiled windows too.
pub const STYLE_EVERYWHERE: &str = "hyprcustard_titlebars_everywhere";

/// The style's buttons: the whole of each takes the click.
const BUTTON_PIXELS: i64 = 26;

/// The marks, installed for the user where the plugin can read them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marks {
    /// The folder they are in.
    pub dir: PathBuf,
    /// Their height, as the buttons' icon size: the bar's hash's.
    pub size: i64,
    /// What they hold, changing when they are drawn differently.
    pub stamp: u64,
}

impl Marks {
    /// Where they go, in the app's own data folder.
    pub fn dir() -> PathBuf {
        crate::paths::data_home().join("hyprcustard").join("marks")
    }

    /// Draw the marks for the monitors as they are, unless they are drawn
    /// already, and say where they are. Under test, a made-up folder, with
    /// nothing written.
    pub fn install() -> Option<Marks> {
        if cfg!(test) {
            return Some(Marks { dir: PathBuf::from("/marks"), size: 14, stamp: 0 });
        }
        let dir = Self::dir();
        let (settings, _) = crate::settings::Settings::load();
        let size = i64::from(crate::marks::bar_hash_height(settings.bar.font_size));
        let stamp = crate::marks::write_all(&dir, Self::pixels(size, Self::scale())).ok()?;
        Some(Marks { dir, size, stamp })
    }

    /// How many pixels high to draw marks `size` high on a monitor at
    /// `scale`: as many as the plugin shows them on, so it draws them one to
    /// one.
    pub fn pixels(size: i64, scale: f64) -> u32 {
        (size as f64 * scale).round() as u32
    }

    /// The largest scale among the monitors, so the marks are drawn sharp
    /// where they are most finely shown; 1 without Hyprland to ask.
    fn scale() -> f64 {
        crate::hyprctl::monitors()
            .ok()
            .and_then(|ms| ms.iter().map(|m| m.scale).filter(|s| *s > 0.0).reduce(f64::max))
            .unwrap_or(1.0)
    }

    /// Take the marks away again, and their folder when that is left empty.
    pub fn remove() {
        if cfg!(test) {
            return;
        }
        let dir = Self::dir();
        for name in crate::marks::NAMES {
            let _ = std::fs::remove_file(dir.join(name));
        }
        let _ = std::fs::remove_dir(&dir);
    }

    /// Whether `image` is one of the marks.
    pub fn is_mark(image: &str) -> bool {
        !image.is_empty() && Path::new(image).starts_with(Self::dir())
    }

    /// The path of the mark `name`, one of [`crate::marks::NAMES`].
    fn image(&self, name: &str) -> String {
        self.dir.join(name).to_string_lossy().into_owned()
    }
}

/// `#aarrggbb`, as [`LookValue::Color`] holds a color.
fn argb(c: Rgb, alpha: f64) -> String {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{a:02x}{:02x}{:02x}{:02x}", c.red, c.green, c.blue)
}

/// The bar and its buttons in the app's style and colors:
///
/// - neumorphic: the bar in the window's own color, so a window reads as one
///   card, with a quiet title in the middle;
/// - neubrutalism: the accent at full strength with a bold black title on
///   the left, a black rule under it, and a hard shadow under the window;
/// - acrylic: the bar see-through and blurred like the app's window.
///
/// In each, the buttons are their marks alone: close in the red of the bar's
/// notification mark, maximize in the bar's text color, float in the
/// scheme's teal.
///
/// Every style joins the bar to its window and runs the border around both.
/// The window's own border, corners and soft shadow stay the user's, except
/// as [`style_rule`] says.
///
/// With `marks`, the buttons carry the app's marks; without, plain stand-ins.
pub fn styled(
    look: &AppLook,
    marks: Option<&Marks>,
) -> (Vec<(&'static str, LookValue)>, Vec<Button>) {
    use LookValue::{Bool, Color, Int, Text};
    let c = &look.colors;
    let dark = look.dark;
    let bg = toolkit::rgb(&c.bg);
    let fg = toolkit::rgb(&c.fg);
    let mut values: Vec<(&'static str, LookValue)> = vec![
        ("plugin.custardbars.bar_part_of_window", Bool(true)),
        ("plugin.custardbars.bar_precedence_over_border", Bool(true)),
    ];
    // The marks' colors: close, maximize, float.
    let icons: [Rgb; 3] = match look.style.as_str() {
        "neubrutalism" => {
            let ink = toolkit::shade(bg, toolkit::num("brutal", "ink_shade", dark));
            let pop =
                |rgb: Rgb| toolkit::pop(rgb, toolkit::num("brutal", "pop_fill_luminance", dark));
            let bar = pop(toolkit::rgb(&c.accent));
            let ink_c = Color(argb(ink, 1.0));
            values.extend([
                ("plugin.custardbars.bar_height", Int(32)),
                ("plugin.custardbars.bar_color", Color(argb(bar, 1.0))),
                ("plugin.custardbars.col.text", ink_c.clone()),
                ("plugin.custardbars.bar_text_size", Int(12)),
                ("plugin.custardbars.bar_text_weight", Text("bold".into())),
                ("plugin.custardbars.bar_text_align", Text("left".into())),
                ("plugin.custardbars.bar_padding", Int(12)),
                ("plugin.custardbars.bar_blur", Bool(false)),
                ("plugin.custardbars.separator_size", Int(2)),
                ("plugin.custardbars.col.separator", ink_c.clone()),
                (
                    "plugin.custardbars.window_shadow_offset",
                    Int(toolkit::num("brutal", "shadow", dark).round() as i64),
                ),
                ("plugin.custardbars.col.window_shadow", ink_c),
            ]);
            // The bar is a bright fill in a dark scheme too, so the marks
            // take the deep text tone a light scheme gives colored text.
            let text = |hex: &str| {
                toolkit::pop(toolkit::rgb(hex), toolkit::num("brutal", "pop_text_luminance", false))
            };
            [text(&look.red), ink, text(&look.teal)]
        }
        "acrylic" => {
            // The window's own tint, the opacity the user set: the same as
            // the bar's, the terminals' and the app's window.
            let tint = look.frost.clamp(0.3, 0.95);
            values.extend([
                ("plugin.custardbars.bar_height", Int(30)),
                ("plugin.custardbars.bar_color", Color(argb(bg, tint))),
                ("plugin.custardbars.col.text", Color(argb(fg, 1.0))),
                ("plugin.custardbars.bar_text_size", Int(11)),
                ("plugin.custardbars.bar_text_weight", Text("normal".into())),
                ("plugin.custardbars.bar_text_align", Text("center".into())),
                ("plugin.custardbars.bar_padding", Int(12)),
                ("plugin.custardbars.bar_blur", Bool(true)),
            ]);
            [toolkit::rgb(&look.red), fg, toolkit::rgb(&look.teal)]
        }
        _ => {
            values.extend([
                ("plugin.custardbars.bar_height", Int(30)),
                ("plugin.custardbars.bar_color", Color(argb(bg, 1.0))),
                ("plugin.custardbars.col.text", Color(argb(toolkit::rgb(&c.fg_dim), 1.0))),
                ("plugin.custardbars.bar_text_size", Int(11)),
                ("plugin.custardbars.bar_text_weight", Text("normal".into())),
                ("plugin.custardbars.bar_text_align", Text("center".into())),
                ("plugin.custardbars.bar_padding", Int(12)),
                ("plugin.custardbars.bar_blur", Bool(false)),
            ]);
            [toolkit::rgb(&look.red), fg, toolkit::rgb(&look.teal)]
        }
    };
    // The buttons are their marks alone, on a clear face the size of the
    // button, so the whole of it still takes the click: no outline, shadow
    // or tint, and nothing that moves under the pointer.
    let clear = Color(argb(Rgb::new(0, 0, 0), 0.0));
    values.extend([
        ("plugin.custardbars.bar_button_padding", Int(4)),
        ("plugin.custardbars.icon_on_hover", Bool(false)),
        ("plugin.custardbars.button_radius", Int(0)),
        ("plugin.custardbars.button_border_size", Int(0)),
        ("plugin.custardbars.button_shadow", Text("none".into())),
        ("plugin.custardbars.button_hover_lift", Int(0)),
        ("plugin.custardbars.col.button_hover", clear.clone()),
        ("plugin.custardbars.col.button_pressed", clear),
    ]);
    if let Some(f) = look.font.as_deref().map(str::trim).filter(|f| !f.is_empty()) {
        values.push(("plugin.custardbars.bar_text_font", Text(f.to_string())));
    }
    let images: [(&str, &str); 3] =
        [("close.png", ""), ("maximize.png", "maximize-whole.png"), ("float.png", "")];
    let buttons = starter()
        .into_iter()
        .zip(icons.iter())
        .zip(images)
        .map(|((b, icon), (image, active))| {
            let mut out = Button {
                bg: argb(Rgb::new(0, 0, 0), 0.0),
                fg: argb(*icon, 1.0),
                size: BUTTON_PIXELS,
                ..b
            };
            if let Some(m) = marks {
                out.image = m.image(image);
                out.icon_size = m.size;
                if !active.is_empty() {
                    out.image_active = m.image(active);
                    out.active_when = "maximized".into();
                }
            }
            out
        })
        .collect();
    (values, buttons)
}

/// The style file's text: the options, then the buttons unless the page
/// sets its own, all behind the plugin check.
pub fn style_file(look: &AppLook, marks: Option<&Marks>) -> String {
    let (values, buttons) = styled(look, marks);
    let mut out = format!(
        "-- Title bars in hyprcustard's look: the {} style, in the colors of {}.\n\
         -- Rewritten when the style, the theme or the scheme changes, so change\n\
         -- them in hyprcustard. Settings made on its Title bars page win over these.\n",
        look.style,
        look.name.replace('\n', " ")
    );
    if let Some(m) = marks {
        // Hyprland reads the marks only as it reads the config, so a change
        // to them changes this file, and that is what has it reread.
        out.push_str(&format!("-- The marks as drawn: {:016x}\n", m.stamp));
    }
    out.push_str(&format!("{STYLED} = true\n"));
    out.push_str(GUARD);
    out.push('\n');
    let refs: Vec<(&str, &LookValue)> = values.iter().map(|(k, v)| (*k, v)).collect();
    for line in crate::look::plain_config_call(&refs).lines() {
        out.push_str("    ");
        out.push_str(line);
        out.push('\n');
    }
    if let Some(rule) = style_rule(&look.style) {
        out.push_str(&format!(
            "    -- The shadow under a window with a bar is the bar's own, hard and square, so\n\
             \x20   -- these windows are square too and leave Hyprland's shadow out.\n\
             \x20   hl.window_rule({{ match = {STYLE_EVERYWHERE} and {{ class = \".*\" }} or \
             {{ float = true }}, {rule} }})\n",
        ));
    }
    out.push_str(&format!("    if {STYLE_BUTTONS} ~= false then\n"));
    for b in &buttons {
        out.push_str("        ");
        out.push_str(&b.lua());
        out.push('\n');
    }
    out.push_str("    end\nend\n");
    out
}

/// What a style asks of the windows its bars are on, as window rule effects.
/// Neubrutalism's hard shadow is CustardBars', so Hyprland's would be a
/// second one, and a rounded corner would show the square bar behind it.
pub fn style_rule(style: &str) -> Option<&'static str> {
    (style == "neubrutalism").then_some("rounding = 0, no_shadow = true")
}

/// The look block's lines loading the style file; `own_buttons` when the
/// page sets the buttons, `everywhere` when tiled windows have bars too.
pub fn style_line(file: &Path, own_buttons: bool, everywhere: bool) -> String {
    let mut out =
        String::from("-- Title bars in the app's style, from a file the app keeps up to date.\n");
    if everywhere {
        out.push_str(&format!("{STYLE_EVERYWHERE} = true\n"));
    }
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
        size: 17,
        icon: icon.to_string(),
        image: String::new(),
        image_active: String::new(),
        active_when: String::new(),
        icon_size: 0,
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
        "-- The title bars' buttons, from the edge of the bar inward. Added once the\n\
         -- plugin has loaded: it re-reads this file then.\n",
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
/// enabled, CustardBars among them. Only inside an `hl.on("hyprland.start", …)`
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
/// in file order: CustardBars' and hyprbars', whose buttons the page brings
/// over the same way.
pub fn hand_buttons(document: &str) -> Vec<HandButton> {
    let outside = crate::rules::outside_blocks(document);
    let code = crate::import::strip_comments(&outside);
    add_button_spans(&code)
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
        for (a, b) in add_button_spans(line) {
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
    let text = |k: &str| table.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    Some(Button {
        bg: color("bg_color")?,
        // The plugin draws a missing icon color in black or white; a literal
        // here is close enough to show and to move.
        fg: color("fg_color").unwrap_or_else(|| "#ffffffff".to_string()),
        size: table.get("size").and_then(Value::as_f64)?.round() as i64,
        icon: text("icon"),
        image: text("image"),
        image_active: text("image_active"),
        active_when: text("active_when"),
        icon_size: table.get("icon_size").and_then(Value::as_f64).unwrap_or(0.0).round() as i64,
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
    // Its windows are tiled, and are there to show the bar.
    let tiled_too = LookValue::Bool(false);
    let mut values = values.to_vec();
    values.retain(|(k, _)| *k != FLOATING_ONLY);
    values.push((FLOATING_ONLY, &tiled_too));
    {
        for line in crate::look::plain_config_call(&values).lines() {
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
        let doc = "x = 1\nif hl.plugin and hl.plugin.hyprbars then hl.plugin.custardbars.add_button({ bg_color = \"rgb(ff4040)\", size = 10, icon = \"X\", action = \"x\" }) hl.plugin.custardbars.add_button({ bg_color = \"rgb(40ff40)\", size = 10, icon = \"Y\", action = \"y\" }) end\ny = 2\n";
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
            "if hl.plugin then hl.plugin.custardbars.add_button({ icon = \"X\" }) foo() end\n";
        let h = hand_buttons(shared);
        assert!(take_button(shared, &h[0].text).is_none());
        assert!(still_live(shared, &h[0].text));
    }

    #[test]
    fn a_button_is_written_as_the_plugin_takes_it() {
        let b = &starter()[0];
        assert_eq!(
            b.lua(),
            "hl.plugin.custardbars.add_button({ bg_color = \"rgba(e06c75ff)\", fg_color = \
             \"rgba(1e1e1eff)\", size = 17, icon = \"×\", action = \"hyprctl dispatch \
             'hl.dsp.window.close()'\" })"
        );
        // A picture, and a second one for a maximized window.
        let marked = Button {
            image: "/m/maximize.png".into(),
            image_active: "/m/maximize-whole.png".into(),
            active_when: "maximized".into(),
            icon_size: 13,
            ..starter()[1].clone()
        };
        let lua = marked.lua();
        assert!(
            lua.contains(
                "size = 17, icon_size = 13, icon = \"+\", image = \"/m/maximize.png\", \
                 image_active = \"/m/maximize-whole.png\", active_when = \"maximized\", action = "
            ),
            "{lua}"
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
        // hyprbars' calls count too: the page brings them over.
        let doc = "hl.config({ general = { gaps_in = 2 } })\n\
                   hl.plugin.custardbars.add_button({\n    bg_color = \"rgb(ff4040)\",\n    \
                   fg_color = \"rgb(ffffff)\",\n    size = 10,\n    icon = \"X\",\n    \
                   action = \"hyprctl dispatch 'hl.dsp.window.close()'\",\n})\n\
                   -- hl.plugin.custardbars.add_button({ bg_color = \"rgb(000000)\", size = 1, icon = \"\", action = \"\" })\n\
                   hl.plugin.custardbars.add_button({ bg_color = c, fg_color = \"rgb(000000)\", size = 10, icon = \"_\", action = \"x\" })\n";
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
        let (neu, neu_buttons) = styled(&app_look("neumorphic"), None);
        let (brutal, brutal_buttons) = styled(&app_look("neubrutalism"), None);
        let (acrylic, _) = styled(&app_look("acrylic"), None);
        let look = app_look("neumorphic");
        // Neumorphic: the bar is the window's own color, icons on hover.
        assert_eq!(
            value(&neu, "plugin.custardbars.bar_color"),
            LookValue::Color(format!("#ff{}", look.colors.bg.trim_start_matches('#')))
        );
        // Neubrutalism: black ink on the accent, bold, on the left.
        assert_eq!(
            value(&brutal, "plugin.custardbars.col.text"),
            LookValue::Color("#ff000000".into())
        );
        assert_eq!(
            value(&brutal, "plugin.custardbars.bar_text_align"),
            LookValue::Text("left".into())
        );
        assert_eq!(value(&brutal, "plugin.custardbars.window_shadow_offset"), LookValue::Int(5));
        // Maximize in the bar's ink; close and float in the scheme's red and
        // teal, deepened to read on the bright bar.
        assert_eq!(brutal_buttons[1].fg, "#ff000000");
        let hue = |b: &Button| {
            material_colors::hct::Hct::new(toolkit::rgb(&format!("#{}", &b.fg[3..]))).get_hue()
        };
        assert!(!(40.0..340.0).contains(&hue(&brutal_buttons[0])), "{}", brutal_buttons[0].fg);
        assert!((150.0..260.0).contains(&hue(&brutal_buttons[2])), "{}", brutal_buttons[2].fg);
        assert_eq!(neu_buttons[0].fg, format!("#ff{}", look.red.trim_start_matches('#')));
        assert_eq!(neu_buttons[1].fg, format!("#ff{}", look.colors.fg.trim_start_matches('#')));
        assert_eq!(neu_buttons[2].fg, format!("#ff{}", look.teal.trim_start_matches('#')));
        // In every style the buttons are their marks alone, on a clear face,
        // and nothing moves under the pointer.
        for values in [&neu, &brutal, &acrylic] {
            assert_eq!(
                value(values, "plugin.custardbars.button_shadow"),
                LookValue::Text("none".into())
            );
            assert_eq!(value(values, "plugin.custardbars.button_border_size"), LookValue::Int(0));
            assert_eq!(value(values, "plugin.custardbars.button_hover_lift"), LookValue::Int(0));
            assert_eq!(value(values, "plugin.custardbars.icon_on_hover"), LookValue::Bool(false));
            let LookValue::Color(hover) = value(values, "plugin.custardbars.col.button_hover")
            else {
                panic!()
            };
            assert!(hover.starts_with("#00"), "{hover}");
        }
        assert!(neu_buttons
            .iter()
            .chain(&brutal_buttons)
            .all(|b| b.bg.starts_with("#00") && b.size == 26));
        // Acrylic: see-through and blurred.
        assert_eq!(value(&acrylic, "plugin.custardbars.bar_blur"), LookValue::Bool(true));
        let LookValue::Color(bar) = value(&acrylic, "plugin.custardbars.bar_color") else {
            panic!()
        };
        assert!(!bar.starts_with("#ff"), "{bar}");
        // Every style joins the bar to the window, and keeps the usual three.
        for values in [&neu, &brutal, &acrylic] {
            assert_eq!(
                value(values, "plugin.custardbars.bar_part_of_window"),
                LookValue::Bool(true)
            );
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

        // Its windows are square and leave Hyprland's shadow out; only its.
        let rule = text.find("rounding = 0, no_shadow = true").expect(&text);
        assert!(rule > guard && text.contains("or { float = true }"), "{text}");
        for style in ["neumorphic", "acrylic"] {
            assert!(!style_file(&app_look(style), None).contains("window_rule"), "{style}");
        }

        let path = Path::new("/home/u/.config/hypr/hyprcustard-titlebars.lua");
        assert!(style_line(path, false, true)
            .contains("hyprcustard_titlebars_everywhere = true\npcall"));
        let theirs = style_line(path, false, false);
        assert!(
            theirs.contains("pcall(dofile, \"/home/u/.config/hypr/hyprcustard-titlebars.lua\")")
        );
        assert!(!theirs.contains("= false"));
        assert!(
            style_line(path, true, false).contains("hyprcustard_titlebar_buttons = false\npcall")
        );
    }

    #[test]
    fn with_the_marks_the_buttons_wear_them() {
        let mut look = app_look("neubrutalism");
        look.font = Some("Their Font".into());
        let marks =
            Marks { dir: "/home/u/.local/share/hyprcustard/marks".into(), size: 14, stamp: 7 };
        let (values, buttons) = styled(&look, Some(&marks));
        let font = values.iter().find(|(k, _)| *k == "plugin.custardbars.bar_text_font");
        assert_eq!(font.unwrap().1, LookValue::Text("Their Font".into()));
        let images: Vec<_> = buttons.iter().map(|b| b.image.clone()).collect();
        assert_eq!(
            images,
            ["close.png", "maximize.png", "float.png"]
                .map(|f| format!("/home/u/.local/share/hyprcustard/marks/{f}"))
        );
        assert!(buttons.iter().all(|b| b.icon_size == 14 && b.size == BUTTON_PIXELS));
        assert_eq!(buttons[1].active_when, "maximized");
        assert!(buttons[1].image_active.ends_with("/maximize-whole.png"));
        // The stand-ins stay, for a picture that cannot be read.
        assert_eq!(buttons[0].icon, "×");
        let (_, plain) = styled(&look, None);
        assert!(plain.iter().all(|b| b.image.is_empty() && b.icon_size == 0));

        let text = style_file(&look, Some(&marks));
        assert_eq!(text.matches("image = \"/home/u/.local/share/hyprcustard/marks/").count(), 3);
        assert!(text.contains("active_when = \"maximized\""), "{text}");
        assert!(text.contains("-- The marks as drawn: 0000000000000007\n"), "{text}");
    }

    #[test]
    fn the_marks_are_drawn_as_high_as_the_plugin_shows_them() {
        // The plugin shows them at the icon size times the scale, rounded.
        assert_eq!(Marks::pixels(14, 1.0), 14);
        assert_eq!(Marks::pixels(14, 2.0), 28);
        assert_eq!(Marks::pixels(14, 1.25), 18);
        assert!(Marks::is_mark(&Marks::dir().join("close.png").to_string_lossy()));
        assert!(!Marks::is_mark("/elsewhere/close.png"));
        assert!(!Marks::is_mark(""));
    }

    #[test]
    fn the_preview_shows_bars_on_its_tiled_windows() {
        let on = LookValue::Bool(true);
        let lua = preview_lua(&[(FLOATING_ONLY, &on)], &starter());
        assert!(lua.contains("floating_only = false"), "{lua}");
        assert!(!lua.contains("floating_only = true"), "{lua}");
    }

    #[test]
    fn the_look_block_loads_the_style_before_its_own_settings() {
        let mut look = crate::look::Look::default();
        look.values.insert("plugin.custardbars.bar_height".into(), LookValue::Int(40));
        look.bars_style_file = Some("/c/hyprcustard-titlebars.lua".into());
        let lua = look.lua();
        let style = lua.find("pcall(dofile, \"/c/hyprcustard-titlebars.lua\")").expect(&lua);
        let own = lua.find("bar_height = 40").expect(&lua);
        assert!(style < own, "what is set here wins: {lua}");
        assert!(!lua.contains("window_rule"), "floating only is the plugin's default: {lua}");
        assert_eq!(look.len(), 2);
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
        // Its pictures go through as they are; the second only on a state
        // the plugin knows.
        let back = Button::from_json(&starter()[0].clone().to_json()).unwrap();
        assert_eq!(back, starter()[0]);
        let mut marked = starter()[1].clone();
        marked.image = "/m/a.png".into();
        marked.image_active = "/m/b.png".into();
        marked.active_when = "maximized".into();
        marked.icon_size = 13;
        assert_eq!(Button::from_json(&marked.to_json()).unwrap(), marked);
        let mut odd = marked.to_json();
        odd["activeWhen"] = json!("sideways");
        assert!(Button::from_json(&odd).is_err());
    }
}
