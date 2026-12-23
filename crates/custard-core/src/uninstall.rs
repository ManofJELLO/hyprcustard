//! Taking hyprcustard back out of a Hyprland config: every block it wrote
//! removed, and every line of the user's it commented out put back as it
//! was, in `hyprland.lua` and in each file that loads.
//!
//! Text in, text out: the session works out which files, backs each up and
//! writes it.

use crate::block::{self, Markers};
use crate::error::Result;

/// The line a setting, animation, rule or title bar button of the user's is
/// commented out under when the look block takes it over.
pub const TAKEN_NOTE: &str = "-- Moved into the HyprCustard look block:";

/// Whether `line` is the note over something commented out: the look
/// block's, or the one for what the colors file sets.
fn taken_note(line: &str) -> bool {
    line == TAKEN_NOTE
        || line.strip_prefix("-- ") == Some(crate::colors::targets::HYPRLAND_TAKEN_NOTE)
}

/// How the line that loads hyprcustard's colors file ends, wherever the
/// file is.
const COLORS_MARK: &str = "-- hyprcustard colors";

/// Every block hyprcustard writes into a Hyprland config, with what to call
/// it.
pub const BLOCKS: [(&Markers, &str); 13] = [
    (&crate::look::MARKERS, "its look block"),
    (&block::SHADE, "its window shader block"),
    (&crate::bar::MARKERS, "the bar's start at login"),
    (&crate::bar_keys::MARKERS, "the bar's keys"),
    (&crate::icons::MARKERS, "its cursor block"),
    (&crate::walls::startup::MARKERS, "its wallpaper at login"),
    (&crate::colors::follow::MARKERS, "following the wallpaper's colors"),
    (&crate::autostart::MARKERS, "its own start at login"),
    (&crate::displays::MARKERS, "how your screens are set up"),
    (&crate::desktop::MARKERS, "what you added on the Overview page"),
    (&crate::desktop_keys::MARKERS, "your desktop keys"),
    (&crate::default_apps::MARKERS, "the terminal your programs are told of"),
    (&crate::fsc::MARKERS, "Fishsticks & Custard's block"),
];

/// What taking hyprcustard out of one file of the Hyprland config does.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Out {
    /// The file's text afterwards.
    pub text: String,
    /// What was taken out or put back, for the user.
    pub what: Vec<String>,
}

/// `text`, one file of the Hyprland config, with hyprcustard taken out.
/// `colors_line` is the line that loads hyprcustard's colors file.
pub fn hyprland_file(text: &str, colors_line: &str) -> Result<Out> {
    let mut what: Vec<String> = BLOCKS
        .iter()
        .filter(|(m, _)| block::split_with(text, m).ok().flatten().is_some())
        .map(|(_, name)| name.to_string())
        .collect();

    // Each part's own give-back first: they take out their block and put
    // back the lines they marked.
    let mut out = crate::bar::give_back(text)?;
    out = crate::bar_keys::give_back_all(&out)?;
    out = crate::notify::give_back(&out);
    out = crate::icons::give_back(&out)?;
    out = crate::walls::startup::give_back(&out)?;
    out = crate::fsc::give_back(&out)?;
    let turned_off = out != crate::login_apps::all_on(&out);
    if turned_off {
        what.push("the start lines you turned off on the Default apps page, turned on".into());
    }
    out = crate::login_apps::all_on(&out);
    for (markers, _) in BLOCKS {
        out = block::remove_with(&out, markers)?;
    }
    let marked = text.lines().filter(|l| moved(l)).count();

    let (back, taken) = put_back_taken(&out);
    out = back;

    let colors = colors_line.trim();
    let before = out.len();
    out = drop_lines(&out, |l| {
        (!colors.is_empty() && l == colors)
            || (l.starts_with("pcall(dofile,") && l.ends_with(COLORS_MARK))
    });
    if out.len() != before {
        what.push("the line that loads its colors".into());
    }

    let pinned = out.clone();
    out = crate::colors::pins::put_back(crate::colors::qt_style::Kind::Lua, &out);
    out = crate::colors::qt_style::put_back(crate::colors::qt_style::Kind::Lua, &out);
    let unpinned = pinned.lines().zip(out.lines()).filter(|(a, b)| a != b).count();

    let lines = marked + taken + unpinned;
    if lines > 0 {
        what.push(format!(
            "{lines} {} of yours put back as {}",
            if lines == 1 { "line" } else { "lines" },
            if lines == 1 { "it was" } else { "they were" }
        ));
    }
    Ok(Out { text: out, what })
}

/// Whether `line` is one a part of hyprcustard marked as moved into its
/// block.
fn moved(line: &str) -> bool {
    let t = line.trim_start();
    [
        crate::bar::MOVED,
        crate::bar_keys::MOVED,
        crate::notify::MOVED,
        crate::icons::MOVED,
        crate::walls::startup::MOVED,
        crate::fsc::MOVED,
    ]
    .iter()
    .any(|m| t.starts_with(m))
}

/// `text` without the lines `drop` picks (given trimmed), line endings
/// kept. The app adds such a line after a blank one, so a blank line just
/// before one goes with it.
pub fn drop_lines(text: &str, drop: impl Fn(&str) -> bool) -> String {
    let mut kept: Vec<&str> = Vec::new();
    for piece in text.split_inclusive('\n') {
        if drop(piece.trim()) {
            if kept.last().is_some_and(|l| l.trim().is_empty()) {
                kept.pop();
            }
            continue;
        }
        kept.push(piece);
    }
    kept.concat()
}

/// Put back what the look block and the colors file took over: each
/// [`taken_note`] and the
/// commented-out lines under it, which are exactly one setting, call or
/// `if … end`, become those lines as they were. Returns the text and how
/// many lines came back.
///
/// The lines were commented out either keeping the note's indent
/// (`<indent>-- <rest>`) or whole (`-- <line>`). Which lines belong to the
/// note is read from the code itself: the lines up to the first point where
/// its brackets and `end`s balance. A note whose lines do not read that way
/// is left as it is.
pub fn put_back_taken(text: &str) -> (String, usize) {
    let pieces: Vec<&str> = text.split_inclusive('\n').collect();
    let mut out = String::with_capacity(text.len());
    let mut count = 0;
    let mut i = 0;
    while i < pieces.len() {
        let body = pieces[i].trim_end_matches(['\n', '\r']);
        let indent = &body[..body.len() - body.trim_start().len()];
        if taken_note(body.trim_start()) {
            if let Some((restored, used)) = restore(&pieces[i + 1..], indent) {
                out.push_str(&restored);
                count += used;
                i += 1 + used;
                continue;
            }
        }
        out.push_str(pieces[i]);
        i += 1;
    }
    (out, count)
}

/// The lines under a note, uncommented, and how many there were.
fn restore(pieces: &[&str], indent: &str) -> Option<(String, usize)> {
    let mut code = String::new();
    let mut out = String::new();
    let kept = format!("{indent}-- ");
    for (n, piece) in pieces.iter().enumerate().take(500) {
        let body = piece.trim_end_matches(['\n', '\r']);
        let end = &piece[body.len()..];
        let line = match body.strip_prefix(kept.as_str()) {
            Some(rest) if !indent.is_empty() => format!("{indent}{rest}"),
            _ => body.strip_prefix("-- ")?.to_string(),
        };
        // What the look block takes is a setting, an `hl.` call or an
        // `if … end`: anything else under a note is not one of ours.
        if n == 0 && !taken_shape(line.trim_start()) {
            return None;
        }
        code.push_str(&line);
        code.push('\n');
        out.push_str(&line);
        out.push_str(if end.is_empty() { "\n" } else { end });
        if balanced(&code) {
            return Some((out, n + 1));
        }
    }
    None
}

/// Whether `line` starts the way something the look block takes over does.
fn taken_shape(line: &str) -> bool {
    if line.starts_with("hl.") || line.starts_with("if ") {
        return true;
    }
    let name = line.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_');
    name.len() < line.len()
        && !line.starts_with(|c: char| c.is_ascii_digit())
        && name.trim_start().starts_with('=')
        && !name.trim_start().starts_with("==")
}

/// Whether Lua `code` closes every bracket and block it opens.
fn balanced(code: &str) -> bool {
    let b = code.as_bytes();
    let (mut brackets, mut blocks) = (0i32, 0i32);
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'-' if b.get(i + 1) == Some(&b'-') => {
                // A comment, to the end of the line or of its long brackets.
                if code[i + 2..].starts_with("[[") {
                    i = code[i..].find("]]").map_or(b.len(), |e| i + e + 2);
                } else {
                    i = code[i..].find('\n').map_or(b.len(), |e| i + e);
                }
                continue;
            }
            q @ (b'"' | b'\'') => {
                i += 1;
                while i < b.len() && b[i] != q {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'[' if b.get(i + 1) == Some(&b'[') => {
                i = code[i..].find("]]").map_or(b.len(), |e| i + e + 1);
            }
            b'(' | b'{' | b'[' => brackets += 1,
            b')' | b'}' | b']' => brackets -= 1,
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                match &code[start..i] {
                    "function" | "if" | "do" | "repeat" => blocks += 1,
                    "end" | "until" => blocks -= 1,
                    _ => {}
                }
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    brackets <= 0 && blocks <= 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const MINE: &str = "\
hl.config({
    general = {
        gaps_in = 5,
        col = {
            active_border = { colors = { \"rgba(33ccffee)\" }, angle = 45 },
        },
    },
    decoration = {
        -- my own comment
        dim_strength = 0.5,
    },
})
hl.animation({ leaf = \"windowsIn\", enabled = true, speed = 4, bezier = \"default\" })
hl.window_rule({
    name  = \"tiled-no-shadow\",
    match = { float = false },
    no_shadow = true,
})
";

    #[test]
    fn what_the_look_block_took_comes_back_exactly() {
        let keys: BTreeSet<&str> =
            ["general.gaps_in", "general.col.active_border", "decoration.dim_strength"].into();
        let (taken, done) = crate::theirs::comment_out(MINE, &keys);
        assert_eq!(done.len(), 3, "{taken}");
        let taken = crate::rules::comment_out(
            &taken,
            "hl.window_rule({\n    name  = \"tiled-no-shadow\",\n    match = { float = false },\n    no_shadow = true,\n})",
        )
        .unwrap();
        let animation =
            "hl.animation({ leaf = \"windowsIn\", enabled = true, speed = 4, bezier = \"default\" })";
        let taken = crate::rules::comment_out(&taken, animation).unwrap();
        assert_ne!(taken, MINE);
        assert_eq!(taken.matches(TAKEN_NOTE).count(), 5, "{taken}");

        let (back, lines) = put_back_taken(&taken);
        assert_eq!(back, MINE);
        assert_eq!(lines, 3 + 5 + 1);
    }

    #[test]
    fn what_the_colors_file_took_comes_back_too() {
        let keys: BTreeSet<&str> = crate::colors::targets::HYPRLAND_KEYS.into();
        let (taken, done) = crate::theirs::comment_out_noting(
            MINE,
            &keys,
            crate::colors::targets::HYPRLAND_TAKEN_NOTE,
        );
        assert!(!done.is_empty() && taken != MINE, "{taken}");
        assert_eq!(put_back_taken(&taken).0, MINE);
    }

    #[test]
    fn a_note_over_something_else_is_left_alone() {
        let odd = "-- Moved into the HyprCustard look block:\n-- just a comment of mine\n";
        assert_eq!(put_back_taken(odd), (odd.to_string(), 0));
        let unfinished = "    -- Moved into the HyprCustard look block:\n    -- col = {\nx = 1\n";
        assert_eq!(put_back_taken(unfinished).1, 0);
    }

    #[test]
    fn a_whole_config_loses_every_block_and_gets_its_lines_back() {
        let colors =
            "pcall(dofile, \"/h/.config/hypr/hyprcustard-colors.lua\")  -- hyprcustard colors";
        let mine = "hl.env(\"XCURSOR_THEME\", \"Old\")\nhl.config({\n    general = {\n        gaps_in = 5,\n    },\n})\n";
        let keys: BTreeSet<&str> = ["general.gaps_in"].into();
        let (with, _) = crate::theirs::comment_out(mine, &keys);
        let with =
            crate::icons::hand_over(&with, &crate::icons::body("Adwaita", 24, false)).unwrap();
        let with = block::splice_with(
            &with,
            "hl.config({ general = { gaps_in = 3 } })",
            &crate::look::MARKERS,
        )
        .unwrap();
        let with = format!("{with}\n{colors}\n");
        // One written for another home is the app's too.
        let moved_home = with.replace("/h/.config", "/old/.config");
        let out = hyprland_file(&with, colors).unwrap();
        assert_eq!(out.text.trim_end(), mine.trim_end(), "{}", out.text);
        assert!(out.what.contains(&"its look block".to_string()), "{:?}", out.what);
        assert!(out.what.contains(&"its cursor block".to_string()));
        assert!(out.what.contains(&"the line that loads its colors".to_string()));
        assert!(out.what.iter().any(|w| w.starts_with("2 lines of yours")), "{:?}", out.what);
        assert_eq!(hyprland_file(&moved_home, colors).unwrap().text, out.text);

        // Nothing of the app's: nothing changes.
        let untouched = hyprland_file(mine, colors).unwrap();
        assert_eq!((untouched.text.as_str(), untouched.what.len()), (mine, 0));
    }
}
