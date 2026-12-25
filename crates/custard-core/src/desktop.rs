//! The Overview page: each part of a desktop, and what fills it.
//!
//! Hyprland brings windows and workspaces; a bar, a launcher, a lock screen
//! and the rest are programs of the user's choosing. This module says which
//! one fills each part: hyprcustard's own piece, a program of the user's, or
//! none. None is a fine answer, so an empty part is never a warning; only
//! something that is meant to run and does not is.
//!
//! Nothing is installed from here. A missing program is named, and for one
//! that is installed and not started, its start line is offered: to copy, or
//! to add in a managed block ([`MARKERS`]) that can be taken out again.

use std::collections::BTreeSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::block::{self, Markers};
use crate::error::Result;
use crate::model::lua_quote;
use crate::notify::Serving;
use crate::walls::startup::{has_word, lines_outside_blocks, lua_string, quote};
use crate::{bar, bar_keys, paths};

/// The block's markers.
pub const MARKERS: Markers = Markers {
    begin: "-- >>> HyprCustard desktop (managed by hyprcustard) >>>",
    end: "-- <<< HyprCustard desktop (managed by hyprcustard) <<<",
    name: "HyprCustard desktop",
};

/// The page's groups, in order.
pub const GROUPS: &[(&str, &str)] = &[
    ("screen", "On screen"),
    ("security", "Security and power"),
    ("tools", "Tools"),
    ("session", "Session"),
];

/// Wallpaper programs, by the process that draws.
const WALLPAPERS: &[(&str, &str)] = &[
    ("awww-daemon", "awww"),
    ("swww-daemon", "swww"),
    ("hyprpaper", "hyprpaper"),
    ("swaybg", "swaybg"),
    ("mpvpaper", "mpvpaper"),
    ("wpaperd", "wpaperd"),
    ("wbg", "wbg"),
    ("linux-wallpaperengine", "linux-wallpaperengine"),
];

/// Launchers a key binding can name, with the menus that can be one.
const LAUNCHERS: &[&str] = &["rofi", "wofi", "bemenu", "dmenu", "tofi"];

/// Screen lockers, best known first.
const LOCKERS: &[&str] = &["hyprlock", "swaylock", "gtklock", "waylock"];

/// Programs that act when the machine is left alone.
const IDLERS: &[&str] = &["hypridle", "swayidle"];

/// Programs that ask for a password when an app needs one, as their
/// processes are named, with the package and the systemd user unit, if any.
const AGENTS: &[(&str, &str, Option<&str>)] = &[
    ("hyprpolkitagent", "hyprpolkitagent", Some("hyprpolkitagent.service")),
    ("polkit-gnome-authentication-agent-1", "polkit-gnome", None),
    ("polkit-kde-authentication-agent-1", "polkit-kde-agent", Some("plasma-polkit-agent.service")),
    ("polkit-mate-authentication-agent-1", "mate-polkit", None),
    ("lxqt-policykit-agent", "lxqt-policykit", None),
    ("lxpolkit", "lxpolkit", None),
    ("xfce-polkit", "xfce-polkit", None),
    ("cosmic-osd", "cosmic-osd", None),
    ("soteria", "soteria", None),
];

/// Screenshot tools, with a command that takes a picture of an area.
const SHOOTERS: &[(&str, &str)] = &[
    ("hyprshot", "hyprshot -m region"),
    ("grimblast", "grimblast copysave area"),
    ("flameshot", "flameshot gui"),
    ("wayshot", ""),
    ("satty", ""),
    ("grim", ""),
];

/// Programs that keep a clipboard history. Some run as `wl-paste --watch
/// <program>`, so their name is an argument there.
const HISTORIES: &[&str] = &["cliphist", "clipse", "copyq", "clipman", "clipvault"];

/// hyprcustard's clipboard keeper, as it runs and as a line starts it. Among
/// the running programs it goes by this whole line.
const KEEPER: &str = "custard-watch --keep-clipboard";
/// What to call it, beside other clipboard programs.
const KEEPER_NAME: &str = "hyprcustard's clipboard keeper";

/// Where programs live that are not meant to be typed.
const LIBEXEC: &[&str] = &["/usr/lib", "/usr/libexec", "/usr/local/lib", "/usr/local/libexec"];

/// What was found about the machine: processes and files, read when the
/// page asks.
#[derive(Debug, Clone, Default)]
pub struct Scan {
    /// Programs running in this session, by name, without their folders.
    pub running: BTreeSet<String>,
    /// Programs that `wl-paste --watch` hands each copy to.
    pub watching: BTreeSet<String>,
    /// Programs on `PATH`, of the ones this module knows.
    pub installed: BTreeSet<String>,
    /// Who serves notifications.
    pub serving: Serving,
    /// A notification daemon the session bus starts when one is needed.
    pub on_demand: Option<String>,
    /// Enabled systemd user units.
    pub units: BTreeSet<String>,
    /// Whether hyprlock and hypridle have a config; both quit without one.
    pub lock_config: bool,
    /// See `lock_config`.
    pub idle_config: bool,
    /// A password prompt that is installed: its package, and the command
    /// that starts it.
    pub agent: Option<(String, String)>,
    /// Hyprland's screen sharing portal is installed.
    pub portal: bool,
    /// uwsm runs this session ([`crate::uwsm::session`]).
    pub uwsm: bool,
}

impl Scan {
    /// Look at the machine: a pass over `/proc`, a question to the session
    /// bus and a few files.
    pub fn read() -> Scan {
        if cfg!(test) {
            return Scan::default();
        }
        let (running, watching) = processes();
        let data = data_dirs();
        Scan {
            running,
            watching,
            installed: LOCKERS
                .iter()
                .chain(IDLERS)
                .chain(HISTORIES)
                .copied()
                .chain(SHOOTERS.iter().map(|(p, _)| *p))
                .chain([
                    "wl-paste",
                    "fsc",
                    "wl-clip-persist",
                    "uwsm",
                    crate::colors::follow::PROGRAM,
                ])
                .filter(|p| paths::which(p).is_some())
                .map(str::to_string)
                .collect(),
            serving: crate::notify::serving(),
            on_demand: on_demand(&data),
            units: units(),
            lock_config: has_config("hyprlock.conf"),
            idle_config: has_config("hypridle.conf"),
            agent: installed_agent(Path::new("/"), &data),
            portal: data
                .iter()
                .any(|d| d.join("xdg-desktop-portal/portals/hyprland.portal").is_file()),
            uwsm: crate::uwsm::session(),
        }
    }

    fn runs(&self, name: &str) -> bool {
        self.running.contains(name)
    }

    fn has(&self, name: &str) -> bool {
        self.installed.contains(name)
    }
}

/// This user's programs on this display: their names, and what
/// `wl-paste --watch` runs.
fn processes() -> (BTreeSet<String>, BTreeSet<String>) {
    let uid = std::fs::metadata("/proc/self").map(|m| m.uid()).ok();
    let mut names = BTreeSet::new();
    let mut watching = BTreeSet::new();
    for (pid, argv) in crate::colors::wallpaper::session_processes(false) {
        if std::fs::metadata(format!("/proc/{pid}")).map(|m| m.uid()).ok() != uid {
            continue;
        }
        read_argv(&argv, &mut names, &mut watching);
    }
    (names, watching)
}

/// The programs one command line runs: its own name, a script's when an
/// interpreter runs it, and what `wl-paste --watch` hands copies to.
fn read_argv(argv: &[String], names: &mut BTreeSet<String>, watching: &mut BTreeSet<String>) {
    let base = |a: &String| a.rsplit('/').next().unwrap_or(a).to_string();
    let Some(first) = argv.first().map(base) else { return };
    let interpreter = ["gjs", "gjs-console", "node", "bun", "bash", "sh"].contains(&first.as_str())
        || first.starts_with("python");
    if interpreter {
        // `bash -c "... waybar ..."` is not waybar: only a script's path.
        if let Some(script) = argv[1..].iter().find(|a| !a.starts_with('-')) {
            if script.starts_with('/') && !script.contains(' ') {
                names.insert(base(script));
            }
        }
    }
    if first == crate::colors::follow::PROGRAM
        && argv.get(1).map(String::as_str) == Some(crate::colors::follow::KEEP_CLIPBOARD)
    {
        names.insert(KEEPER.into());
    }
    if first == "wl-paste" {
        if let Some(i) = argv.iter().position(|a| a == "--watch" || a == "-w") {
            if let Some(program) = argv.get(i + 1) {
                watching.insert(base(program));
            }
        }
    }
    names.insert(first);
}

/// `XDG_DATA_HOME` and the `XDG_DATA_DIRS`.
pub(crate) fn data_dirs() -> Vec<PathBuf> {
    let dirs = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty());
    let dirs = dirs.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::iter::once(paths::data_home()).chain(dirs.split(':').map(PathBuf::from)).collect()
}

/// Whether Hyprland's own programs would find `name`, looking where they
/// look.
fn has_config(name: &str) -> bool {
    let dirs = std::env::var("XDG_CONFIG_DIRS").ok().filter(|v| !v.is_empty());
    std::iter::once(paths::apps_config_home())
        .chain(std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .chain(dirs.iter().flat_map(|d| d.split(':').map(PathBuf::from)))
        .chain([PathBuf::from("/etc/xdg")])
        .any(|d| d.join("hypr").join(name).is_file())
}

/// The notification daemon D-Bus starts by itself when an app sends
/// something and none is serving. With several, the bus picks, so none is
/// named.
fn on_demand(data: &[PathBuf]) -> Option<String> {
    let mut found = all_on_demand(data);
    (found.len() == 1).then(|| found.pop_first()).flatten()
}

/// Every notification daemon D-Bus can start by itself.
pub(crate) fn all_on_demand(data: &[PathBuf]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for dir in data {
        let Ok(rd) = std::fs::read_dir(dir.join("dbus-1/services")) else { continue };
        for entry in rd.filter_map(|e| e.ok()) {
            let Ok(text) = std::fs::read_to_string(entry.path()) else { continue };
            if !text.lines().any(|l| l.trim() == "Name=org.freedesktop.Notifications") {
                continue;
            }
            let exec = text.lines().find_map(|l| l.trim().strip_prefix("Exec="));
            let program = exec.and_then(|e| e.split_whitespace().next()).unwrap_or("");
            let name = program.rsplit('/').next().unwrap_or("");
            if !name.is_empty() {
                found.insert(name.to_string());
            }
        }
    }
    found
}

/// Enabled systemd user units, from the links that enable them, so nothing
/// is run to find out.
fn units() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for root in [paths::apps_config_home().join("systemd/user"), "/etc/systemd/user".into()] {
        let Ok(rd) = std::fs::read_dir(root) else { continue };
        for dir in rd.filter_map(|e| e.ok()) {
            let name = dir.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".wants") && !name.ends_with(".requires") {
                continue;
            }
            let Ok(rd) = std::fs::read_dir(dir.path()) else { continue };
            out.extend(
                rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()),
            );
        }
    }
    out
}

/// The first password prompt installed under `root`, and what starts it:
/// its systemd unit when it ships one, else the program itself.
fn installed_agent(root: &Path, data: &[PathBuf]) -> Option<(String, String)> {
    let under = |p: &str| root.join(p.trim_start_matches('/'));
    AGENTS.iter().find_map(|(program, package, unit)| {
        let unit = unit.filter(|u| {
            under("/usr/lib/systemd/user").join(u).is_file()
                || data.iter().any(|d| d.join("systemd/user").join(u).is_file())
        });
        if let Some(unit) = unit {
            let unit = unit.trim_end_matches(".service");
            return Some((package.to_string(), format!("systemctl --user start {unit}")));
        }
        let file = LIBEXEC
            .iter()
            .flat_map(|d| [under(d).join(program), under(d).join(package).join(program)])
            .chain([under("/usr/bin").join(program)])
            .find(|p| p.is_file())?;
        Some((package.to_string(), quote(&file.to_string_lossy())))
    })
}

/// A line of the user's config that runs something.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    /// 1-based.
    pub number: usize,
    /// The line, trimmed.
    pub text: String,
    /// The file it is in, from the config's folder: empty for
    /// `hyprland.lua` itself.
    pub file: String,
    /// The command it runs, with a name like `menu` looked up.
    #[serde(skip)]
    command: String,
    /// Whether a key runs it, rather than the start of the session.
    #[serde(skip)]
    key: bool,
}

impl Line {
    /// The command it runs, as far as it could be read; else the line.
    pub fn command(&self) -> &str {
        &self.command
    }

    /// Whether the start of the session runs it, rather than a key.
    pub fn at_login(&self) -> bool {
        !self.key
    }

    /// Whether it starts `program` with the session, rather than on a key.
    pub fn runs(&self, program: &str) -> bool {
        !self.key && has_word(&self.command, program)
    }
}

/// Every line of `text` that runs a command, at login or on a key, outside
/// comments and managed blocks.
pub fn lines(text: &str) -> Vec<Line> {
    // Each `hl.bind(...)` whole, as one may run over several lines.
    let binds: Vec<(usize, usize)> = text
        .match_indices("hl.bind(")
        .filter_map(|(at, call)| Some((at, crate::import::match_paren(text, at + call.len() - 1)?)))
        .collect();
    let in_bind = |l: &str| {
        let at = l.as_ptr() as usize - text.as_ptr() as usize;
        binds.iter().any(|(start, end)| *start <= at && at <= *end)
    };
    lines_outside_blocks(text)
        .filter_map(|(number, l)| {
            let t = l.trim();
            if t.starts_with("--") || t.starts_with('#') || !t.contains("exec") {
                return None;
            }
            let command = bar_keys::exec_arg(t)
                .and_then(|(a, b)| bar_keys::resolve(text, number, t[a..b].trim()))
                .unwrap_or_else(|| t.to_string());
            Some(Line {
                number,
                text: t.to_string(),
                file: String::new(),
                command,
                key: t.contains("bind") || in_bind(l),
            })
        })
        .collect()
}

/// How a part is doing, for its color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    /// Something fills it, and works.
    Ok,
    /// Nothing fills it, or what would is not in use. Not a problem.
    Off,
    /// Something is meant to fill it and does not.
    Warn,
}

/// Config lines a part offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offer {
    /// The lines, as they go in `hyprland.lua`.
    pub text: String,
    /// The commands behind them, for the managed block; empty for a key
    /// binding, which is only there to copy.
    #[serde(skip)]
    commands: Vec<String>,
    /// Whether the app can add them itself.
    pub addable: bool,
}

/// One part of the desktop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    /// Its name in commands.
    pub id: &'static str,
    /// Which of [`GROUPS`] it is in.
    pub group: &'static str,
    /// What the page calls it.
    pub label: &'static str,
    /// What fills it; empty for none.
    pub by: String,
    /// How that is doing, in a few words.
    pub status: String,
    /// See [`Tone`].
    pub tone: Tone,
    /// The page that sets it up; empty when there is none yet.
    pub page: &'static str,
    /// What the part does.
    pub about: &'static str,
    /// What was found, in full.
    pub detail: String,
    /// Packages that would fill it, named only while nothing is installed.
    pub packages: &'static str,
    /// The user's lines that run it.
    pub lines: Vec<Line>,
    /// Lines to add.
    pub offer: Option<Offer>,
    /// Whether the managed block starts it.
    pub added: bool,
    /// What a button of its own does, besides adding or copying lines.
    pub button: Option<Button>,
}

/// A part's button that runs a command of the page's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Button {
    /// What it says.
    pub label: &'static str,
    /// What it does, in full.
    pub tooltip: String,
    /// The command it runs.
    pub run: &'static str,
}

/// What the rest of the app knows already.
#[derive(Debug, Clone, Default)]
pub struct Known {
    /// hyprcustard's bar: set up, running, started at login.
    pub bar_installed: bool,
    /// See `bar_installed`.
    pub bar_running: bool,
    /// See `bar_installed`.
    pub bar_at_login: bool,
    /// The bar is to show notifications.
    pub bar_notifies: bool,
    /// What the Keys page has put on a key.
    pub keys: BTreeSet<&'static str>,
    /// A key opens the bar's launcher.
    pub launcher_key: bool,
    /// The bar has a launcher button.
    pub launcher_button: bool,
    /// What the bar's power menu runs to lock, once the machine was read.
    pub lock: String,
    /// What opens links, folders and text, and the terminal: each app's
    /// name, and whether it was chosen. Empty until the apps were read.
    pub apps: Vec<(String, bool)>,
    /// The user's lines that bind a launcher, as text.
    pub launcher_binds: Vec<(usize, String)>,
    /// The keyring, once the Default apps page read it.
    pub keyring: Option<crate::keyring::Scan>,
    /// The apps that ask to start at login, once it read them.
    pub login: Option<crate::login_apps::Scan>,
}

/// The name shown for the app's bar.
const OUR_BAR: &str = "hyprcustard's bar";

/// What fills each part, in the page's order. Without a `scan` every part
/// is still being checked.
pub fn parts(scan: Option<&Scan>, lines: &[Line], known: &Known, config: &str) -> Vec<Part> {
    let mut out = vec![
        part("bar", "screen", "Bar", "bar", "The clock, workspaces, tray and system status."),
        part(
            "notifications",
            "screen",
            "Notifications",
            "notifications",
            "Pops up what apps have to say.",
        ),
        part("launcher", "screen", "Launcher", "bar", "Starts apps by typing their name."),
        part("wallpaper", "screen", "Wallpaper", "wallpaper", "Draws the picture behind it all."),
        part(
            "assistant",
            "screen",
            "Assistant",
            "fishsticks",
            "A voice assistant, for those who want one. Nothing else needs it.",
        ),
        part("lock", "security", "Lock screen", "lock", "Keeps others out while you are away."),
        part(
            "idle",
            "security",
            "Idle",
            "lock",
            "Dims, locks or turns off the screen when nobody is using it.",
        ),
        part(
            "polkit",
            "security",
            "Password prompts",
            "",
            "Asks for your password when an app needs administrator rights. Without one, \
             those apps fail with no word of why.",
        ),
        part(
            "keyring",
            "security",
            "Keyring",
            "apps",
            "Keeps the passwords apps save, such as your browser's, mail's and Git's, behind \
             one password. Without one, apps ask each time or keep them in plain files.",
        ),
        part(
            "apps",
            "tools",
            "Default apps",
            "apps",
            "The browser, file manager, editor and other apps that links and files open in.",
        ),
        part(
            crate::login_apps::PART,
            "tools",
            "Apps at login",
            "apps",
            "Starts the apps that ask to start with the session, such as a chat or sync app. \
             Hyprland does not start them by itself.",
        ),
        part("screenshots", "tools", "Screenshots", "keys", "Takes pictures of the screen."),
        part(
            "clipboard",
            "tools",
            "Clipboard",
            "",
            "Copy and paste work without any program. One of these adds a history, or keeps \
             what was copied after its app closes.",
        ),
        part(
            "portal",
            "tools",
            "Screen sharing",
            "",
            "Lets browsers and video calls show your screen, and sandboxed apps take \
             screenshots.",
        ),
        part(
            "uwsm",
            "session",
            "Session manager",
            "",
            "uwsm, the Universal Wayland Session Manager, can run Hyprland and your apps as \
             systemd units, so they start and stop in order. Optional: Hyprland runs as well \
             without it.",
        ),
    ];
    let Some(scan) = scan else {
        for p in &mut out {
            p.status = "checking\u{2026}".into();
        }
        return out;
    };
    let added = started(config);
    let find = Finder { scan, lines, known };
    for p in &mut out {
        let commands: Vec<&str> =
            added.iter().filter(|(id, _)| id == p.id).map(|(_, c)| c.as_str()).collect();
        p.added = !commands.is_empty();
        match p.id {
            "bar" => find.bar(p),
            "notifications" => find.notifications(p),
            "launcher" => find.launcher(p),
            "wallpaper" => find.wallpaper(p),
            "assistant" => find.assistant(p),
            "lock" => find.lock(p),
            "idle" => find.idle(p),
            "polkit" => find.polkit(p),
            "keyring" => find.keyring(p),
            crate::login_apps::PART => find.login(p, p.added),
            "apps" => find.apps(p),
            "screenshots" => find.screenshots(p),
            "clipboard" => find.clipboard(p),
            "uwsm" => find.session(p),
            _ => find.portal(p),
        }
        // Added, and waiting for the next login: not a problem.
        let keeper = commands.contains(&KEEPER);
        if p.added && p.tone != Tone::Ok {
            // Named for what was added: nothing runs yet to be found by, or
            // it is another program of the user's that is not running.
            if p.by.is_empty() || keeper {
                p.by = added_name(&commands);
            }
            p.set(Tone::Off, "starts at login");
            let what = if keeper { KEEPER_NAME } else { &p.by };
            p.detail = format!("You added {what} here, and it starts at your next login.");
        } else if keeper && !scan.runs(KEEPER) {
            // Beside a program that already runs, which stays the card's name.
            p.detail = format!(
                "{} is running. You added {KEEPER_NAME} here, and it starts at your next login.",
                p.by
            );
        }
    }
    out
}

/// What to call the program `commands`, one part's in the block, start.
fn added_name(commands: &[&str]) -> String {
    if commands.iter().any(|c| *c == KEEPER || *c == crate::login_apps::COMMAND) {
        return "hyprcustard".into();
    }
    // cliphist is started by wl-paste, which watches for it.
    if let Some(name) = HISTORIES.iter().find(|n| commands.iter().any(|c| has_word(c, n))) {
        return name.to_string();
    }
    // The others are the program alone, by name or path, or a unit that
    // systemctl starts: the last word either way.
    let last = commands.first().and_then(|c| c.split_whitespace().last()).unwrap_or_default();
    let name = last.rsplit('/').next().unwrap_or(last);
    name.strip_suffix(".service").unwrap_or(name).into()
}

fn part(
    id: &'static str,
    group: &'static str,
    label: &'static str,
    page: &'static str,
    about: &'static str,
) -> Part {
    Part {
        id,
        group,
        label,
        by: String::new(),
        status: "not set up".into(),
        tone: Tone::Off,
        page,
        about,
        detail: String::new(),
        packages: "",
        lines: Vec::new(),
        offer: None,
        added: false,
        button: None,
    }
}

impl Part {
    fn set(&mut self, tone: Tone, status: &str) {
        self.tone = tone;
        self.status = status.into();
    }

    fn filled(&mut self, by: &str, tone: Tone, status: &str) {
        self.by = by.into();
        self.set(tone, status);
    }

    fn offer_start(&mut self, commands: &[&str]) {
        self.offer = Some(Offer {
            text: commands
                .iter()
                .map(|c| format!("hl.exec_cmd({})", lua_quote(c)))
                .collect::<Vec<_>>()
                .join("\n"),
            commands: commands.iter().map(|c| c.to_string()).collect(),
            addable: true,
        });
    }

    fn offer_key(&mut self, key: &str, command: &str) {
        self.offer = Some(Offer {
            text: format!("hl.bind({}, hl.dsp.exec_cmd({}))", lua_quote(key), lua_quote(command)),
            commands: Vec::new(),
            addable: false,
        });
    }
}

/// What to call a bar's process.
fn shown(process: &str) -> &str {
    if process == "qs" || process == "quickshell" {
        "Quickshell"
    } else {
        process
    }
}

struct Finder<'a> {
    scan: &'a Scan,
    lines: &'a [Line],
    known: &'a Known,
}

impl Finder<'_> {
    /// The user's lines that run `program`, on a key or at login.
    fn lines_for(&self, program: &str, key: bool) -> Vec<Line> {
        self.lines
            .iter()
            .filter(|l| l.key == key && has_word(&l.command, program))
            .cloned()
            .collect()
    }

    /// The first of `programs` a line runs, and those lines.
    fn named_in<'p>(&self, programs: &[&'p str], key: bool) -> Option<(&'p str, Vec<Line>)> {
        programs.iter().find_map(|p| {
            let lines = self.lines_for(p, key);
            (!lines.is_empty()).then_some((*p, lines))
        })
    }

    fn bar(&self, p: &mut Part) {
        let k = self.known;
        if k.bar_running {
            return p.filled(OUR_BAR, Tone::Ok, "running");
        }
        if let Some(name) = bar::BARS.iter().find(|b| self.scan.runs(b)) {
            p.lines = self.lines_for(name, false);
            return p.filled(shown(name), Tone::Ok, "running");
        }
        if k.bar_installed && k.bar_at_login {
            return p.filled(OUR_BAR, Tone::Warn, "not running");
        }
        if let Some((name, lines)) = self.named_in(bar::BARS, false) {
            p.lines = lines;
            return p.filled(shown(name), Tone::Warn, "not running");
        }
        if k.bar_installed {
            p.filled(OUR_BAR, Tone::Off, "not running");
        }
    }

    fn notifications(&self, p: &mut Part) {
        let serving = &self.scan.serving;
        if serving.bar && self.known.bar_running && self.known.bar_notifies {
            return p.filled(OUR_BAR, Tone::Ok, "running");
        }
        if !serving.by.is_empty() {
            let name = if serving.bar { "Quickshell" } else { &serving.by };
            return p.filled(name, Tone::Ok, "running");
        }
        if let Some(name) = &self.scan.on_demand {
            return p.filled(name, Tone::Ok, "starts on demand");
        }
        if self.known.bar_installed && self.known.bar_notifies {
            p.filled(OUR_BAR, Tone::Warn, "bar not running");
        }
    }

    fn launcher(&self, p: &mut Part) {
        let k = self.known;
        if k.bar_installed && k.launcher_key {
            return p.filled(OUR_BAR, Tone::Ok, "on a key");
        }
        if let Some((number, text)) = k.launcher_binds.first() {
            let bound = self.lines.iter().find(|l| l.key && l.number == *number && l.text == *text);
            let command = bound.map(|l| l.command.as_str()).unwrap_or(text);
            let name = LAUNCHERS
                .iter()
                .chain(bar_keys::LAUNCHERS)
                .find(|n| has_word(&command.to_lowercase(), n))
                .copied()
                .unwrap_or("your own");
            return p.filled(name, Tone::Ok, "on a key");
        }
        if k.bar_running && k.launcher_button {
            p.filled(OUR_BAR, Tone::Ok, "on the bar");
        }
    }

    fn wallpaper(&self, p: &mut Part) {
        if let Some((_, name)) = WALLPAPERS.iter().find(|(process, _)| self.scan.runs(process)) {
            return p.filled(name, Tone::Ok, "running");
        }
        let names: Vec<&str> = WALLPAPERS.iter().map(|(_, n)| *n).collect();
        if let Some((name, lines)) = self.named_in(&names, false) {
            p.lines = lines;
            p.filled(name, Tone::Warn, "not running");
        }
    }

    fn assistant(&self, p: &mut Part) {
        const FSC: &str = "Fishsticks & Custard";
        if self.scan.runs("fscd") {
            p.filled(FSC, Tone::Ok, "running");
        } else if self.scan.has("fsc") {
            p.filled(FSC, Tone::Off, "not running");
        }
    }

    fn lock(&self, p: &mut Part) {
        let on_key = self.named_in(LOCKERS, true);
        // What the bar's power menu locks with, when there is a bar.
        let in_menu = LOCKERS
            .iter()
            .copied()
            .find(|l| self.known.bar_installed && has_word(&self.known.lock, l));
        let installed = LOCKERS.iter().copied().find(|l| self.scan.has(l));
        // On a key from the Keys page, which locks as the power menu would.
        let ours = on_key.is_none() && self.known.keys.contains("lock");
        let Some(name) = on_key.as_ref().map(|(n, _)| *n).or(in_menu).or(installed) else {
            p.packages = "hyprlock, swaylock or gtklock";
            p.detail = "No lock screen is installed.".into();
            return;
        };
        p.lines = on_key.as_ref().map(|(_, l)| l.clone()).unwrap_or_default();
        if name == "hyprlock" && !self.scan.lock_config {
            p.filled(name, Tone::Off, "not set up");
            p.detail = "hyprlock is installed, but has no config. It quits straight away \
                        without one, so nothing locks the screen yet."
                .into();
            if in_menu == Some(name) {
                p.detail.push_str(" Until then, Lock in the bar's power menu does nothing.");
            }
            return;
        }
        if on_key.is_some() {
            p.filled(name, Tone::Ok, "on a key");
            p.detail = format!("A key in your config runs {name}.");
        } else if ours {
            p.filled(name, Tone::Ok, "on a key");
            p.detail = format!("The key you set on the Keys page runs {name}.");
        } else if in_menu.is_some() {
            p.filled(name, Tone::Ok, "in power menu");
            p.detail = format!("Lock in the bar's power menu runs {name}. No key does.");
        } else {
            p.filled(name, Tone::Off, "not in use");
            p.detail = format!("{name} is installed, but no key in your config runs it.");
        }
        if on_key.is_none() && !ours {
            p.offer_key("SUPER + L", name);
        }
    }

    fn idle(&self, p: &mut Part) {
        if let Some(name) = IDLERS.iter().find(|n| self.scan.runs(n)) {
            p.filled(name, Tone::Ok, "running");
            p.lines = self.lines_for(name, false);
            p.detail = format!("{name} is running.");
            return;
        }
        let Some(name) = IDLERS.iter().copied().find(|n| self.scan.has(n)) else {
            p.packages = "hypridle or swayidle";
            p.detail = "Nothing watches for that, so the screen stays on.".into();
            return;
        };
        p.by = name.into();
        if name == "hypridle" && !self.scan.idle_config {
            p.detail = "hypridle is installed, but has no config to say what to do and when. \
                        It quits straight away without one."
                .into();
            return;
        }
        p.lines = self.lines_for(name, false);
        if !p.lines.is_empty() || self.scan.units.contains(&format!("{name}.service")) {
            p.set(Tone::Warn, "not running");
            p.detail = format!("{name} is set to start at login, but is not running.");
            return;
        }
        p.set(Tone::Off, "not running");
        p.detail = format!("{name} is installed, but nothing starts it at login.");
        // swayidle does nothing without its timeouts as arguments.
        if name == "hypridle" {
            p.offer_start(&[name]);
        }
    }

    fn polkit(&self, p: &mut Part) {
        if let Some((program, package, _)) = AGENTS.iter().find(|(a, ..)| self.scan.runs(a)) {
            p.filled(package, Tone::Ok, "running");
            p.lines = self.lines_for(program, false);
            p.detail = format!("{package} is running.");
            return;
        }
        let Some((package, command)) = &self.scan.agent else {
            p.packages = "hyprpolkitagent or polkit-gnome";
            p.detail = "No program for it is installed.".into();
            return;
        };
        p.filled(package, Tone::Off, "not running");
        p.lines = AGENTS
            .iter()
            .filter(|(_, pkg, _)| pkg == package)
            .flat_map(|(program, ..)| self.lines_for(program, false))
            .collect();
        if p.lines.is_empty() {
            p.detail = format!("{package} is installed, but nothing starts it at login.");
            p.offer_start(&[command]);
        } else {
            p.set(Tone::Warn, "not running");
            p.detail = format!("{package} is set to start at login, but is not running.");
        }
    }

    fn keyring(&self, p: &mut Part) {
        let Some(scan) = &self.known.keyring else { return };
        p.detail = crate::keyring::status(scan);
        if let Some(k) = scan.running() {
            p.filled(k.name, Tone::Ok, "running");
        } else if let Some(k) = scan.on_demand() {
            p.filled(k.name, Tone::Ok, "starts on demand");
        } else if !scan.serving.is_empty() {
            p.filled(&scan.serving, Tone::Ok, "running");
        } else if scan.installed.is_empty() {
            p.packages = "gnome-keyring or keepassxc";
        } else {
            let names: Vec<&str> = scan.installed.iter().map(|(k, _)| k.name).collect();
            p.filled(&names.join(", "), Tone::Off, "not chosen");
        }
    }

    fn login(&self, p: &mut Part, added: bool) {
        use crate::login_apps::{self as login, Runner};
        let Some(scan) = &self.known.login else { return };
        let starting = login::to_start(scan, self.lines);
        let names: Vec<&str> = starting.iter().map(|e| e.name.as_str()).collect();
        match login::runner(scan, self.lines, added) {
            Runner::Systemd => {
                p.filled("systemd", Tone::Ok, "starts them");
                p.detail = "systemd starts them with your session.".into();
            }
            Runner::Dex(lines) => {
                p.filled("dex", Tone::Ok, "starts them");
                p.lines = lines;
                p.detail = "A line in your config starts them with dex.".into();
            }
            Runner::Ours => {
                p.filled("hyprcustard", Tone::Ok, "starts them");
                p.detail = "hyprcustard starts them at login.".into();
            }
            Runner::Nobody if names.is_empty() => {
                p.set(Tone::Off, "none");
                p.detail = "No app asks to start at login.".into();
            }
            Runner::Nobody => {
                p.set(Tone::Warn, "not started");
                p.detail = format!(
                    "These ask to start at login, and nothing starts them: {}.",
                    names.join(", ")
                );
                p.offer_start(&[login::COMMAND]);
            }
        }
    }

    fn apps(&self, p: &mut Part) {
        let apps = &self.known.apps;
        let mut names: Vec<&str> = Vec::new();
        for (name, _) in apps {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
        if names.is_empty() {
            return;
        }
        // One nobody chose still opens, with whatever app comes first.
        let chosen = apps.iter().filter(|(_, c)| *c).count();
        let (tone, status) = match chosen {
            0 => (Tone::Off, "not chosen"),
            n if n == apps.len() => (Tone::Ok, "chosen"),
            _ => (Tone::Ok, "partly chosen"),
        };
        p.filled(&names.join(", "), tone, status);
    }

    fn screenshots(&self, p: &mut Part) {
        let names: Vec<&str> = SHOOTERS.iter().map(|(n, _)| *n).collect();
        if let Some((name, lines)) = self.named_in(&names, true) {
            p.filled(name, Tone::Ok, "on a key");
            p.lines = lines;
            p.detail = format!("A key in your config runs {name}.");
            return;
        }
        let Some((name, command)) = SHOOTERS.iter().find(|(n, _)| self.scan.has(n)) else {
            p.packages = "hyprshot or grimblast";
            p.detail = "No screenshot program is installed.".into();
            return;
        };
        if self.known.keys.contains("shots") {
            p.filled(name, Tone::Ok, "on a key");
            p.detail = format!("The keys you set on the Keys page run {name}.");
            return;
        }
        p.filled(name, Tone::Off, "no key");
        p.detail = format!("{name} is installed, but no key in your config runs it.");
        if !command.is_empty() {
            p.offer_key("Print", command);
        }
    }

    fn clipboard(&self, p: &mut Part) {
        let s = self.scan;
        let launcher = |p: &mut Part| {
            if self.known.bar_installed {
                p.detail.push_str(if self.known.keys.contains("clipboard") {
                    " The bar's launcher shows it on your Clipboard history key."
                } else {
                    " The bar's launcher shows it: put it on a key, Super+V, on the Keys page."
                });
            }
        };
        if s.runs(KEEPER) {
            p.filled("hyprcustard", Tone::Ok, "running");
            p.lines = self.lines_for(KEEPER, false);
            if s.has("cliphist") {
                p.detail = "hyprcustard reads each copy once, gives it to cliphist for a \
                            history, and keeps the last one after its app closes."
                    .into();
                launcher(p);
            } else {
                p.detail = "hyprcustard keeps the last thing you copied after its app closes. \
                            There is no history; cliphist keeps one."
                    .into();
                p.packages = "cliphist";
            }
            if s.runs("wl-clip-persist") {
                p.detail.push_str(
                    " wl-clip-persist is not needed beside it, and holds up a slow app's next \
                     copy: take its line out of your config.",
                );
            }
            return;
        }
        // Started from here, it replaces cliphist's watchers: it gives
        // cliphist each copy itself.
        let keeper = s.has(crate::colors::follow::PROGRAM);
        if let Some(name) = HISTORIES.iter().find(|n| s.runs(n) || s.watching.contains(**n)) {
            p.filled(name, Tone::Ok, "running");
            p.lines = self.lines_for(name, false);
            p.detail = format!("{name} keeps a history of what you copy.");
            if *name == "cliphist" {
                launcher(p);
                if keeper && !s.runs("wl-clip-persist") {
                    p.detail.push_str(
                        " What you copied goes when its app closes; hyprcustard can keep it, \
                         without holding up the next copy.",
                    );
                    p.offer_start(&[KEEPER]);
                }
            }
            if *name == "cliphist" && keeper && s.runs("wl-clip-persist") {
                p.detail.push_str(
                    " hyprcustard can keep the last copy in place of wl-clip-persist, which \
                     holds up a slow app's next copy.",
                );
                p.offer_start(&[KEEPER]);
            }
            return;
        }
        if s.runs("wl-clip-persist") {
            p.filled("wl-clip-persist", Tone::Ok, "running");
            p.lines = self.lines_for("wl-clip-persist", false);
            p.detail = "wl-clip-persist keeps what you copied after its app closes. It has no \
                        history."
                .into();
        } else {
            p.set(Tone::Off, "no history");
            p.detail = "Only the last thing you copied is there, until its app closes. There is no history.".into();
        }
        let history = HISTORIES.iter().copied().find(|n| s.has(n));
        match history {
            Some(name) => {
                let lines = self.lines_for(name, false);
                if !lines.is_empty() {
                    p.filled(name, Tone::Warn, "not running");
                    p.lines = lines;
                    p.detail = format!("{name} is set to start at login, but is not running.");
                } else if name == "cliphist" && keeper {
                    p.detail.push_str(
                        " cliphist is installed; hyprcustard can give it each copy, text and \
                         pictures, and keep the last one after its app closes.",
                    );
                    p.offer_start(&[KEEPER]);
                } else if name == "cliphist" && s.has("wl-paste") {
                    p.detail.push_str(
                        " cliphist is installed; these lines would start it, keeping text and \
                         pictures.",
                    );
                    p.offer_start(&[
                        "wl-paste --type text --watch cliphist store",
                        "wl-paste --type image --watch cliphist store",
                    ]);
                }
            }
            None => {
                p.packages = "cliphist and wl-clipboard";
                p.detail.push_str(" cliphist, with wl-clipboard, keeps one.");
            }
        }
    }

    fn portal(&self, p: &mut Part) {
        const OURS: &str = "Hyprland's portal";
        if self.scan.runs("xdg-desktop-portal-hyprland") {
            p.filled(OURS, Tone::Ok, "running");
            p.detail = "xdg-desktop-portal-hyprland is running.".into();
        } else if self.scan.portal {
            p.filled(OURS, Tone::Ok, "starts on demand");
            p.detail = "xdg-desktop-portal-hyprland starts when an app first asks for it.".into();
        } else if self.scan.runs("xdg-desktop-portal-wlr") {
            p.filled("wlroots portal", Tone::Ok, "running");
            p.detail = "xdg-desktop-portal-wlr is running. Hyprland has a portal of its own, \
                        which can share single windows too."
                .into();
            p.packages = "xdg-desktop-portal-hyprland";
        } else {
            p.packages = "xdg-desktop-portal-hyprland";
            p.detail = "Hyprland's portal is not installed.".into();
        }
    }

    fn session(&self, p: &mut Part) {
        if !self.scan.uwsm {
            p.status = "not used".into();
            if self.scan.has("uwsm") {
                p.detail = "uwsm is installed, and runs the session when you choose a Hyprland \
                            session marked uwsm-managed on your login screen. Nothing here \
                            needs it."
                    .into();
            }
            return;
        }
        let (movable, by_hand) = outside_units(self.lines);
        let n = movable.len() + by_hand.len();
        if n == 0 {
            p.filled("uwsm", Tone::Ok, "in use");
            p.detail = "uwsm runs this session, and what your config starts at login runs in \
                        units of its own."
                .into();
            return;
        }
        let status =
            if n == 1 { "1 line to change".to_string() } else { format!("{n} lines to change") };
        // Working, only not as uwsm would like: yellow is kept for what is
        // meant to run and does not.
        p.filled("uwsm", Tone::Ok, &status);
        p.detail = "uwsm runs this session. The lines below start programs inside Hyprland's \
                    own unit. uwsm asks for a unit for each, so that logging out stops them \
                    before Hyprland, not along with it."
            .into();
        match movable.len() {
            0 => {}
            1 => p.detail.push_str(
                " Give it a unit puts uwsm app -- in front of the line that starts one program.",
            ),
            m => p.detail.push_str(&format!(
                " Give them units puts uwsm app -- in front of the {m} that start one program."
            )),
        }
        if !by_hand.is_empty() {
            p.detail.push_str(
                " A line that runs more than one command is yours to split: one program to a \
                 line, each as uwsm app -- program.",
            );
        }
        if !movable.is_empty() {
            p.button = Some(Button {
                label: if movable.len() == 1 { "Give it a unit" } else { "Give them units" },
                tooltip: "Put uwsm app -- in front of each program, from your next login. The \
                          lines still work in a session uwsm does not run, as long as uwsm is \
                          installed. A backup is made first."
                    .into(),
                run: "desktop.units",
            });
        }
        p.lines = movable.into_iter().chain(by_hand).collect();
    }
}

/// The user's lines that start something at login outside a unit of its
/// own, for a uwsm session: those [`give_units`] can change, then those to
/// split by hand.
pub fn outside_units(lines: &[Line]) -> (Vec<Line>, Vec<Line>) {
    use crate::uwsm::Start;
    let mut movable = Vec::new();
    let mut by_hand = Vec::new();
    for l in lines.iter().filter(|l| !l.key) {
        match crate::uwsm::start(&l.text, &l.command) {
            Start::Fine => {}
            Start::Movable => movable.push(l.clone()),
            Start::ByHand => by_hand.push(l.clone()),
        }
    }
    (movable, by_hand)
}

/// `text` with each line [`outside_units`] counts as movable made to start
/// its program through `uwsm app --` ([`crate::uwsm::in_unit`]), and how
/// many lines that was.
pub fn give_units(text: &str) -> (String, usize) {
    let (movable, _) = outside_units(&lines(text));
    let numbers: BTreeSet<usize> = movable.iter().map(|l| l.number).collect();
    let mut changed = 0;
    let out = crate::walls::startup::split_keep(text)
        .into_iter()
        .enumerate()
        .map(|(i, l)| match numbers.contains(&(i + 1)).then(|| crate::uwsm::in_unit(l)).flatten() {
            Some(new) => {
                changed += 1;
                new
            }
            None => l.to_string(),
        })
        .collect();
    (out, changed)
}

/// Whether something starts `program` with the session already: a line of
/// the user's, the managed block's being none of them, or systemd.
pub fn starts(scan: &Scan, lines: &[Line], program: &str) -> bool {
    scan.units.contains(&format!("{program}.service"))
        || lines.iter().any(|l| !l.key && has_word(&l.command, program))
}

// ---------------------------------------------------------------------------
// The managed block
// ---------------------------------------------------------------------------

/// What the block starts: each part's id and command, in the file's order.
fn started(text: &str) -> Vec<(String, String)> {
    let Ok(Some(split)) = block::split_with(text, &MARKERS) else { return Vec::new() };
    split
        .inner
        .lines()
        .filter_map(|l| {
            let (code, id) = l.trim().rsplit_once(" -- ")?;
            let command = lua_string(crate::uwsm::exec_arg(code.strip_prefix("hl.exec_cmd(")?))?;
            Some((id.trim().to_string(), command))
        })
        .collect()
}

/// The commands the block starts for part `id`.
pub fn started_by(text: &str, id: &str) -> Vec<String> {
    started(text).into_iter().filter(|(i, _)| i == id).map(|(_, c)| c).collect()
}

/// `text` with the block starting part `id` by its `commands`, or not at
/// all when there are none. The block goes when nothing is left in it.
pub fn set_started(text: &str, id: &str, commands: &[String]) -> Result<String> {
    let mut now = started(text);
    now.retain(|(i, _)| i != id);
    now.extend(commands.iter().map(|c| (id.to_string(), c.clone())));
    if now.is_empty() {
        return block::remove_with(text, &MARKERS);
    }
    let mut body = String::from(
        "-- Starts what you added on hyprcustard's Overview page; take it out there.\n",
    );
    let lines: Vec<(&str, Option<&str>)> =
        now.iter().map(|(id, command)| (command.as_str(), Some(id.as_str()))).collect();
    body.push_str(&crate::uwsm::at_login(&lines));
    block::splice_with(text, &body, &MARKERS)
}

/// What adding `commands` starts, to tell the user: the part's program, or
/// the clipboard keeper, which a part offers beside a program already there.
pub fn what_starts(part: &Part, commands: &[String]) -> String {
    if commands.iter().any(|c| c == KEEPER) {
        KEEPER_NAME.into()
    } else if commands.iter().any(|c| c == crate::login_apps::COMMAND) {
        "The apps that ask to start at login".into()
    } else if part.by.is_empty() {
        part.label.into()
    } else {
        part.by.clone()
    }
}

/// The commands part `id` offers to start, if it offers any.
pub fn offered(parts: &[Part], id: &str) -> Option<Vec<String>> {
    let offer = parts.iter().find(|p| p.id == id)?.offer.as_ref()?;
    offer.addable.then(|| offer.commands.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_binding_over_several_lines_is_a_key() {
        let found = lines(
            "hl.bind(\"SUPER + L\",\n    hl.dsp.exec_cmd(\"hyprlock\"), { locked = true })\n\
             hl.exec_cmd(\"waybar\")\n",
        );
        let lock = found.iter().find(|l| l.text.contains("hyprlock")).unwrap();
        assert!(lock.key && !lock.runs("hyprlock"), "{found:?}");
        assert!(found.iter().any(|l| l.runs("waybar")));
    }

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    fn get(scan: &Scan, config: &str, known: &Known, id: &str) -> Part {
        parts(Some(scan), &lines(config), known, config).into_iter().find(|p| p.id == id).unwrap()
    }

    fn brief(p: &Part) -> (&str, &str, Tone) {
        (p.by.as_str(), p.status.as_str(), p.tone)
    }

    #[test]
    fn nothing_on_a_bare_hyprland_is_a_warning() {
        let all = parts(Some(&Scan::default()), &[], &Known::default(), "");
        assert_eq!(all.len(), 15);
        for p in &all {
            assert_eq!(p.tone, Tone::Off, "{}", p.id);
            assert!(p.by.is_empty() && p.offer.is_none(), "{p:?}");
            assert!(GROUPS.iter().any(|(g, _)| *g == p.group));
            // A part with no page of its own says what would fill it; but
            // installing uwsm fills nothing until a login through it, so
            // that part names no package to come back after.
            assert!(!p.page.is_empty() || !p.packages.is_empty() || p.id == "uwsm", "{}", p.id);
        }
        // And before anything was looked at, nothing is claimed.
        let unread = parts(None, &[], &Known::default(), "");
        assert!(unread.iter().all(|p| p.status == "checking\u{2026}" && p.by.is_empty()));
        // The order does not depend on what was found.
        let ids = |ps: &[Part]| ps.iter().map(|p| p.id).collect::<Vec<_>>();
        assert_eq!(ids(&all), ids(&unread));
    }

    #[test]
    fn the_apps_own_bar_fills_three_parts() {
        let scan = Scan {
            serving: Serving { by: "qs".into(), bar: true },
            running: set(&["qs"]),
            ..Default::default()
        };
        let known = Known {
            bar_installed: true,
            bar_running: true,
            bar_at_login: true,
            bar_notifies: true,
            launcher_key: true,
            ..Default::default()
        };
        assert_eq!(brief(&get(&scan, "", &known, "bar")), (OUR_BAR, "running", Tone::Ok));
        assert_eq!(brief(&get(&scan, "", &known, "notifications")), (OUR_BAR, "running", Tone::Ok));
        assert_eq!(brief(&get(&scan, "", &known, "launcher")), (OUR_BAR, "on a key", Tone::Ok));

        // Stopped, though it starts at login: that one is worth a warning.
        let stopped = Known { bar_running: false, ..known.clone() };
        let gone = Scan::default();
        assert_eq!(brief(&get(&gone, "", &stopped, "bar")), (OUR_BAR, "not running", Tone::Warn));
        // Set up and never asked to start: not.
        let idle = Known { bar_at_login: false, ..stopped };
        assert_eq!(brief(&get(&gone, "", &idle, "bar")).2, Tone::Off);
    }

    #[test]
    fn programs_of_the_users_own_are_named() {
        let config = "local menu = \"rofi -show drun\"\n\
                      hl.exec_cmd(\"waybar\")\n\
                      hl.bind(\"SUPER + space\", hl.dsp.exec_cmd(menu))\n";
        let scan = Scan {
            running: set(&["waybar", "swww-daemon"]),
            serving: Serving { by: "dunst".into(), bar: false },
            ..Default::default()
        };
        let known = Known {
            launcher_binds: bar_keys::user_binds(config)
                .into_iter()
                .map(|b| (b.number, b.text))
                .collect(),
            ..Default::default()
        };
        assert_eq!(brief(&get(&scan, config, &known, "bar")), ("waybar", "running", Tone::Ok));
        assert_eq!(brief(&get(&scan, config, &known, "notifications")).0, "dunst");
        assert_eq!(brief(&get(&scan, config, &known, "wallpaper")).0, "swww");
        assert_eq!(brief(&get(&scan, config, &known, "launcher")), ("rofi", "on a key", Tone::Ok));
        // A Quickshell that is not the app's goes by its whole name.
        let shell = Scan { running: set(&["qs"]), ..Default::default() };
        assert_eq!(brief(&get(&shell, "", &known, "bar")).0, "Quickshell");
        // Gone, with its start line still there.
        let p = get(&Scan::default(), config, &known, "bar");
        assert_eq!(brief(&p), ("waybar", "not running", Tone::Warn));
        assert_eq!(p.lines[0].number, 2);
    }

    #[test]
    fn a_locker_without_its_config_is_said_to_do_nothing() {
        let known = Known { bar_installed: true, lock: "hyprlock".into(), ..Default::default() };
        let mut scan = Scan { installed: set(&["hyprlock"]), ..Default::default() };
        let p = get(&scan, "", &known, "lock");
        assert_eq!(brief(&p), ("hyprlock", "not set up", Tone::Off));
        assert!(p.detail.contains("power menu does nothing"), "{}", p.detail);
        assert!(p.offer.is_none(), "a key for it would do nothing either");

        scan.lock_config = true;
        let p = get(&scan, "", &known, "lock");
        assert_eq!(brief(&p), ("hyprlock", "in power menu", Tone::Ok));
        assert!(!p.offer.as_ref().unwrap().addable, "a key is only there to copy");
        let key = "hl.bind(\"SUPER + L\", hl.dsp.exec_cmd(\"hyprlock\"))";
        assert_eq!(p.offer.unwrap().text, key);
        let p = get(&scan, key, &known, "lock");
        assert_eq!(brief(&p), ("hyprlock", "on a key", Tone::Ok));
        assert!(p.offer.is_none());
    }

    #[test]
    fn a_start_is_offered_added_and_taken_out_again() {
        let config = "hl.exec_cmd(\"waybar\")\n";
        let scan = Scan {
            installed: set(&["hypridle", "cliphist", "wl-paste"]),
            idle_config: true,
            ..Default::default()
        };
        let known = Known::default();
        let offers =
            |text: &str, id: &str| offered(&parts(Some(&scan), &lines(text), &known, text), id);
        let idle = offers(config, "idle").unwrap();
        assert_eq!(idle, ["hypridle"]);
        let with = set_started(config, "idle", &idle).unwrap();
        let p = get(&scan, &with, &known, "idle");
        assert!(p.added);
        assert_eq!(brief(&p), ("hypridle", "starts at login", Tone::Off));
        assert!(!p.detail.contains("nothing starts it"), "{}", p.detail);

        // Another part beside it, then each out again, to the same text.
        let clip = offers(&with, "clipboard").unwrap();
        assert_eq!(clip.len(), 2, "cliphist's own watchers, with no keeper installed");
        let both = set_started(&with, "clipboard", &clip).unwrap();
        assert_eq!(set_started(&both, "clipboard", &clip).unwrap(), both, "adding twice is once");
        assert_eq!(started(&both).len(), 3);
        let one = set_started(&both, "idle", &[]).unwrap();
        assert!(!one.contains("hypridle") && one.contains("cliphist store"), "{one}");
        assert_eq!(set_started(&one, "clipboard", &[]).unwrap(), config);

        // Started already, by a line or a unit: not offered twice.
        assert!(offers("hl.exec_cmd(\"hypridle\")\n", "idle").is_none());
        let unit = Scan { units: set(&["hypridle.service"]), ..scan.clone() };
        assert!(get(&unit, "", &known, "idle").offer.is_none());
        // Nor without the config it needs, nor as a part that has none.
        let bare = Scan { idle_config: false, ..scan.clone() };
        assert!(get(&bare, "", &known, "idle").offer.is_none());
        assert!(offers(config, "bar").is_none() && offers(config, "nonsense").is_none());
    }

    #[test]
    fn a_password_prompt_starts_by_its_unit_or_its_path() {
        let root = tempfile::tempdir().unwrap();
        assert!(installed_agent(root.path(), &[]).is_none());
        let lib = root.path().join("usr/lib/polkit-gnome");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("polkit-gnome-authentication-agent-1"), "").unwrap();
        let (package, command) = installed_agent(root.path(), &[]).unwrap();
        assert_eq!(package, "polkit-gnome");
        assert!(command.ends_with("/polkit-gnome/polkit-gnome-authentication-agent-1"));

        let units = root.path().join("usr/lib/systemd/user");
        std::fs::create_dir_all(&units).unwrap();
        std::fs::write(units.join("hyprpolkitagent.service"), "").unwrap();
        let agent = installed_agent(root.path(), &[]);
        let scan = Scan { agent: agent.clone(), ..Default::default() };
        assert_eq!(agent.unwrap().1, "systemctl --user start hyprpolkitagent");
        let p = get(&scan, "", &Known::default(), "polkit");
        assert_eq!(brief(&p), ("hyprpolkitagent", "not running", Tone::Off));
        assert!(p.offer.unwrap().addable);
        // The line that starts the unit counts as starting it.
        let line = "hl.exec_cmd(\"systemctl --user start hyprpolkitagent\")\n";
        assert!(get(&scan, line, &Known::default(), "polkit").offer.is_none());
    }

    #[test]
    fn command_lines_are_read_for_what_they_run() {
        let argv = |s: &str| s.split(' ').map(str::to_string).collect::<Vec<_>>();
        let (mut names, mut watching) = (BTreeSet::new(), BTreeSet::new());
        for line in [
            "/usr/lib/xdg-desktop-portal-hyprland",
            "wl-paste --type text --watch cliphist store",
            "/usr/bin/gjs -m /usr/bin/ags run",
            "bash -c waybar",
        ] {
            read_argv(&argv(line), &mut names, &mut watching);
        }
        assert!(names.contains("xdg-desktop-portal-hyprland") && names.contains("ags"));
        assert!(!names.contains("waybar"), "{names:?}");
        assert_eq!(watching, set(&["cliphist"]));
        let scan = Scan { running: names, watching, ..Default::default() };
        let known = Known::default();
        assert_eq!(brief(&get(&scan, "", &known, "clipboard")), ("cliphist", "running", Tone::Ok));
        assert_eq!(brief(&get(&scan, "", &known, "portal")).1, "running");
        // With the bar, it says where the history shows.
        assert!(!get(&scan, "", &known, "clipboard").detail.contains("launcher"));
        let mut bar = Known { bar_installed: true, ..Default::default() };
        assert!(get(&scan, "", &bar, "clipboard").detail.contains("Super+V, on the Keys page"));
        bar.keys.insert("clipboard");
        assert!(get(&scan, "", &bar, "clipboard").detail.contains("your Clipboard history key"));
    }

    #[test]
    fn the_clipboard_keeper_is_offered_and_known() {
        let argv = |s: &str| s.split(' ').map(str::to_string).collect::<Vec<_>>();
        let known = Known::default();
        let keeper = || Some(vec![KEEPER.to_string()]);
        let offer = |scan: &Scan| offered(&parts(Some(scan), &[], &known, ""), "clipboard");
        // cliphist installed, nothing running: the keeper, in place of the
        // two watchers, which it does the work of.
        let mut scan = Scan {
            installed: set(&["cliphist", "wl-paste", "custard-watch"]),
            ..Default::default()
        };
        assert_eq!(offer(&scan), keeper());
        // Without it, the watchers, as before.
        let plain = Scan { installed: set(&["cliphist", "wl-paste"]), ..Default::default() };
        assert_eq!(offer(&plain).unwrap().len(), 2);
        // Beside cliphist's watchers, and in place of wl-clip-persist.
        let (mut names, mut watching) = (BTreeSet::new(), BTreeSet::new());
        read_argv(&argv("wl-paste --type text --watch cliphist store"), &mut names, &mut watching);
        scan.running = names.clone();
        scan.watching = watching.clone();
        assert_eq!(offer(&scan), keeper());
        scan.running.insert("wl-clip-persist".into());
        assert_eq!(offer(&scan), keeper());
        assert!(get(&scan, "", &known, "clipboard").detail.contains("in place of wl-clip-persist"));

        // Running, it is what keeps the clipboard, and offers nothing.
        read_argv(&argv("/usr/bin/custard-watch --keep-clipboard"), &mut names, &mut watching);
        assert!(names.contains(KEEPER), "{names:?}");
        let mut other = (BTreeSet::new(), BTreeSet::new());
        read_argv(&argv("custard-watch --print-jobs"), &mut other.0, &mut other.1);
        assert!(!other.0.contains(KEEPER), "another errand is not the keeper");
        scan.running.extend(names);
        let p = get(&scan, "", &known, "clipboard");
        assert_eq!(brief(&p), ("hyprcustard", "running", Tone::Ok));
        assert!(p.offer.is_none());
        assert!(p.detail.contains("gives it to cliphist"), "{}", p.detail);
        assert!(p.detail.contains("take its line out"), "wl-clip-persist is not needed");
        scan.installed.remove("cliphist");
        let p = get(&scan, "", &known, "clipboard");
        assert!(p.detail.contains("no history") && p.packages == "cliphist", "{}", p.detail);

        // Added, it is named for what it is, not for cliphist.
        let part = get(&Scan::default(), "", &known, "clipboard");
        assert_eq!(what_starts(&part, &[KEEPER.into()]), "hyprcustard's clipboard keeper");
        let added = set_started("", "clipboard", &[KEEPER.into()]).unwrap();
        assert_eq!(started_by(&added, "clipboard"), [KEEPER]);
    }

    #[test]
    fn a_part_just_added_is_named_before_it_runs() {
        let known = Known::default();
        let card = |scan: &Scan, own: &str, id: &str, commands: &[&str]| {
            let commands: Vec<String> = commands.iter().map(|c| c.to_string()).collect();
            get(scan, &set_started(own, id, &commands).unwrap(), &known, id)
        };
        let mut scan = Scan {
            installed: set(&["cliphist", "wl-paste", "custard-watch"]),
            ..Default::default()
        };
        let p = card(&scan, "", "clipboard", &[KEEPER]);
        assert_eq!(brief(&p), ("hyprcustard", "starts at login", Tone::Off));
        assert_eq!(
            p.detail,
            "You added hyprcustard's clipboard keeper here, and it starts at your next login."
        );
        // Not for a program of the user's that is not running.
        let own = "hl.exec_cmd(\"wl-paste --watch cliphist store\")\n";
        assert_eq!(card(&scan, own, "clipboard", &[KEEPER]).by, "hyprcustard");

        // cliphist's watchers are cliphist, not wl-paste.
        let p = card(&scan, "", "clipboard", &["wl-paste --type text --watch cliphist store"]);
        assert_eq!(brief(&p), ("cliphist", "starts at login", Tone::Off));
        assert!(p.detail.contains("added cliphist here"), "{}", p.detail);

        // Beside a history that runs already, that one keeps the card.
        scan.watching = set(&["cliphist"]);
        let p = card(&scan, "", "clipboard", &[KEEPER]);
        assert_eq!(brief(&p), ("cliphist", "running", Tone::Ok));
        assert!(p.detail.contains("You added hyprcustard's clipboard keeper"), "{}", p.detail);
        // And once it runs, nothing is waiting.
        scan.running = set(&[KEEPER]);
        let p = card(&scan, "", "clipboard", &[KEEPER]);
        assert_eq!(brief(&p), ("hyprcustard", "running", Tone::Ok));
        assert!(!p.detail.contains("next login"), "{}", p.detail);

        // Nothing found for the part at all: still the program added.
        let bare = Scan::default();
        for (id, command, name) in [
            ("idle", "hypridle", "hypridle"),
            ("polkit", "/usr/lib/polkit-gnome/polkit-gnome-agent", "polkit-gnome-agent"),
            ("polkit", "systemctl --user start hyprpolkitagent.service", "hyprpolkitagent"),
        ] {
            assert_eq!(card(&bare, "", id, &[command]).by, name);
        }
    }

    #[test]
    fn a_daemon_the_bus_starts_is_read_from_its_file() {
        let data = tempfile::tempdir().unwrap();
        let dir = data.path().join("dbus-1/services");
        std::fs::create_dir_all(&dir).unwrap();
        let dirs = [data.path().to_path_buf()];
        assert_eq!(on_demand(&dirs), None);
        let file = "[D-BUS Service]\nName=org.freedesktop.Notifications\nExec=/usr/bin/dunst\n";
        std::fs::write(dir.join("a.service"), file).unwrap();
        assert_eq!(on_demand(&dirs).as_deref(), Some("dunst"));
        std::fs::write(dir.join("b.service"), file.replace("dunst", "mako")).unwrap();
        assert_eq!(on_demand(&dirs), None, "the bus picks, so neither is named");
    }
}
