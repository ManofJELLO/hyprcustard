//! Claude Code's theme.
//!
//! Its `dark-ansi` and `light-ansi` themes draw with the terminal's sixteen
//! colors, so they follow a scheme by themselves, but for selected text:
//! that is on the terminal's blue, whatever its own color, and code in a line
//! of text is bright blue. A theme of its own, on top of one of those two,
//! gives it a background it reads on, and sets the accents, so it also suits
//! a terminal the scheme is not written for.
//!
//! Changed lines are left to the ANSI theme: a color given for them is
//! rounded to the terminal's 256, where added and removed come out the same.
//!
//! The theme is a file in Claude Code's `themes/` folder. Open sessions
//! using it read it again when it changes. Which theme is used is a value in
//! `settings.json`, read as a session starts.

use std::ops::Range;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::scheme::{self, Scheme};
use crate::error::{Error, Result};

/// The theme's file name, without `.json`.
const SLUG: &str = "hyprcustard";

/// What `theme` in `settings.json` is set to for the theme to be used.
pub const THEME: &str = "custom:hyprcustard";

/// Claude Code's own folder: `$CLAUDE_CONFIG_DIR`, or `~/.claude`. A unit
/// test gets one inside the config folder it was given.
fn dir(config_home: &Path) -> PathBuf {
    if cfg!(test) {
        return config_home.join(".claude");
    }
    std::env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()).map_or_else(
        || dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(".claude"),
        PathBuf::from,
    )
}

/// Its settings file.
pub fn config(config_home: &Path) -> PathBuf {
    dir(config_home).join("settings.json")
}

/// The theme's file.
pub fn file(config_home: &Path) -> PathBuf {
    dir(config_home).join("themes").join(format!("{SLUG}.json"))
}

/// Whether it is installed. Its own installer uses `~/.local/bin`, which a
/// desktop session does not always have on its PATH.
pub fn installed() -> bool {
    crate::paths::which("claude").is_some()
        || dirs::home_dir().is_some_and(|h| h.join(".local/bin/claude").is_file())
}

/// Whether these settings use the theme.
pub fn wired(settings: &str) -> bool {
    serde_json::from_str::<Value>(settings).is_ok_and(|v| v["theme"] == THEME)
}

fn base(dark: bool) -> &'static str {
    if dark {
        "dark-ansi"
    } else {
        "light-ansi"
    }
}

/// The theme's file for a scheme.
pub fn render(s: &Scheme) -> String {
    let r = |name: &str| s.role(name).to_string();
    let selected = s.highlight();
    let dim = |c: &str, least: f64| s.toward_text(c, &selected, least);
    let b = |n: usize| s.base(n).to_string();
    let mix = |a: &str, b: &str, share: f64| {
        let of = |c: &str| scheme::parse(c).unwrap_or(material_colors::color::Rgb::new(0, 0, 0));
        scheme::hex(scheme::mix(of(a), of(b), share))
    };
    let theme = json!({
        "name": "hyprcustard",
        "base": base(s.dark),
        "overrides": {
            "claude": r("primary"),
            "claudeShimmer": mix(s.role("primary"), s.role("on_surface"), 0.5),
            "inverseText": r("surface"),
            // Dim text is selected too.
            "inactive": dim(s.role("outline"), 3.0),
            "subtle": dim(s.base(0x3), 2.0),
            "promptBorder": b(0x3),
            // Also the color of code in a line of text.
            "permission": b(0xD),
            "suggestion": b(0xD),
            "remember": b(0xD),
            "ide": b(0xD),
            "success": b(0xB),
            "error": b(0x8),
            "warning": b(0xA),
            "merged": b(0xE),
            "planMode": b(0xC),
            "autoAccept": b(0xE),
            "bashBorder": r("tertiary"),
            "selectionBg": selected,
            "rate_limit_fill": r("primary"),
            "rate_limit_empty": r("surface_container_highest"),
            "briefLabelYou": r("tertiary"),
            "briefLabelClaude": r("primary"),
        },
    });
    let mut text = serde_json::to_string_pretty(&theme).unwrap_or_default();
    text.push('\n');
    text
}

/// The `theme` value of these settings as it is written there, or empty for
/// settings without one: what [`drop_theme`] puts back.
pub fn theme_of(settings: &str) -> String {
    theme_entry(settings).map(|(_, value)| settings[value].to_string()).unwrap_or_default()
}

/// These settings, using the theme. Only the `theme` value changes.
pub fn use_theme(settings: &str) -> Result<String> {
    set_theme(settings, THEME)
}

/// These settings, back on the theme they had before ours: `was` is
/// [`theme_of`] then, or `None` when it is not known, which leaves the
/// terminal's colors ours is built on.
pub fn drop_theme(settings: &str, was: Option<&str>, theme_file: &str) -> Result<String> {
    if was == Some("") {
        return without_theme(settings);
    }
    let was = was.and_then(|w| serde_json::from_str::<Value>(w).ok()).unwrap_or_else(|| {
        serde_json::from_str::<Value>(theme_file)
            .ok()
            .map(|v| v["base"].clone())
            .filter(Value::is_string)
            .unwrap_or_else(|| base(true).into())
    });
    set_value(settings, &was)
}

fn unread() -> Error {
    Error::other("Claude Code's settings.json is not valid JSON; nothing was changed")
}

fn set_theme(settings: &str, theme: &str) -> Result<String> {
    set_value(settings, &json!(theme))
}

fn set_value(settings: &str, theme: &Value) -> Result<String> {
    if settings.trim().is_empty() {
        return Ok(format!("{{\n  \"theme\": {theme}\n}}\n"));
    }
    let was: Value = serde_json::from_str(settings).map_err(|_| unread())?;
    let map = was.as_object().ok_or_else(unread)?;
    let mut next = settings.to_string();
    if map.contains_key("theme") {
        let (_, value) = theme_entry(settings).ok_or_else(unread)?;
        next.replace_range(value, &theme.to_string());
    } else {
        let at = settings.find('{').ok_or_else(unread)? + 1;
        let comma = if map.is_empty() { "\n" } else { "," };
        next.insert_str(at, &format!("\n  \"theme\": {theme}{comma}"));
    }
    let mut meant = was;
    meant["theme"] = theme.clone();
    checked(next, &meant)
}

fn without_theme(settings: &str) -> Result<String> {
    let mut meant: Value = serde_json::from_str(settings).map_err(|_| unread())?;
    let Some((from, value)) = theme_entry(settings) else { return Ok(settings.to_string()) };
    let mut next = settings.to_string();
    let after = &settings[value.end..];
    match after.trim_start().strip_prefix(',') {
        // Up to the next key, which takes its place.
        Some(rest) => next.replace_range(from..settings.len() - rest.trim_start().len(), ""),
        // The last one: with the comma before it.
        None => {
            let before = settings[..from].trim_end();
            next.replace_range(before.strip_suffix(',').unwrap_or(before).len()..value.end, "");
        }
    }
    meant.as_object_mut().ok_or_else(unread)?.remove("theme");
    checked(next, &meant)
}

/// `next`, if it says what was meant and nothing else.
fn checked(next: String, meant: &Value) -> Result<String> {
    if serde_json::from_str::<Value>(&next).ok().as_ref() != Some(meant) {
        return Err(unread());
    }
    Ok(next)
}

/// Where the outermost object's `theme` starts, and its value, in valid
/// JSON. The last one, which is the one that counts.
fn theme_entry(text: &str) -> Option<(usize, Range<usize>)> {
    let bytes = text.as_bytes();
    let (mut i, mut depth, mut found) = (0, 0, None);
    // Where `theme` and its value start, while inside it.
    let mut start = None;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                let from = i;
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                let rest = text.get(i + 1..)?.trim_start();
                if depth == 1 && start.is_none() && rest.starts_with(':') {
                    let key: String = serde_json::from_str(text.get(from..=i)?).ok()?;
                    if key == "theme" {
                        let value = text.len() - rest[1..].trim_start().len();
                        start = Some((from, value));
                        i = value;
                        continue;
                    }
                }
            }
            b'{' | b'[' => depth += 1,
            c @ (b'}' | b']' | b',') => {
                if depth == 1 {
                    if let Some((key, from)) = start.take() {
                        found = Some((key, from..from + text[from..i].trim_end().len()));
                    }
                }
                if c != b',' {
                    depth -= 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colors::named::builtins;

    #[test]
    fn only_the_theme_value_changes() {
        let text = "{\n  \"model\": \"opus\",\n  \"hooks\": { \"theme\": \"x\", \"a\": [1, {\"theme\": 2}] },\n\t\"theme\" : \"dark-ansi\" ,\n  \"note\": \"\\\"theme\\\": \\\"no\\\"\"\n}\n";
        let next = use_theme(text).unwrap();
        assert_eq!(next, text.replace("\"dark-ansi\"", "\"custom:hyprcustard\""));
        assert!(!wired(text) && wired(&next));
        // And back: to the one before, or where that is not known, the one
        // it is built on.
        assert_eq!(drop_theme(&next, Some(&theme_of(text)), "").unwrap(), text);
        let light = r#"{ "base": "light-ansi" }"#;
        assert_eq!(
            drop_theme(&next, None, light).unwrap(),
            text.replace("dark-ansi", "light-ansi")
        );
        assert_eq!(drop_theme(&next, None, "").unwrap(), text);
        // The last value in the file, and one that is not text.
        assert_eq!(use_theme("{\"theme\":null}").unwrap(), "{\"theme\":\"custom:hyprcustard\"}");
    }

    #[test]
    fn settings_without_a_theme_get_one() {
        assert_eq!(use_theme("").unwrap(), "{\n  \"theme\": \"custom:hyprcustard\"\n}\n");
        assert_eq!(use_theme("{}").unwrap(), "{\n  \"theme\": \"custom:hyprcustard\"\n}");
        assert_eq!(
            use_theme("{\n  \"model\": \"opus\"\n}\n").unwrap(),
            "{\n  \"theme\": \"custom:hyprcustard\",\n  \"model\": \"opus\"\n}\n"
        );
    }

    #[test]
    fn a_theme_that_was_not_there_is_taken_out_again() {
        let text = "{\n  \"model\": \"opus\"\n}\n";
        assert_eq!(theme_of(text), "");
        assert_eq!(drop_theme(&use_theme(text).unwrap(), Some(""), "").unwrap(), text);
        // On one line, only the spacing can differ.
        let text = "{\"a\":{\"theme\":1}}";
        assert_eq!(theme_of(text), "");
        let back = drop_theme(&use_theme(text).unwrap(), Some(""), "").unwrap();
        assert_eq!(back.split_whitespace().collect::<String>(), text);
        // Moved to the end since, and on its own.
        let last = "{\n  \"a\": 1,\n  \"theme\": \"custom:hyprcustard\"\n}";
        assert_eq!(drop_theme(last, Some(""), "").unwrap(), "{\n  \"a\": 1\n}");
        assert!(
            drop_theme(&use_theme("").unwrap(), Some(""), "")
                .unwrap()
                .trim_start_matches('{')
                .trim()
                == "}"
        );
    }

    #[test]
    fn settings_that_cannot_be_read_are_left_alone() {
        for text in ["{ \"theme\": ", "[]", "// mine\n{}", "{ \"a\": 1, }"] {
            assert!(use_theme(text).is_err(), "{text}");
        }
    }

    #[test]
    fn the_theme_sets_real_colors_over_the_terminals() {
        for n in builtins() {
            let s = n.scheme();
            let v: Value = serde_json::from_str(&render(&s)).unwrap();
            assert_eq!(v["base"], base(s.dark));
            for (token, color) in v["overrides"].as_object().unwrap() {
                let color = color.as_str().unwrap();
                assert!(color.len() == 7 && scheme::parse(color).is_some(), "{token} {color}");
            }
            let on = |token: &str| {
                let l = |t: &str| {
                    let c = v["overrides"][t].as_str().and_then(scheme::parse).unwrap();
                    scheme::luminance(c) + 0.05
                };
                let (a, b) = (l(token), l("selectionBg"));
                a.max(b) / a.min(b)
            };
            assert!(on("inactive") >= 2.8 && on("subtle") >= 1.9, "{}: dim text, selected", n.name);
            assert_ne!(v["overrides"]["selectionBg"], v["overrides"]["permission"], "{}", n.name);
        }
    }
}
