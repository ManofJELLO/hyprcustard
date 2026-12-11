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

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::look::hypr_color;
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
