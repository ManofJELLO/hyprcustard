//! Apps that ask to start at login: the desktop's autostart entries.
//!
//! An app asks by putting a `.desktop` file in `~/.config/autostart`, or a
//! package does in `/etc/xdg/autostart`. GNOME and KDE start them; Hyprland
//! does not, so Discord, Steam, Nextcloud and the like quietly never start.
//! Under uwsm, or any session that reaches systemd's
//! `xdg-desktop-autostart.target`, systemd starts them, and nothing is
//! needed here.
//!
//! Otherwise `custard-watch --autostart` ([`COMMAND`]) starts them, from the
//! Overview's managed block. Each entry can be turned off the standard way:
//! a file of the same name in the user's folder with `Hidden=true`, which
//! every desktop honors.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::colors::toolkits::ini_set;
use crate::default_apps::{
    self as apps, base, ini_unset, program, sections, text_of, write, Places,
};
use crate::desktop::Line;
use crate::error::{Error, Result};
use crate::paths;
use crate::walls::startup::split_keep;

/// What has the watcher's program start the entries instead.
pub const FLAG: &str = "--autostart";

/// The command the Overview's block runs.
pub const COMMAND: &str = "custard-watch --autostart";

/// The Overview part's id, and the block's.
pub const PART: &str = "autostart";

/// Marks a file of hyprcustard's that only keeps a system entry off.
const HIDES: &str = "X-HyprCustard-Hides";

/// Marks an entry hyprcustard added for an app.
const ADDED: &str = "X-HyprCustard-Added";

const SECTION: &str = "Desktop Entry";

/// Put after a line's indent, before its text, by [`set_line`]: the line
/// stays in the config, turned off, and turning it on takes this out again.
pub const OFF: &str = "-- [turned off on hyprcustard's Apps page] ";

/// A line of the user's own Hyprland config that starts something at
/// login, running or turned off ([`OFF`]): listed with the autostart
/// entries, so no app that starts with the session is out of sight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigStart {
    /// The file it is in, from the config's folder: empty for
    /// `hyprland.lua` itself.
    pub file: String,
    /// 1-based.
    pub number: usize,
    /// The line, trimmed, without [`OFF`].
    pub text: String,
    /// Not turned off.
    pub on: bool,
    /// The program it starts, without its folder, where it starts one:
    /// past `uwsm app --` and an `env` with variables.
    pub program: Option<String>,
    /// What a terminal it starts runs in it, such as `btop` in `kitty btop`.
    pub inside: Option<String>,
    /// The Flatpak app it starts, by id, where the program is `flatpak`.
    pub flatpak: Option<String>,
    /// Whether it can be commented out without breaking the code around it
    /// ([`alone`]).
    pub alone: bool,
}

/// The lines of `text` that start something at login, those turned off
/// included, outside comments and hyprcustard's own blocks.
pub fn config_starts(text: &str) -> Vec<ConfigStart> {
    // Turned-off lines read as they would run; the rest as it is.
    let mut off = BTreeSet::new();
    let unmarked: String = split_keep(text)
        .into_iter()
        .enumerate()
        .map(|(i, l)| {
            let t = l.trim_start();
            match t.strip_prefix(OFF) {
                Some(rest) => {
                    off.insert(i + 1);
                    format!("{}{rest}", &l[..l.len() - t.len()])
                }
                None => l.to_string(),
            }
        })
        .collect();
    let alone = alone(text);
    crate::desktop::lines(&unmarked)
        .into_iter()
        .filter(Line::at_login)
        .map(|l| {
            let command = crate::uwsm::past_launcher(past_rules(l.command()));
            let program = crate::uwsm::simple(command)
                .then(|| program(command))
                .flatten()
                .map(|p| base(&p).to_string());
            let inside = program.as_deref().and_then(|p| run_inside(command, p));
            let on = !off.contains(&l.number);
            ConfigStart {
                on,
                alone: !on || alone.contains(&l.number),
                flatpak: apps::flatpak_id(command)
                    .filter(|_| program.as_deref() == Some("flatpak")),
                number: l.number,
                text: l.text,
                file: l.file,
                program,
                inside,
            }
        })
        .collect()
}

/// `command` past the window rules Hyprland takes in front of one:
/// `[workspace 2 silent] kitty`.
fn past_rules(command: &str) -> &str {
    let c = command.trim_start();
    c.strip_prefix('[').and_then(|r| r.split_once(']')).map_or(c, |(_, rest)| rest.trim_start())
}

/// The lines of `text`, a Lua config, that can each be commented out with
/// the rest still reading as it did: whole statements, or several, not one
/// that opens or closes a call, a table or a function, nor a value in one.
/// A hyprlang `exec-once = …` always can.
fn alone(text: &str) -> BTreeSet<usize> {
    let b = text.as_bytes();
    let mut out = BTreeSet::new();
    // What is open: `(`, `{`, `[`, or `b` for a block an `end` closes.
    let mut open: Vec<u8> = Vec::new();
    // The last thing read before this line, as far as it matters: whether
    // it leaves a statement unfinished (`local x =`).
    let mut unfinished = false;
    let (mut number, mut start) = (1, 0);
    // This line so far: what was open as it began, the least open since,
    // and whether anything speaks against it.
    let (mut before, mut least, mut bad) = (Vec::new(), 0, false);
    let mut i = 0;
    while i <= b.len() {
        if i == b.len() || b[i] == b'\n' {
            let hyprlang = text[start..i].trim_start().starts_with("exec-once");
            if hyprlang || (!bad && !unfinished && open == before && least == before.len()) {
                out.insert(number);
            }
            (number, start) = (number + 1, i + 1);
            before.clone_from(&open);
            least = open.len();
            // Between brackets it is a value or an argument, not a statement.
            bad = unfinished || open.last().is_some_and(|o| *o != b'b');
            i += 1;
            continue;
        }
        let c = b[i];
        let rest = &b[i..];
        if rest.starts_with(b"--") && !rest.starts_with(b"--[[") {
            i += rest.iter().position(|c| *c == b'\n').unwrap_or(rest.len());
            continue;
        }
        if rest.starts_with(b"[[") || rest.starts_with(b"--[[") {
            // A long string or comment: no line it runs over stands alone.
            let end = rest.windows(2).position(|w| w == b"]]").map_or(rest.len(), |e| e + 2);
            let lines = rest[..end].iter().filter(|c| **c == b'\n').count();
            if lines > 0 {
                number += lines;
                start = i + rest[..end].iter().rposition(|c| *c == b'\n').unwrap_or(0) + 1;
                bad = true;
            }
            unfinished &= rest.starts_with(b"--");
            i += end;
            continue;
        }
        match c {
            b'"' | b'\'' => {
                i += 1;
                while i < b.len() && b[i] != c && b[i] != b'\n' {
                    i += if b[i] == b'\\' && b.get(i + 1).is_some_and(|n| *n != b'\n') {
                        2
                    } else {
                        1
                    };
                }
                i += usize::from(b.get(i) == Some(&c));
                unfinished = false;
                continue;
            }
            b'(' | b'{' | b'[' => open.push(c),
            b')' | b'}' | b']' => {
                open.pop();
            }
            _ if c.is_ascii_alphabetic() || c == b'_' => {
                let len = rest
                    .iter()
                    .position(|c| !c.is_ascii_alphanumeric() && *c != b'_')
                    .unwrap_or(rest.len());
                match &rest[..len] {
                    b"function" | b"do" | b"then" | b"repeat" => open.push(b'b'),
                    b"end" | b"until" | b"elseif" => {
                        open.pop();
                    }
                    // Without it, what follows joins the branch before it.
                    b"else" if open.len() <= before.len() => bad = true,
                    _ => {}
                }
                least = least.min(open.len());
                unfinished = matches!(&rest[..len], b"and" | b"or" | b"not" | b"return");
                i += len;
                continue;
            }
            _ => {}
        }
        least = least.min(open.len());
        if !c.is_ascii_whitespace() {
            unfinished = matches!(c, b'=' | b'.' | b',' | b'+' | b'-' | b'*' | b'/' | b'<' | b'>');
        }
        i += 1;
    }
    out
}

/// The program `command` hands to `program` to run, where `program` is a
/// terminal: the word after it, past `-e` or `--`, unless that is an
/// option, whose value could be mistaken for a program.
fn run_inside(command: &str, program: &str) -> Option<String> {
    let words = apps::words(command);
    let at = words.iter().position(|w| base(w) == program)?;
    let next = words[at + 1..].iter().find(|w| *w != "-e" && *w != "--")?;
    (!next.starts_with('-')).then(|| base(next).to_string())
}

/// `text` with the login line at `number` turned on or off ([`OFF`]), as
/// long as it still reads `expected`: a config changed since the page read
/// it is not guessed at.
pub fn set_line(text: &str, number: usize, expected: &str, on: bool) -> Result<String> {
    let found = config_starts(text).into_iter().find(|s| s.number == number && s.text == expected);
    let Some(found) = found else {
        return Err(Error::other(
            "That line of your config is not what the page showed; it changed since. Look again",
        ));
    };
    if found.on == on {
        return Ok(text.to_string());
    }
    if !on && !found.alone {
        return Err(Error::other(
            "That line is part of the code around it, so it cannot be turned off by itself. Take \
             the command out of your config there",
        ));
    }
    let mut out = String::with_capacity(text.len() + OFF.len());
    for (i, piece) in split_keep(text).into_iter().enumerate() {
        if i + 1 != number {
            out.push_str(piece);
            continue;
        }
        let t = piece.trim_start();
        let lead = &piece[..piece.len() - t.len()];
        out.push_str(lead);
        match t.strip_prefix(OFF) {
            Some(rest) => out.push_str(rest),
            None => {
                out.push_str(OFF);
                out.push_str(t);
            }
        }
    }
    Ok(out)
}

/// `text` with every line [`set_line`] turned off turned on again, as when
/// hyprcustard is removed.
pub fn all_on(text: &str) -> String {
    split_keep(text)
        .into_iter()
        .map(|l| {
            let t = l.trim_start();
            match t.strip_prefix(OFF) {
                Some(rest) => format!("{}{rest}", &l[..l.len() - t.len()]),
                None => l.to_string(),
            }
        })
        .collect()
}

/// One app that asks to start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Entry {
    /// Its file's name.
    pub id: String,
    /// What it calls itself.
    pub name: String,
    /// Its command, as the file has it.
    pub exec: String,
    /// The program that command starts, without its folder.
    pub program: String,
    /// Where to start it, if the file says.
    pub dir: Option<String>,
    /// Asks for a terminal.
    pub terminal: bool,
    /// Not turned off.
    pub on: bool,
    /// Its program is there.
    pub installed: bool,
    /// The file that counts is in the user's folder.
    pub mine: bool,
    /// hyprcustard added it, for an app the user picked.
    pub added: bool,
    /// The file that counts is one of hyprcustard's that keeps a system
    /// entry off.
    pub hidden_by_us: bool,
    /// A file for it is outside the user's folder too.
    pub system: bool,
}

impl Entry {
    /// The Flatpak app it starts, by id, if it is one.
    fn flatpak(&self) -> Option<String> {
        apps::flatpak_id(&self.exec).filter(|_| self.program == "flatpak")
    }
}

/// What was found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// The entries for this desktop, by name.
    pub entries: Vec<Entry>,
    /// How many are only for other desktops.
    pub elsewhere: usize,
    /// systemd starts them already, in this session.
    pub systemd: bool,
}

/// `$XDG_CONFIG_HOME/autostart` and the system's.
fn dirs(places: &Places) -> impl Iterator<Item = PathBuf> + '_ {
    places.config.iter().map(|d| d.join("autostart"))
}

/// Whether an entry's `OnlyShowIn` and `NotShowIn` let it start here.
fn for_here(get: &dyn Fn(&str) -> Option<String>, desktops: &[String]) -> bool {
    let has = |key: &str| {
        get(key).map(|v| {
            v.split(';').any(|d| !d.is_empty() && desktops.contains(&d.trim().to_lowercase()))
        })
    };
    has("OnlyShowIn").unwrap_or(true) && !has("NotShowIn").unwrap_or(false)
}

impl Scan {
    /// Read the folders, and ask systemd whether it starts them.
    pub fn read(places: &Places) -> Scan {
        let mut scan = Scan::read_files(places);
        scan.systemd = systemd_runs();
        scan
    }

    fn read_files(places: &Places) -> Scan {
        let langs = apps::languages();
        // The first folder's file is the one that counts.
        let mut found: BTreeMap<String, (usize, PathBuf, bool)> = BTreeMap::new();
        for (i, dir) in dirs(places).enumerate() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if !name.ends_with(".desktop") {
                    continue;
                }
                found.entry(name).and_modify(|f| f.2 = true).or_insert((i, e.path(), false));
            }
        }
        let mut scan = Scan::default();
        for (id, (i, path, system)) in found {
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let all = sections(&text);
            let Some(entry) = all.get(SECTION) else { continue };
            let get = |key: &str| entry.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string());
            if get("Type").is_some_and(|t| t != "Application") {
                continue;
            }
            if !for_here(&get, &places.desktops) {
                scan.elsewhere += 1;
                continue;
            }
            let Some(exec) = get("Exec") else { continue };
            let Some(prog) = program(&exec) else { continue };
            let yes = |key: &str| get(key).is_some_and(|v| v == "true");
            let there = |p: &str| cfg!(test) || paths::which(p).is_some();
            let name = langs
                .iter()
                .find_map(|l| get(&format!("Name[{l}]")))
                .or_else(|| get("Name"))
                .unwrap_or_else(|| id.trim_end_matches(".desktop").to_string());
            scan.entries.push(Entry {
                name,
                program: base(&prog).to_string(),
                dir: get("Path").filter(|p| !p.is_empty()),
                terminal: yes("Terminal"),
                on: !yes("Hidden") && get("X-GNOME-Autostart-enabled").is_none_or(|v| v != "false"),
                installed: there(&prog) && get("TryExec").is_none_or(|t| there(&t)),
                mine: i == 0,
                added: yes(ADDED),
                hidden_by_us: yes(HIDES),
                system: system || i > 0,
                exec,
                id,
            });
        }
        scan.entries.sort_by_key(|e| (e.name.to_lowercase(), e.id.clone()));
        scan
    }

    fn entry(&self, id: &str) -> Result<&Entry> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| Error::other(format!("no app called {id} asks to start at login")))
    }
}

/// Whether systemd starts the entries in this session, as it does under
/// uwsm.
pub fn systemd_runs() -> bool {
    if cfg!(test) {
        return false;
    }
    std::process::Command::new("systemctl")
        .args(["--user", "is-active", "--quiet", "xdg-desktop-autostart.target"])
        .status()
        .is_ok_and(|s| s.success())
}

/// The user's lines that start the entries with dex.
pub fn dex_lines(lines: &[Line]) -> Vec<Line> {
    lines
        .iter()
        .filter(|l| l.runs("dex") && (l.text.contains(" -a") || l.text.contains("--autostart")))
        .cloned()
        .collect()
}

/// A line of the user's config that starts `entry`'s program already: its
/// app, where that is Flatpak's.
pub fn started_by<'a>(entry: &Entry, lines: &'a [Line]) -> Option<&'a Line> {
    let flatpak = entry.flatpak();
    let word = flatpak.as_deref().unwrap_or(&entry.program);
    lines.iter().find(|l| l.runs(word))
}

/// The entry that starts what `start`, a line of the user's, does: with the
/// line turned off, it is this that starts it.
pub fn entry_beside<'a>(scan: &'a Scan, start: &ConfigStart) -> Option<&'a Entry> {
    scan.entries.iter().find(|e| {
        e.on && e.installed
            && match (&start.flatpak, e.flatpak()) {
                (None, None) => start.program.as_ref() == Some(&e.program),
                (mine, theirs) => *mine == theirs,
            }
    })
}

/// The entries to start: on, installed, and not started by a line of the
/// user's already.
pub fn to_start<'a>(scan: &'a Scan, lines: &[Line]) -> Vec<&'a Entry> {
    scan.entries.iter().filter(|e| e.on && e.installed && started_by(e, lines).is_none()).collect()
}

/// Where a line is, to tell the user.
fn at(line: &Line) -> String {
    if line.file.is_empty() {
        format!("line {}", line.number)
    } else {
        format!("{}, line {}", line.file, line.number)
    }
}

/// What starts the entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Runner {
    /// systemd, as under uwsm.
    Systemd,
    /// A line of the user's that runs dex.
    Dex(Vec<Line>),
    /// hyprcustard's block.
    Ours,
    /// Nothing.
    Nobody,
}

/// What starts the entries, from the scan, the user's lines and whether the
/// block starts them.
pub fn runner(scan: &Scan, lines: &[Line], ours: bool) -> Runner {
    let dex = dex_lines(lines);
    if scan.systemd {
        Runner::Systemd
    } else if !dex.is_empty() {
        Runner::Dex(dex)
    } else if ours {
        Runner::Ours
    } else {
        Runner::Nobody
    }
}

/// The user's file for `id`.
fn mine(places: &Places, id: &str) -> PathBuf {
    places.config[0].join("autostart").join(id)
}

/// Turn the entry `id` on or off. Says what happened.
pub fn set_on(places: &Places, scan: &Scan, id: &str, on: bool, keep: usize) -> Result<String> {
    let entry = scan.entry(id)?;
    let path = mine(places, id);
    if entry.mine {
        let text = text_of(&path)?;
        if on && entry.hidden_by_us {
            // The system's file counts again.
            std::fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
        } else {
            let next = if on {
                ini_unset(&text, SECTION, &["Hidden", "X-GNOME-Autostart-enabled"])
            } else {
                ini_set(&text, SECTION, &[("Hidden", "true")])
            };
            write(&path, &text, &next, keep)?;
        }
    } else if on {
        // The system's own file turns it off: a copy of it that does not.
        let system = dirs(places).skip(1).map(|d| d.join(id)).find(|p| p.is_file());
        let system = system.ok_or_else(|| Error::other(format!("{id} has no file to copy")))?;
        let text = paths::read_to_string(&system)?;
        let next = ini_unset(&text, SECTION, &["Hidden", "X-GNOME-Autostart-enabled"]);
        write(&path, "", &next, keep)?;
    } else {
        let text = format!(
            "# Written by hyprcustard: keeps {} from starting at login. Turn it on again\n\
             # on hyprcustard's Default apps page, or delete this file.\n\
             [{SECTION}]\nType=Application\nName={}\nExec={}\nHidden=true\n{HIDES}=true\n",
            entry.name, entry.name, entry.exec
        );
        write(&path, "", &text, keep)?;
    }
    Ok(if on {
        format!("{} starts at login again", entry.name)
    } else {
        format!("{} no longer starts at login", entry.name)
    })
}

/// Have the installed app `app` start at login. Says what happened.
pub fn add(places: &Places, apps: &apps::Scan, app: &str, keep: usize) -> Result<String> {
    let app = apps
        .menu()
        .into_iter()
        .find(|a| a.id == app)
        .ok_or_else(|| Error::other(format!("{app} is not an installed app")))?;
    let path = mine(places, &app.id);
    if path.exists() {
        return Err(Error::other(format!("{} has an entry already", app.name)));
    }
    let text = paths::read_to_string(&app.path)?;
    // Its menu entry may be for one desktop only (`OnlyShowIn=KDE;`): the
    // copy is for this one, which is what was asked.
    let next = ini_unset(
        &text,
        SECTION,
        &["Hidden", "X-GNOME-Autostart-enabled", "OnlyShowIn", "NotShowIn"],
    );
    let next = ini_set(&next, SECTION, &[(ADDED, "true")]);
    write(&path, "", &next, keep)?;
    Ok(format!("{} starts at login from now on", app.name))
}

/// Take out an entry hyprcustard added. Says what happened.
pub fn remove(places: &Places, scan: &Scan, id: &str) -> Result<String> {
    let entry = scan.entry(id)?;
    if !entry.added {
        return Err(Error::other(format!(
            "{} was not added here; turn it off instead",
            entry.name
        )));
    }
    let path = mine(places, id);
    std::fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
    Ok(format!("{} no longer starts at login", entry.name))
}

/// The command that starts `entry`: its `Exec` line without the places for
/// files, in the terminal if it asks for one.
pub fn command(entry: &Entry, apps: Option<&apps::Scan>) -> Option<Vec<String>> {
    let command = apps::bare(&entry.exec);
    if command.is_empty() {
        return None;
    }
    if entry.terminal {
        return apps?.in_terminal(command);
    }
    Some(command)
}

/// What to call a start line of the user's: the app it starts, by its own
/// name where one is installed, else the program, else the line.
/// A terminal running a program is called by both, as "btop in kitty".
pub fn config_label(start: &ConfigStart, apps: Option<&apps::Scan>) -> String {
    let Some(p) = &start.program else { return start.text.clone() };
    if let Some(id) = &start.flatpak {
        return apps.and_then(|a| a.flatpak_name(id)).unwrap_or(id).to_string();
    }
    let name = apps.and_then(|a| a.name_for(p)).unwrap_or(p);
    match &start.inside {
        Some(inside) if apps.is_some_and(|a| a.is_terminal(p)) => format!("{inside} in {name}"),
        _ => name.to_string(),
    }
}

/// The page's section.
pub fn view(
    scan: &Scan,
    lines: &[Line],
    starts: &[ConfigStart],
    ours: bool,
    apps: Option<&apps::Scan>,
) -> Value {
    let runner = runner(scan, lines, ours);
    let starting = to_start(scan, lines);
    let status = match &runner {
        Runner::Systemd => {
            "systemd starts these with your session, so nothing more is needed.".into()
        }
        Runner::Dex(lines) => format!("dex starts these, from {}.", at(&lines[0])),
        Runner::Ours => "hyprcustard starts these at login.".to_string(),
        Runner::Nobody if starting.is_empty() => {
            "Hyprland does not start these by itself. Nothing here needs starting now.".into()
        }
        Runner::Nobody => {
            "Hyprland does not start these by itself, so none of them starts now.".to_string()
        }
    };
    let names: Vec<&str> = scan.entries.iter().map(|e| e.id.as_str()).collect();
    let addable: Vec<&apps::App> = apps
        .map(|a| a.menu().into_iter().filter(|a| !names.contains(&a.id.as_str())).collect())
        .unwrap_or_default();
    json!({
        "status": status,
        "runner": match runner {
            Runner::Systemd => "systemd",
            Runner::Dex(_) => "dex",
            Runner::Ours => "ours",
            Runner::Nobody => "nobody",
        },
        "entries": scan.entries.iter().map(|e| {
            let line = started_by(e, lines);
            let mut notes = Vec::new();
            if !e.installed {
                notes.push(format!("{} is not installed.", e.program));
            }
            if let Some(line) = line {
                notes.push(format!(
                    "Your config starts it already, {}; it is not started twice.",
                    at(line)
                ));
            }
            if e.terminal && apps.is_some_and(|a| a.in_terminal(Vec::new()).is_none()) {
                notes.push("It needs a terminal, and none was found.".into());
            }
            json!({
                "id": e.id,
                "name": e.name,
                "exec": e.exec,
                "on": e.on,
                "added": e.added,
                "notes": notes,
            })
        }).collect::<Vec<_>>(),
        "config": starts.iter().map(|s| json!({
            "file": s.file,
            "number": s.number,
            "text": s.text,
            "on": s.on,
            "alone": s.alone,
            "name": config_label(s, apps),
            "named": s.program.is_some(),
        })).collect::<Vec<_>>(),
        "elsewhere": scan.elsewhere,
        "addIds": addable.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
        "addLabels": addable.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> (tempfile::TempDir, Places) {
        let dir = tempfile::tempdir().unwrap();
        let places = Places {
            config: vec![dir.path().join("home"), dir.path().join("etc")],
            data: vec![dir.path().join("data")],
            desktops: vec!["hyprland".into()],
        };
        (dir, places)
    }

    fn put(places: &Places, i: usize, id: &str, body: &str) {
        let dir = places.config[i].join("autostart");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(id), format!("[Desktop Entry]\nType=Application\n{body}")).unwrap();
    }

    fn line(config: &str) -> Vec<Line> {
        crate::desktop::lines(config)
    }

    #[test]
    fn config_lines_turn_off_and_on_and_stay_where_they_are() {
        let config = "local terminal = \"kitty\"\n\
                      hl.on(\"hyprland.start\", function()\n    \
                      hl.exec_cmd(\"uwsm app -- \" .. terminal)\n    \
                      hl.exec_cmd(\"uwsm app -- env A=1 /usr/bin/steam -silent\") -- games\n    \
                      hl.exec_cmd(\"sleep 2; foo\")\n\
                      end)\n\
                      hl.bind(\"SUPER + Return\", hl.dsp.exec_cmd(terminal))\n";
        let starts = config_starts(config);
        let seen: Vec<(usize, Option<&str>, bool)> =
            starts.iter().map(|s| (s.number, s.program.as_deref(), s.on)).collect();
        assert_eq!(run_inside("kitty btop", "kitty").as_deref(), Some("btop"));
        assert_eq!(run_inside("/usr/bin/foot -e /usr/bin/yazi ~", "foot").as_deref(), Some("yazi"));
        assert_eq!(run_inside("kitty --class x btop", "kitty"), None);
        assert_eq!(run_inside("kitty", "kitty"), None);
        // The key binding is not a start; a chain has no one program.
        assert_eq!(seen, [(3, Some("kitty"), true), (4, Some("steam"), true), (5, None, true)]);

        let steam = &starts[1].text;
        let off = set_line(config, 4, steam, false).unwrap();
        assert!(off.contains(&format!("\n    {OFF}hl.exec_cmd(\"uwsm app -- env A=1")), "{off}");
        assert_eq!(off.lines().count(), config.lines().count());
        let again = config_starts(&off);
        assert_eq!((again[1].number, again[1].on, &again[1].text), (4, false, steam));
        // Turning it off twice changes nothing more; on gives the line back.
        assert_eq!(set_line(&off, 4, steam, false).unwrap(), off);
        assert_eq!(set_line(&off, 4, steam, true).unwrap(), config);
        assert_eq!(all_on(&off), config);
        // A line that changed since the page read it, or a key, is refused.
        assert!(set_line(config, 4, "hl.exec_cmd(\"steam\")", false).is_err());
        assert!(set_line(
            config,
            7,
            "hl.bind(\"SUPER + Return\", hl.dsp.exec_cmd(terminal))",
            false
        )
        .is_err());
    }

    #[test]
    fn entries_for_other_desktops_are_only_counted() {
        let (_dir, places) = places();
        put(&places, 1, "a.desktop", "Name=Nextcloud\nExec=nextcloud --background\n");
        put(&places, 1, "b.desktop", "Name=GNOME only\nExec=b\nOnlyShowIn=GNOME;Unity;\n");
        put(&places, 1, "c.desktop", "Name=Not here\nExec=c\nNotShowIn=Hyprland;\n");
        put(&places, 1, "d.desktop", "Name=Off\nExec=d\nX-GNOME-Autostart-enabled=false\n");
        put(
            &places,
            0,
            "e.desktop",
            "Name=Discord\nExec=env A=1 /opt/discord %U\nTerminal=false\n",
        );
        let scan = Scan::read_files(&places);
        let names: Vec<&str> = scan.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Discord", "Nextcloud", "Off"]);
        assert_eq!(scan.elsewhere, 2);
        let discord = &scan.entries[0];
        assert!(discord.on && discord.mine && !discord.system);
        assert_eq!(discord.program, "discord");
        assert_eq!(command(discord, None).unwrap(), ["env", "A=1", "/opt/discord"]);
        assert!(!scan.entries[2].on);
        let start: Vec<&str> = to_start(&scan, &[]).iter().map(|e| e.id.as_str()).collect();
        assert_eq!(start, ["e.desktop", "a.desktop"]);
    }

    #[test]
    fn turning_a_system_entry_off_and_on_leaves_its_file_alone() {
        let (_dir, places) = places();
        let body = "Name=Nextcloud\nExec=nextcloud --background\n";
        put(&places, 1, "n.desktop", body);
        let system = std::fs::read_to_string(places.config[1].join("autostart/n.desktop")).unwrap();
        let scan = Scan::read_files(&places);
        set_on(&places, &scan, "n.desktop", false, 0).unwrap();
        let scan = Scan::read_files(&places);
        let e = &scan.entries[0];
        assert!(!e.on && e.mine && e.hidden_by_us && e.system && e.name == "Nextcloud");
        set_on(&places, &scan, "n.desktop", true, 0).unwrap();
        assert!(!places.config[0].join("autostart/n.desktop").exists());
        let scan = Scan::read_files(&places);
        assert!(scan.entries[0].on && !scan.entries[0].mine);
        let after = std::fs::read_to_string(places.config[1].join("autostart/n.desktop")).unwrap();
        assert_eq!(after, system);
    }

    #[test]
    fn only_a_line_of_its_own_turns_off() {
        let text = "\
hl.exec_cmd(\"kitty\", {
    workspace = 2,
})
hl.exec_cmd(\"foot\", { workspace = 3 }) -- mine
hl.on(\"hyprland.start\", function() hl.exec_cmd(\"waybar\")
    hl.exec_cmd(\"dunst\")
    if x then hl.exec_cmd(\"a\") else hl.exec_cmd(\"b\") end
    if y then
        hl.exec_cmd(\"c (\")
    else hl.exec_cmd(\"d\")
    end
    hl.exec_cmd(\"e\") end)
local pid =
    hl.exec_cmd(\"f\")
both(1,
    hl.exec_cmd(\"g\")
)
hl.exec_cmd([[h]])
hl.exec_cmd([[i
    exec j]])
hl.exec_cmd(\"k\")
";
        let on: Vec<usize> =
            config_starts(text).into_iter().filter(|s| s.alone).map(|s| s.number).collect();
        assert_eq!(on, [4, 6, 7, 9, 18, 21]);
        for s in config_starts(text) {
            let off = set_line(text, s.number, &s.text, false);
            assert_eq!(off.is_ok(), s.alone, "{}", s.text);
            // Off, it can always be turned on again.
            if let Ok(off) = off {
                let s = config_starts(&off).into_iter().find(|o| o.number == s.number).unwrap();
                assert!(!s.on && s.alone);
                assert_eq!(set_line(&off, s.number, &s.text, true).unwrap(), text);
            }
        }
    }

    #[test]
    fn flatpak_apps_and_window_rules_are_told_apart() {
        let text = "hl.exec_cmd(\"flatpak run --branch=stable com.spotify.Client\")\n\
                    hl.exec_cmd(\"[workspace 2 silent] uwsm app -- firefox\")\n";
        let starts = config_starts(text);
        assert_eq!(starts[0].flatpak.as_deref(), Some("com.spotify.Client"));
        assert_eq!(config_label(&starts[0], None), "com.spotify.Client");
        assert_eq!(config_label(&starts[1], None), "firefox");

        let entry = |name: &str, exec: &str| Entry {
            id: format!("{name}.desktop"),
            name: name.into(),
            exec: exec.into(),
            program: base(&program(exec).unwrap()).into(),
            on: true,
            installed: true,
            ..Default::default()
        };
        let scan = Scan {
            entries: vec![
                entry("Bottles", "/usr/bin/flatpak run com.usebottles.bottles"),
                entry("Spotify", "/usr/bin/flatpak run com.spotify.Client"),
                entry("Firefox", "firefox %u"),
            ],
            ..Default::default()
        };
        // One Flatpak app's line does not start them all.
        let lines = crate::desktop::lines(text);
        let left: Vec<&str> = to_start(&scan, &lines).iter().map(|e| e.name.as_str()).collect();
        assert_eq!(left, ["Bottles"]);
        // And with its line off, it is its own entry that starts it.
        assert_eq!(entry_beside(&scan, &starts[0]).unwrap().name, "Spotify");
        assert_eq!(entry_beside(&scan, &starts[1]).unwrap().name, "Firefox");
        let other = config_starts("hl.exec_cmd(\"dunst\")\n");
        assert!(entry_beside(&scan, &other[0]).is_none());
    }

    #[test]
    fn a_users_own_entry_is_turned_off_in_place() {
        let (_dir, places) = places();
        put(&places, 0, "s.desktop", "Name=Steam\nExec=steam -silent\n");
        let scan = Scan::read_files(&places);
        set_on(&places, &scan, "s.desktop", false, 0).unwrap();
        let scan = Scan::read_files(&places);
        assert!(!scan.entries[0].on);
        let text = std::fs::read_to_string(places.config[0].join("autostart/s.desktop")).unwrap();
        assert!(text.contains("Exec=steam -silent") && text.contains("Hidden=true"), "{text}");
        set_on(&places, &scan, "s.desktop", true, 0).unwrap();
        let scan = Scan::read_files(&places);
        assert!(scan.entries[0].on);
        // Not one hyprcustard added, so it is not removed.
        assert!(remove(&places, &scan, "s.desktop").is_err());
        // A system entry turned off by its own file comes on as a copy.
        put(&places, 1, "g.desktop", "Name=Geo\nExec=geo\nHidden=true\n");
        let scan = Scan::read_files(&places);
        set_on(&places, &scan, "g.desktop", true, 0).unwrap();
        let scan = Scan::read_files(&places);
        assert!(scan.entries.iter().find(|e| e.id == "g.desktop").unwrap().on);
    }

    #[test]
    fn a_line_of_theirs_or_dex_or_systemd_changes_what_starts() {
        let (_dir, places) = places();
        put(&places, 1, "n.desktop", "Name=Nextcloud\nExec=nextcloud --background\n");
        let mut scan = Scan::read_files(&places);
        let theirs = line("hl.on(\"hyprland.start\", function() hl.exec_cmd(\"nextcloud\") end)\n");
        assert!(to_start(&scan, &theirs).is_empty());
        assert_eq!(runner(&scan, &theirs, false), Runner::Nobody);
        assert_eq!(runner(&scan, &[], true), Runner::Ours);
        let dex = line("hl.exec_cmd(\"dex -a -e Hyprland\")\n");
        assert!(matches!(runner(&scan, &dex, true), Runner::Dex(_)));
        let v = view(&scan, &theirs, &[], false, None);
        assert!(v["entries"][0]["notes"][0].as_str().unwrap().contains("line 1"), "{v}");
        scan.systemd = true;
        assert_eq!(runner(&scan, &dex, true), Runner::Systemd);
    }
}
