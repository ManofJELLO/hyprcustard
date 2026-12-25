//! Which app opens what: the browser, the file manager, the text editor and
//! the rest, and the terminal.
//!
//! Files and links go by the desktop's own standard: `mimeapps.list` says
//! which `.desktop` file opens a type, and where it says nothing the first
//! installed app that can open it does. Only the user's own
//! `~/.config/mimeapps.list` is written, and in it only the types of the
//! kind chosen.
//!
//! An app that runs in a terminal needs help there: `xdg-open` starts it
//! with no terminal at all, and GTK apps know only a few terminals by name.
//! Choosing one writes a small `.desktop` file of the app's own
//! ([`WRAPPED`]) that runs it in the chosen terminal, and makes that the
//! default.
//!
//! The terminal has no such standard yet. `xdg-terminals.list` is the
//! proposed one, read by `xdg-terminal-exec`; hyprcustard and its bar read
//! it too, and `TERMINAL` ([`MARKERS`]) reaches most of the rest.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::block::{self, Markers};
use crate::colors::toolkits::ini_set;
use crate::error::{Error, Result};
use crate::{config_tree, paths};

/// The block that sets `TERMINAL`.
pub const MARKERS: Markers = Markers {
    begin: "-- >>> HyprCustard terminal (managed by hyprcustard) >>>",
    end: "-- <<< HyprCustard terminal (managed by hyprcustard) <<<",
    name: "HyprCustard terminal",
};

/// How the `.desktop` files hyprcustard writes are named.
pub const WRAPPED: &str = "hyprcustard-";

/// The key in one that names the app it runs.
const RUNS: &str = "X-HyprCustard-Runs";

const DEFAULTS: &str = "Default Applications";

/// The terminals known by name, best known first, with the arguments that
/// mean "run this".
pub(crate) const TERMINALS: &[(&str, &[&str])] = &[
    ("kitty", &["-e"]),
    ("foot", &["-e"]),
    ("alacritty", &["-e"]),
    ("ghostty", &["-e"]),
    ("wezterm", &["start", "--"]),
    ("konsole", &["-e"]),
    ("gnome-terminal", &["--"]),
    ("xterm", &["-e"]),
];

/// What goes between a terminal and the command it is to run.
pub(crate) fn terminal_args(program: &str) -> &'static [&'static str] {
    TERMINALS.iter().find(|(n, _)| *n == program).map_or(&["-e"], |(_, a)| *a)
}

/// Something an app can be chosen for.
pub struct Kind {
    /// Its name in commands.
    pub id: &'static str,
    /// What the page calls it.
    pub label: &'static str,
    /// What it opens, as "opens ...".
    pub opens: &'static str,
    /// The types, with what to call each. The first decides which app is the
    /// kind's; an app gets the others where it says it can open them.
    types: &'static [(&'static str, &'static str)],
    /// How many of `types` a chosen app gets whatever it says. An editor
    /// gets them all: each is plain text under another name, and few list
    /// them.
    always: usize,
    /// Older names for the same things: changed where the user's file has
    /// them, never added.
    older: &'static [&'static str],
}

/// The page's kinds, in order.
pub const KINDS: &[Kind] = &[
    Kind {
        id: "browser",
        label: "Web browser",
        opens: "web links and pages",
        types: &[
            ("x-scheme-handler/https", "https links"),
            ("x-scheme-handler/http", "http links"),
            ("text/html", "saved pages"),
            ("x-scheme-handler/about", ""),
            ("x-scheme-handler/unknown", ""),
            ("application/xhtml+xml", "XHTML pages"),
        ],
        always: 5,
        older: &[
            "x-scheme-handler/chrome",
            "application/x-extension-htm",
            "application/x-extension-html",
            "application/x-extension-shtml",
            "application/x-extension-xhtml",
            "application/x-extension-xht",
        ],
    },
    Kind {
        id: "mail",
        label: "Email",
        opens: "email links",
        types: &[("x-scheme-handler/mailto", "email links"), ("message/rfc822", "saved emails")],
        always: 1,
        older: &[],
    },
    Kind {
        id: "files",
        label: "File manager",
        opens: "folders",
        types: &[("inode/directory", "folders")],
        always: 1,
        older: &["application/x-gnome-saved-search"],
    },
    Kind {
        id: "editor",
        label: "Text editor",
        opens: "text, code and config files",
        types: &[
            ("text/plain", "plain text"),
            ("text/markdown", "Markdown"),
            ("application/x-shellscript", "shell scripts"),
            ("application/json", "JSON"),
            ("application/toml", "TOML"),
            ("application/yaml", "YAML"),
            ("application/x-yaml", "YAML"),
            ("text/css", "CSS"),
            ("text/csv", "CSV"),
            ("text/javascript", "JavaScript"),
            ("text/rust", "Rust"),
            ("text/x-chdr", "C"),
            ("text/x-c++hdr", "C++"),
            ("text/x-c++src", "C++"),
            ("text/x-cmake", "CMake"),
            ("text/x-csrc", "C"),
            ("text/x-diff", "diffs"),
            ("text/x-go", "Go"),
            ("text/x-java", "Java"),
            ("text/x-log", "logs"),
            ("text/x-lua", "Lua"),
            ("text/x-makefile", "makefiles"),
            ("text/x-patch", "patches"),
            ("text/x-python", "Python"),
            ("text/x-python3", "Python"),
            ("text/x-qml", "QML"),
            ("text/x-readme", "readmes"),
        ],
        always: usize::MAX,
        older: &[],
    },
    Kind {
        id: "images",
        label: "Images",
        opens: "pictures",
        types: &[
            ("image/png", "PNG"),
            ("image/jpeg", "JPEG"),
            ("image/webp", "WebP"),
            ("image/gif", "GIF"),
            ("image/avif", "AVIF"),
            ("image/bmp", "BMP"),
            ("image/heif", "HEIF"),
            ("image/jxl", "JPEG XL"),
            ("image/svg+xml", "SVG"),
            ("image/svg+xml-compressed", "SVG"),
            ("image/tiff", "TIFF"),
            ("image/vnd.microsoft.icon", "icons"),
        ],
        always: 1,
        older: &["image/jpg", "image/x-icon"],
    },
    Kind {
        id: "video",
        label: "Video",
        opens: "videos",
        types: &[
            ("video/mp4", "MP4"),
            ("video/x-matroska", "MKV"),
            ("video/webm", "WebM"),
            ("video/quicktime", "MOV"),
            ("video/x-msvideo", "AVI"),
            ("video/vnd.avi", "AVI"),
            ("video/mpeg", "MPEG"),
            ("video/mp2t", "MPEG-TS"),
            ("video/ogg", "OGV"),
            ("video/x-flv", "FLV"),
            ("video/x-m4v", "M4V"),
            ("video/x-ms-wmv", "WMV"),
            ("video/3gpp", "3GP"),
        ],
        always: 1,
        older: &[],
    },
    Kind {
        id: "music",
        label: "Music",
        opens: "music and sound files",
        types: &[
            ("audio/mpeg", "MP3"),
            ("audio/flac", "FLAC"),
            ("audio/ogg", "Ogg"),
            ("audio/x-vorbis+ogg", "Ogg"),
            ("audio/x-opus+ogg", "Opus"),
            ("audio/opus", "Opus"),
            ("audio/mp4", "M4A"),
            ("audio/x-m4a", "M4A"),
            ("audio/aac", "AAC"),
            ("audio/x-wav", "WAV"),
            ("audio/vnd.wave", "WAV"),
            ("audio/x-aiff", "AIFF"),
            ("audio/x-ms-wma", "WMA"),
        ],
        always: 1,
        older: &["audio/mp3", "audio/wav"],
    },
    Kind {
        id: "pdf",
        label: "PDF",
        opens: "PDF documents",
        types: &[("application/pdf", "PDF")],
        always: 1,
        older: &["application/x-pdf"],
    },
    Kind {
        id: "archives",
        label: "Archives",
        opens: "zip files and other archives",
        types: &[
            ("application/zip", "ZIP"),
            ("application/x-tar", "TAR"),
            ("application/x-compressed-tar", "TAR.GZ"),
            ("application/x-xz-compressed-tar", "TAR.XZ"),
            ("application/x-bzip-compressed-tar", "TAR.BZ2"),
            ("application/x-bzip2-compressed-tar", "TAR.BZ2"),
            ("application/x-zstd-compressed-tar", "TAR.ZST"),
            ("application/x-7z-compressed", "7Z"),
            ("application/vnd.rar", "RAR"),
            ("application/x-rar", "RAR"),
            ("application/gzip", "GZ"),
            ("application/x-xz", "XZ"),
            ("application/x-bzip", "BZ2"),
            ("application/x-bzip2", "BZ2"),
            ("application/zstd", "ZST"),
        ],
        always: 1,
        older: &["application/x-zip-compressed"],
    },
];

/// The kind called `id`.
pub fn kind(id: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id == id)
}

/// The folders this module reads and writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// `$XDG_CONFIG_HOME`, then the `XDG_CONFIG_DIRS`. Only the first is
    /// written.
    pub config: Vec<PathBuf>,
    /// `$XDG_DATA_HOME`, then the `XDG_DATA_DIRS`. Only the first is
    /// written.
    pub data: Vec<PathBuf>,
    /// The desktop's names, lower case: `hyprland` has a
    /// `hyprland-mimeapps.list` that goes before `mimeapps.list`.
    pub desktops: Vec<String>,
}

impl Places {
    /// This user's. A unit test gets throwaway ones.
    pub fn session() -> Places {
        if cfg!(test) {
            return Places {
                config: vec![paths::apps_config_home()],
                data: vec![paths::app_config_dir().join("data-test")],
                desktops: vec!["hyprland".into()],
            };
        }
        let list = |var: &str, default: &str| -> Vec<PathBuf> {
            let v = std::env::var(var).ok().filter(|v| !v.is_empty());
            let v = v.unwrap_or_else(|| default.into());
            v.split(':').filter(|d| !d.is_empty()).map(PathBuf::from).collect()
        };
        let mut config = vec![paths::config_home()];
        config.extend(list("XDG_CONFIG_DIRS", "/etc/xdg"));
        let mut data = vec![paths::data_home()];
        data.extend(list("XDG_DATA_DIRS", "/usr/local/share:/usr/share"));
        let desktops = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        Places {
            config,
            data,
            desktops: desktops
                .split(':')
                .filter(|d| !d.is_empty())
                .map(str::to_lowercase)
                .collect(),
        }
    }

    /// `name` in `dir`, each desktop's own first.
    fn named(&self, dir: &Path, name: &str) -> Vec<PathBuf> {
        let own = self.desktops.iter().map(|d| dir.join(format!("{d}-{name}")));
        own.chain([dir.join(name)]).collect()
    }

    /// The user's own lists: the one that is written, and a desktop's own,
    /// which goes before it.
    fn mine(&self, name: &str) -> Vec<PathBuf> {
        self.named(&self.config[0], name)
    }
}

/// An installed app.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct App {
    /// Its `.desktop` file's name.
    pub id: String,
    /// What it calls itself, in the user's language.
    pub name: String,
    /// Its command, as its file has it.
    exec: String,
    icon: String,
    /// The program the command starts.
    program: String,
    /// Runs in a terminal.
    terminal: bool,
    /// Not meant for a menu.
    hidden: bool,
    /// Is a terminal.
    emulator: bool,
    /// The app this file of hyprcustard's runs in a terminal.
    runs: Option<String>,
    /// What goes between it and a command, where its file says.
    run_arg: Option<String>,
    types: BTreeSet<String>,
    /// Its file.
    pub path: PathBuf,
}

/// One `mimeapps.list`.
#[derive(Debug, Clone, Default)]
struct List {
    /// Whether it is one of the user's own.
    mine: bool,
    defaults: BTreeMap<String, Vec<String>>,
    added: BTreeMap<String, Vec<String>>,
    removed: BTreeMap<String, Vec<String>>,
}

/// What was found about the machine.
#[derive(Debug, Clone, Default)]
pub struct Scan {
    apps: BTreeMap<String, App>,
    lists: Vec<List>,
    /// For each data folder, the apps for a type, in the order its cache has
    /// them.
    caches: Vec<BTreeMap<String, Vec<String>>>,
    /// The terminals named in `xdg-terminals.list`, first choice first.
    terminals: Vec<String>,
    /// `TERMINAL`, as this session has it.
    env: Option<String>,
    /// `xdg-terminal-exec` is installed.
    pub terminal_exec: bool,
}

/// The sections of a key file: each key's value, the first one winning.
pub(crate) fn sections(text: &str) -> BTreeMap<&str, Vec<(&str, &str)>> {
    let mut out: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    let mut here = "";
    for line in text.lines() {
        let t = line.trim();
        if let Some(name) = t.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
            here = name;
        } else if t.starts_with('#') {
            continue;
        } else if let Some((k, v)) = t.split_once('=') {
            out.entry(here).or_default().push((k.trim(), v.trim()));
        }
    }
    out
}

fn ids(value: &str) -> Vec<String> {
    value.split(';').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

/// The words of an `Exec` line, which knows double quotes and backslashes.
pub(crate) fn words(exec: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let (mut word, mut started, mut quoted) = (String::new(), false, false);
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            '\\' => {
                word.extend(chars.next());
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    out.push(std::mem::take(&mut word));
                }
                started = false;
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(word);
    }
    out
}

/// The program a command line starts, past an `env` with variables.
pub(crate) fn program(exec: &str) -> Option<String> {
    let mut words = words(exec).into_iter().peekable();
    if words.peek().is_some_and(|w| w == "env" || w.ends_with("/env")) {
        words.next();
        while let Some(w) = words.next_if(|w| w.contains('=') || w.starts_with('-')) {
            if w == "-u" {
                words.next();
            }
        }
    }
    words.next()
}

/// A program's name without its folder.
pub(crate) fn base(program: &str) -> &str {
    program.rsplit('/').next().unwrap_or(program)
}

/// The languages to look for a name in: `de_DE`, then `de`.
pub(crate) fn languages() -> Vec<String> {
    let set = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let lang = set("LC_ALL").or_else(|| set("LC_MESSAGES")).or_else(|| set("LANG"));
    let lang = lang.unwrap_or_default();
    let full = lang.split(['.', '@']).next().unwrap_or("").to_string();
    let short = full.split('_').next().unwrap_or("").to_string();
    [full, short].into_iter().filter(|l| !l.is_empty()).collect()
}

impl App {
    fn parse(id: &str, text: &str, langs: &[String]) -> Option<App> {
        let all = sections(text);
        let entry = all.get("Desktop Entry")?;
        let get = |key: &str| entry.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
        let yes = |key: &str| get(key) == Some("true");
        if get("Type").is_some_and(|t| t != "Application") || yes("Hidden") {
            return None;
        }
        let exec = get("Exec")?.to_string();
        let name = langs
            .iter()
            .find_map(|l| get(&format!("Name[{l}]")))
            .or_else(|| get("Name"))
            .unwrap_or(id.trim_end_matches(".desktop"));
        let program = program(&exec)?;
        // Left behind by an app that is gone.
        let there = |p: &str| paths::which(p).is_some();
        if !there(&program) || get("TryExec").is_some_and(|t| !there(t)) {
            return None;
        }
        Some(App {
            id: id.into(),
            name: name.into(),
            icon: get("Icon").unwrap_or_default().into(),
            program,
            terminal: yes("Terminal"),
            hidden: yes("NoDisplay"),
            emulator: ids(get("Categories").unwrap_or_default())
                .iter()
                .any(|c| c == "TerminalEmulator"),
            runs: get(RUNS).map(String::from),
            run_arg: get("X-TerminalArgExec").or_else(|| get("TerminalArgExec")).map(String::from),
            types: ids(get("MimeType").unwrap_or_default()).into_iter().collect(),
            exec,
            path: PathBuf::new(),
        })
    }

    /// The command that runs another in this terminal.
    fn run_in(&self) -> Vec<String> {
        let (mut out, emulator) = self.launch();
        match &self.run_arg {
            Some(a) if a.is_empty() => {}
            Some(a) => out.push(a.clone()),
            None => out.extend(terminal_args(&emulator).iter().map(|a| a.to_string())),
        }
        out
    }

    /// The words that start this app on its own, and which program it is.
    /// For one Flatpak runs, its program is `flatpak`, so it is started by
    /// its app id (through the command Flatpak exports for it, when there
    /// is one) and named by its `--command` or the end of its id.
    fn launch(&self) -> (Vec<String>, String) {
        launch_of(&self.exec, &self.program)
    }

    /// The command that starts it on its own, as one line: for `TERMINAL`.
    fn command(&self) -> String {
        self.launch().0.join(" ")
    }
}

/// [`App::launch`], from an `Exec` line and its program.
fn launch_of(exec: &str, program: &str) -> (Vec<String>, String) {
    let words = bare(exec);
    if words.first().is_some_and(|w| base(w) == "flatpak") {
        let run = words.iter().position(|w| w == "run").map_or(words.len(), |i| i + 1);
        let mut command = None;
        for w in &words[run..] {
            if let Some(c) = w.strip_prefix("--command=") {
                command = Some(base(c).to_string());
            } else if !w.starts_with('-') {
                let name = command
                    .unwrap_or_else(|| w.rsplit('.').next().unwrap_or(w).to_ascii_lowercase());
                let start = flatpak_export(w)
                    .map_or_else(|| vec!["flatpak".into(), "run".into(), w.clone()], |p| vec![p]);
                return (start, name);
            }
        }
    }
    (vec![program.to_string()], base(program).to_string())
}

/// The Flatpak app `command` runs, by its id: `com.spotify.Client` in
/// `flatpak run --branch=stable com.spotify.Client`.
pub(crate) fn flatpak_id(command: &str) -> Option<String> {
    let mut words = words(command).into_iter().skip_while(|w| base(w) != "flatpak").skip(1);
    words.by_ref().find(|w| w == "run")?;
    words.find(|w| !w.starts_with('-'))
}

/// The command Flatpak exports for app `id`, for the user or the system.
fn flatpak_export(id: &str) -> Option<String> {
    if cfg!(test) {
        return None;
    }
    let user = dirs::data_dir().map(|d| d.join("flatpak/exports/bin").join(id));
    user.into_iter()
        .chain([Path::new("/var/lib/flatpak/exports/bin").join(id)])
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
}

/// Every `.desktop` file under `dir`, with its id: the path, with `-` for
/// each folder.
fn desktop_files(dir: &Path, prefix: &str, depth: usize, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if depth < 4 {
                desktop_files(&path, &format!("{prefix}{name}-"), depth + 1, out);
            }
        } else if name.ends_with(".desktop") {
            out.push((format!("{prefix}{name}"), path));
        }
    }
}

impl Scan {
    /// Look at the machine.
    pub fn read(places: &Places) -> Scan {
        let langs = languages();
        let mut apps = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut caches = Vec::new();
        for data in &places.data {
            let dir = data.join("applications");
            let mut files = Vec::new();
            desktop_files(&dir, "", 0, &mut files);
            for (id, path) in files {
                // The first folder's file is the app's, even one that says
                // the app is not there.
                if !seen.insert(id.clone()) {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&path) else { continue };
                if let Some(app) = App::parse(&id, &text, &langs) {
                    apps.insert(id, App { path, ..app });
                }
            }
            let cache = std::fs::read_to_string(dir.join("mimeinfo.cache")).unwrap_or_default();
            let cache = sections(&cache)
                .get("MIME Cache")
                .map(|c| c.iter().map(|(k, v)| (k.to_string(), ids(v))).collect())
                .unwrap_or_default();
            caches.push(cache);
        }
        let mut lists = Vec::new();
        let dirs = places.config.iter().cloned();
        let dirs = dirs.chain(places.data.iter().map(|d| d.join("applications")));
        for (i, dir) in dirs.enumerate() {
            for path in places.named(&dir, "mimeapps.list") {
                let Ok(text) = std::fs::read_to_string(&path) else { continue };
                let all = sections(&text);
                let section = |name: &str| {
                    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
                    for (k, v) in all.get(name).into_iter().flatten() {
                        out.entry(k.to_string()).or_insert_with(|| ids(v));
                    }
                    out
                };
                lists.push(List {
                    mine: i == 0,
                    defaults: section(DEFAULTS),
                    added: section("Added Associations"),
                    removed: section("Removed Associations"),
                });
            }
        }
        let terminals = places
            .config
            .iter()
            .flat_map(|d| places.named(d, "xdg-terminals.list"))
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .flat_map(|t| t.lines().filter_map(terminal_line).map(String::from).collect::<Vec<_>>())
            .collect();
        Scan {
            apps,
            lists,
            caches,
            terminals,
            env: std::env::var("TERMINAL").ok().filter(|v| !cfg!(test) && !v.is_empty()),
            terminal_exec: !cfg!(test) && paths::which("xdg-terminal-exec").is_some(),
        }
    }

    /// The app behind `id`, as the page lists it: the one hyprcustard's own
    /// file runs, or the one in the menu for a second file of the same app.
    fn shown(&self, id: &str) -> Option<&App> {
        let app = self.apps.get(id)?;
        if let Some(runs) = &app.runs {
            return self.apps.get(runs);
        }
        if app.hidden {
            let twin = self
                .apps
                .values()
                .find(|a| !a.hidden && a.name == app.name && a.program == app.program);
            return twin.or(Some(app));
        }
        Some(app)
    }

    /// What opens `mime`: the file named for it, whether someone chose it,
    /// and the first one chosen that is not installed.
    fn opens(&self, mime: &str) -> Opens<'_> {
        let mut missing = None;
        for list in &self.lists {
            for id in list.defaults.get(mime).into_iter().flatten() {
                if let Some(app) = self.apps.get(id) {
                    return Opens { file: Some(app), chosen: true, missing };
                }
                if list.mine && missing.is_none() {
                    missing = Some(id.clone());
                }
            }
        }
        // Nothing chosen: what was added by hand, then whatever says it can.
        let mut removed: BTreeSet<&str> = BTreeSet::new();
        for list in &self.lists {
            for id in list.added.get(mime).into_iter().flatten() {
                if let (Some(app), false) = (self.apps.get(id), removed.contains(id.as_str())) {
                    return Opens { file: Some(app), chosen: false, missing };
                }
            }
            removed.extend(list.removed.get(mime).into_iter().flatten().map(String::as_str));
        }
        let file = self
            .caches
            .iter()
            .flat_map(|c| c.get(mime).into_iter().flatten())
            .filter(|id| !removed.contains(id.as_str()))
            .find_map(|id| self.apps.get(id));
        Opens { file, chosen: false, missing }
    }

    /// Whether `app` can open `mime`: it says so, or the user did.
    fn can(&self, app: &App, mime: &str) -> bool {
        let named = |of: fn(&List) -> &BTreeMap<String, Vec<String>>, l: &List| {
            of(l).get(mime).is_some_and(|v| v.contains(&app.id))
        };
        for l in &self.lists {
            if named(|l| &l.added, l) {
                return true;
            }
            if named(|l| &l.removed, l) {
                return false;
            }
        }
        app.types.contains(mime)
    }

    /// The apps to choose from for `kind`, by name, with `now` among them
    /// whatever it says about itself.
    fn choices<'a>(&'a self, kind: &Kind, now: Option<&'a App>) -> Vec<&'a App> {
        let first = kind.types[0].0;
        let mut out: Vec<&App> = self
            .apps
            .values()
            .filter(|a| !a.hidden && a.runs.is_none() && self.can(a, first))
            .collect();
        if let Some(now) = now.filter(|n| !out.iter().any(|a| a.id == n.id)) {
            out.push(now);
        }
        by_name(out)
    }

    /// The installed terminals, by name.
    fn emulators(&self) -> Vec<&App> {
        by_name(self.apps.values().filter(|a| a.emulator && !a.hidden && !a.terminal).collect())
    }

    /// The terminal programs are opened in, and whether it was chosen: the
    /// first in `xdg-terminals.list`, then `TERMINAL`, then the best known.
    fn terminal(&self) -> (Option<&App>, bool) {
        if let Some(app) = self.terminals.iter().find_map(|id| self.apps.get(id)) {
            return (Some(app), true);
        }
        let all = self.emulators();
        let run = |name: &str| all.iter().find(|a| base(&a.program) == name).copied();
        let env = self.env.as_deref().and_then(program);
        let known = || TERMINALS.iter().find_map(|(name, _)| run(name));
        let found =
            env.as_deref().and_then(|p| run(base(p))).or_else(known).or(all.first().copied());
        (found, false)
    }

    /// The command that runs another in the terminal, when one was chosen
    /// here or in `xdg-terminals.list`.
    pub(crate) fn chosen_terminal(&self) -> Option<Vec<String>> {
        match self.terminal() {
            (Some(app), true) => Some(app.run_in()),
            _ => None,
        }
    }
}

/// The app a line of `xdg-terminals.list` names. Lines that start with a
/// sign or a slash say other things.
fn terminal_line(line: &str) -> Option<&str> {
    let t = line.trim();
    let t = t.split(':').next().unwrap_or(t);
    (t.ends_with(".desktop") && !t.starts_with(['#', '-', '/'])).then(|| t.trim_start_matches('+'))
}

struct Opens<'a> {
    file: Option<&'a App>,
    chosen: bool,
    missing: Option<String>,
}

fn by_name(mut apps: Vec<&App>) -> Vec<&App> {
    apps.sort_by_key(|a| (a.name.to_lowercase(), a.id.clone()));
    apps
}

/// Names for a list, with the file's name where two are the same.
fn labels(apps: &[&App]) -> Vec<String> {
    apps.iter()
        .map(|a| {
            if apps.iter().filter(|b| b.name == a.name).count() > 1 {
                format!("{} ({})", a.name, a.id.trim_end_matches(".desktop"))
            } else {
                a.name.clone()
            }
        })
        .collect()
}

/// One row of the page.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Row {
    /// The kind's name in commands; `terminal` for the terminal.
    pub id: String,
    /// What the page calls it.
    pub label: String,
    /// What it opens.
    pub opens: String,
    /// What the list says, "Not chosen" first.
    pub labels: Vec<String>,
    /// The app behind each, empty for "Not chosen".
    pub ids: Vec<String>,
    /// Which is the case now.
    pub at: usize,
    /// What opens them now, chosen or not.
    pub now: String,
    /// Anything worth knowing.
    pub notes: Vec<String>,
    /// The app to choose again so it opens in the terminal: it runs in one,
    /// and nothing here sees to that yet.
    pub wrap: String,
}

fn row(id: &str, label: &str, opens: &str, apps: &[&App], now: Option<&App>, chosen: bool) -> Row {
    let none = match now {
        Some(a) if !chosen => format!("Not chosen: {}", a.name),
        _ => "Not chosen".into(),
    };
    let at = match now {
        Some(n) if chosen => apps.iter().position(|a| a.id == n.id).map_or(0, |i| i + 1),
        _ => 0,
    };
    Row {
        id: id.into(),
        label: label.into(),
        opens: opens.into(),
        labels: std::iter::once(none).chain(labels(apps)).collect(),
        ids: std::iter::once(String::new()).chain(apps.iter().map(|a| a.id.clone())).collect(),
        at,
        now: now.map(|a| a.name.clone()).unwrap_or_default(),
        ..Row::default()
    }
}

/// The page's rows: one for each of [`KINDS`].
pub fn rows(scan: &Scan) -> Vec<Row> {
    let terminal = scan.terminal().0.map(|a| a.name.clone());
    KINDS
        .iter()
        .map(|kind| {
            let first = scan.opens(kind.types[0].0);
            let now = first.file.and_then(|f| scan.shown(&f.id));
            let apps = scan.choices(kind, now.filter(|_| first.chosen));
            let mut out = row(kind.id, kind.label, kind.opens, &apps, now, first.chosen);
            if let Some(id) = &first.missing {
                let gone = id.trim_start_matches(WRAPPED).trim_end_matches(".desktop");
                out.notes.push(format!("{gone} was chosen, but is not installed any more."));
            }
            if apps.is_empty() && now.is_none() {
                out.notes.push(format!("No installed app says it opens {}.", kind.opens));
            }
            if let Some(app) = now.filter(|a| a.hidden && !first.chosen) {
                out.notes.push(format!(
                    "{} is another app's helper, not in any menu. It opens {} only because \
                     nothing is chosen.",
                    app.name, kind.opens
                ));
            }
            if let (Some(app), Some(file)) = (now, first.file) {
                if app.terminal && file.runs.is_none() {
                    out.notes.push(match &terminal {
                        Some(t) => {
                            out.wrap = app.id.clone();
                            format!(
                                "{} runs in a terminal, and many apps open it without one, so \
                                 nothing shows. hyprcustard can have it open in {t}.",
                                app.name
                            )
                        }
                        None => format!("{} needs a terminal, and none was found.", app.name),
                    });
                }
            }
            if let Some(note) = others(scan, kind, now) {
                out.notes.push(note);
            }
            out
        })
        .collect()
}

/// For the Overview: what opens links, folders and text, and the terminal,
/// each with whether it was chosen. Without those nothing opens.
pub fn summary(scan: &Scan) -> Vec<(String, bool)> {
    let kinds = KINDS.iter().filter(|k| ["browser", "files", "editor"].contains(&k.id));
    let terminal = scan.terminal();
    kinds
        .filter_map(|k| {
            let o = scan.opens(k.types[0].0);
            Some((scan.shown(&o.file?.id)?.name.clone(), o.chosen))
        })
        .chain(terminal.0.map(|t| (t.name.clone(), terminal.1)))
        .collect()
}

/// The types of a kind that open with something else.
fn others(scan: &Scan, kind: &Kind, now: Option<&App>) -> Option<String> {
    let now = now?;
    let mut by: Vec<(&str, Vec<&str>)> = Vec::new();
    for (mime, what) in &kind.types[1..] {
        let Some(app) = scan.opens(mime).file.and_then(|f| scan.shown(&f.id)) else { continue };
        if app.id == now.id || what.is_empty() {
            continue;
        }
        let at = by.iter().position(|(n, _)| *n == app.name).unwrap_or_else(|| {
            by.push((&app.name, Vec::new()));
            by.len() - 1
        });
        if !by[at].1.contains(what) {
            by[at].1.push(what);
        }
    }
    if by.is_empty() {
        return None;
    }
    let parts: Vec<String> =
        by.iter().map(|(app, whats)| format!("{} with {app}", and(whats))).collect();
    Some(format!("Opened by others: {}.", parts.join("; ")))
}

/// "a, b and c", cut short past five.
fn and(list: &[&str]) -> String {
    match list {
        [] => String::new(),
        [one] => one.to_string(),
        _ if list.len() > 5 => format!("{} and {} more", list[..4].join(", "), list.len() - 4),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// The terminal's row.
pub fn terminal_row(scan: &Scan) -> Row {
    let (now, chosen) = scan.terminal();
    let mut apps = scan.emulators();
    if let Some(n) = now.filter(|n| !apps.iter().any(|a| a.id == n.id)) {
        apps.push(n);
    }
    let mut out = row("terminal", "Terminal", "programs that run in one", &apps, now, chosen);
    if let Some(gone) = scan.terminals.first().filter(|id| !scan.apps.contains_key(*id)) {
        let gone = gone.trim_end_matches(".desktop");
        out.notes.push(format!("{gone} was chosen, but is not installed any more."));
    }
    if apps.is_empty() {
        out.notes.push("No terminal was found.".into());
    }
    out
}

// ---------------------------------------------------------------------------
// Changing one
// ---------------------------------------------------------------------------

/// `text` without `keys` in `section`.
pub(crate) fn ini_unset(text: &str, section: &str, keys: &[&str]) -> String {
    let mut here = false;
    text.split_inclusive('\n')
        .filter(|l| {
            let t = l.trim();
            if t.starts_with('[') && t.ends_with(']') {
                here = &t[1..t.len() - 1] == section;
                return true;
            }
            !(here && t.split_once('=').is_some_and(|(k, _)| keys.contains(&k.trim())))
        })
        .collect()
}

/// `path`'s text, empty when there is no such file.
pub(crate) fn text_of(path: &Path) -> Result<String> {
    if path.exists() {
        paths::read_to_string(path)
    } else {
        Ok(String::new())
    }
}

pub(crate) fn write(path: &Path, old: &str, new: &str, keep: usize) -> Result<()> {
    if old == new {
        return Ok(());
    }
    if let Some(why) = paths::unwritable(path) {
        return Err(paths::refused(path, why));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    paths::backup(path, keep)?;
    paths::write_atomic(path, new)
}

/// The `.desktop` file that runs `app` in `terminal`.
fn wrapper(app: &App, terminal: &App) -> String {
    let icon = if app.icon.is_empty() { String::new() } else { format!("Icon={}\n", app.icon) };
    format!(
        "# Written by hyprcustard: opens {} in {}, wherever it is opened from.\n\
         [Desktop Entry]\nType=Application\nName={}\n{icon}Exec={} {}\nTerminal=false\n\
         NoDisplay=true\n{RUNS}={}\n",
        app.name,
        terminal.name,
        app.name,
        terminal.run_in().join(" "),
        app.exec,
        app.id
    )
}

fn wrapper_path(places: &Places, id: &str) -> PathBuf {
    places.data[0].join("applications").join(format!("{WRAPPED}{id}"))
}

/// Make `app` open everything of `kind` it can, or with an empty `app` take
/// the choice out. Says what happened.
pub fn set(places: &Places, scan: &Scan, kind: &Kind, app: &str, keep: usize) -> Result<String> {
    let types: Vec<&str> = kind.types.iter().map(|(t, _)| *t).collect();
    if app.is_empty() {
        let all: Vec<&str> = types.iter().chain(kind.older).copied().collect();
        for path in places.mine("mimeapps.list") {
            let text = text_of(&path)?;
            write(&path, &text, &ini_unset(&text, DEFAULTS, &all), keep)?;
        }
        tidy(places)?;
        let now = Scan::read(places);
        let now = now.opens(types[0]).file.and_then(|f| now.shown(&f.id)).map(|a| a.name.clone());
        return Ok(match now {
            Some(n) => format!("Nothing is chosen for {} now, so {n} opens them", kind.opens),
            None => format!("Nothing is chosen for {} now", kind.opens),
        });
    }
    let app = scan
        .apps
        .get(app)
        .ok_or_else(|| Error::other(format!("{app} is not installed any more")))?;
    let (id, terminal) = if app.terminal {
        let terminal = scan.terminal().0.ok_or_else(|| {
            Error::other(format!("{} runs in a terminal, and none was found", app.name))
        })?;
        let path = wrapper_path(places, &app.id);
        write_wrapper(&path, &wrapper(app, terminal))?;
        (format!("{WRAPPED}{}", app.id), Some(&terminal.name))
    } else {
        (app.id.clone(), None)
    };
    let can: Vec<&str> = types
        .iter()
        .enumerate()
        .filter(|(i, t)| *i < kind.always || scan.can(app, t))
        .map(|(_, t)| *t)
        .collect();
    for (i, path) in places.mine("mimeapps.list").iter().rev().enumerate() {
        let text = text_of(path)?;
        let all = sections(&text);
        let has = |t: &str| all.get(DEFAULTS).is_some_and(|d| d.iter().any(|(k, _)| *k == t));
        // A desktop's own list goes before the one written here, so what it
        // already sets has to agree.
        let wanted = can.iter().filter(|t| i == 0 || has(t));
        let older = kind.older.iter().filter(|t| has(t));
        let pairs: Vec<(&str, &str)> = wanted.chain(older).map(|t| (*t, id.as_str())).collect();
        if !pairs.is_empty() {
            write(path, &text, &ini_set(&text, DEFAULTS, &pairs), keep)?;
        }
    }
    tidy(places)?;
    Ok(match terminal {
        Some(t) => format!("{} opens {} now, in {t}", app.name, kind.opens),
        None => format!("{} opens {} now", app.name, kind.opens),
    })
}

/// Hyprcustard's own file, so no backup: it can be made again.
fn write_wrapper(path: &Path, text: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    paths::write_atomic(path, text)
}

/// Take out the files that run an app in a terminal that no list names any
/// more.
fn tidy(places: &Places) -> Result<()> {
    let scan = Scan::read(places);
    let used: BTreeSet<&String> = scan
        .lists
        .iter()
        .flat_map(|l| l.defaults.values().chain(l.added.values()))
        .flatten()
        .collect();
    for app in scan.apps.values().filter(|a| a.runs.is_some() && !used.contains(&a.id)) {
        let path = places.data[0].join("applications").join(&app.id);
        if app.id.starts_with(WRAPPED) && path.is_file() {
            std::fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
        }
    }
    Ok(())
}

/// Choose the terminal, or with an empty `app` take the choice out: first in
/// `xdg-terminals.list`, the rest of which stays. The apps that open in it
/// follow.
pub fn set_terminal(places: &Places, scan: &Scan, app: &str, keep: usize) -> Result<String> {
    let name = match app {
        "" => None,
        id => Some(
            scan.emulators()
                .iter()
                .find(|a| a.id == id)
                .map(|a| a.name.clone())
                .ok_or_else(|| Error::other(format!("{id} is not an installed terminal")))?,
        ),
    };
    for (i, path) in places.mine("xdg-terminals.list").iter().rev().enumerate() {
        let text = text_of(path)?;
        if i > 0 && text.is_empty() {
            continue;
        }
        let mut lines: Vec<&str> = text.lines().collect();
        let named = |l: &str| terminal_line(l).is_some();
        match app {
            "" => lines.retain(|l| !named(l)),
            id => {
                lines.retain(|l| terminal_line(l) != Some(id));
                let at = lines.iter().position(|l| named(l)).unwrap_or(lines.len());
                lines.insert(at, id);
            }
        }
        let mut next = lines.join("\n");
        if !next.is_empty() {
            next.push('\n');
        }
        write(path, &text, &next, keep)?;
    }
    let now = Scan::read(places);
    if let Some(terminal) = now.terminal().0 {
        for file in now.apps.values().filter(|a| a.runs.is_some()) {
            let Some(app) = file.runs.as_ref().and_then(|id| now.apps.get(id)) else { continue };
            let path = wrapper_path(places, &app.id);
            if path.is_file() {
                write_wrapper(&path, &wrapper(app, terminal))?;
            }
        }
    }
    Ok(match (name, now.terminal().0) {
        (Some(n), _) => format!("Programs that need a terminal open in {n} now"),
        (None, Some(t)) => format!("No terminal is chosen now, so {} is used", t.name),
        (None, None) => "No terminal is chosen now".into(),
    })
}

// ---------------------------------------------------------------------------
// Starting one
// ---------------------------------------------------------------------------

/// What has the watcher's program start a default app instead, for a hotkey:
/// the app is looked up when the key is pressed, so the key follows what is
/// chosen here or anywhere else.
pub const OPEN: &str = "--open";

/// The terminal's name beside the [`KINDS`]' in [`OPEN`].
pub const TERMINAL: &str = "terminal";

/// An app a key can start, and how to know the user's own keys for it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Opener {
    /// What would start now.
    pub name: String,
    /// The programs of every app that could be chosen, without their
    /// folders.
    pub programs: BTreeSet<String>,
}

impl Scan {
    /// The app a key for `id` starts: the chosen one, or the first one there
    /// is. Not another app's helper, which has nothing to show by itself.
    fn starts(&self, id: &str) -> Option<&App> {
        if id == TERMINAL {
            return self.terminal().0;
        }
        let kind = kind(id)?;
        let now = self.opens(kind.types[0].0).file.and_then(|f| self.shown(&f.id));
        now.filter(|a| !a.hidden).or_else(|| self.choices(kind, None).first().copied())
    }

    /// See [`Opener`]; `None` when there is nothing to start.
    pub fn opener(&self, id: &str) -> Option<Opener> {
        let app = self.starts(id)?;
        let all = match kind(id) {
            Some(k) => self.choices(k, Some(app)),
            None => self.emulators(),
        };
        Some(Opener {
            name: app.name.clone(),
            programs: all.iter().map(|a| base(&a.program).to_string()).collect(),
        })
    }

    /// The command that starts the app for `id`, with nothing to open.
    pub fn start(&self, id: &str) -> Result<Vec<String>> {
        if id != TERMINAL && kind(id).is_none() {
            return Err(Error::other(format!("there is no default app called {id}")));
        }
        let app = self.starts(id).ok_or_else(|| {
            Error::other(match kind(id) {
                Some(k) => format!("no installed app says it opens {}", k.opens),
                None => "no terminal was found".into(),
            })
        })?;
        let mut command = bare(&app.exec);
        if app.terminal {
            let terminal = self.terminal().0.ok_or_else(|| {
                Error::other(format!("{} runs in a terminal, and none was found", app.name))
            })?;
            command.splice(0..0, terminal.run_in());
        }
        Ok(command)
    }
}

impl Scan {
    /// What the app that starts `program` calls itself, where one is
    /// installed and in the menu. Of several that do, the one that starts it
    /// with nothing more, as LibreOffice's own entry does beside Writer's;
    /// none where that does not tell them apart.
    pub fn name_for(&self, program: &str) -> Option<&str> {
        let program = base(program);
        let of: Vec<&App> =
            self.menu().into_iter().filter(|a| base(&a.program) == program).collect();
        let plain = || of.iter().filter(|a| bare(&a.exec).len() == 1).collect::<Vec<_>>();
        match (of.as_slice(), plain().as_slice()) {
            ([one], _) => Some(&one.name),
            (_, [one]) => Some(&one.name),
            _ => None,
        }
    }

    /// What the Flatpak app `id` calls itself, where it is in the menu.
    pub fn flatpak_name(&self, id: &str) -> Option<&str> {
        self.menu()
            .into_iter()
            .find(|a| flatpak_id(&a.exec).as_deref() == Some(id))
            .map(|a| a.name.as_str())
    }

    /// Whether `program` is a terminal's.
    pub fn is_terminal(&self, program: &str) -> bool {
        let program = base(program);
        self.apps.values().any(|a| a.emulator && base(&a.program) == program)
    }

    /// The apps a menu shows, by name: not another app's helper, nor a file
    /// of hyprcustard's.
    pub fn menu(&self) -> Vec<&App> {
        by_name(self.apps.values().filter(|a| !a.hidden && a.runs.is_none()).collect())
    }

    /// `command` run in the chosen terminal, if there is one.
    pub fn in_terminal(&self, command: Vec<String>) -> Option<Vec<String>> {
        let mut out = self.terminal().0?.run_in();
        out.extend(command);
        Some(out)
    }
}

/// An `Exec` line's words without the places for files and links.
pub(crate) fn bare(exec: &str) -> Vec<String> {
    let code = |w: &String| {
        w.len() == 2 && w.starts_with('%') && w.ends_with(|c: char| c.is_ascii_alphabetic())
    };
    words(exec).into_iter().filter(|w| !code(w)).map(|w| w.replace("%%", "%")).collect()
}

/// Which of `openers` a command of the user's starts, by its program: past
/// what only wraps it, and for a terminal given something to run, by that.
pub fn recognize<T: Copy + PartialEq>(
    command: &str,
    openers: &[(T, &Opener)],
    terminal: T,
) -> Option<T> {
    let words = words(command);
    let mut rest = words.as_slice();
    if let [uwsm, app, more @ ..] = rest {
        if base(uwsm) == "uwsm" && app == "app" {
            rest = more;
        }
    }
    let skip = |w: &[String]| {
        w.iter().take_while(|w| w.starts_with('-') || *w == "exec" || *w == "start").count()
    };
    rest = &rest[skip(rest)..];
    let of = |program: &str| -> Vec<T> {
        let named = openers.iter().filter(|(_, o)| o.programs.contains(base(program)));
        named.map(|(t, _)| *t).collect()
    };
    let (program, args) = rest.split_first()?;
    if of(program).contains(&terminal) {
        let args = &args[skip(args)..];
        let Some(inner) = args.first() else { return Some(terminal) };
        return of(inner).into_iter().find(|t| *t != terminal);
    }
    // A link or a file of its own is something else.
    if args.iter().any(|a| !a.starts_with('-') || a.starts_with("--app") || a.contains("://")) {
        return None;
    }
    of(program).first().copied()
}

// ---------------------------------------------------------------------------
// TERMINAL
// ---------------------------------------------------------------------------

/// `text`, the Hyprland config, with the block that sets `TERMINAL` to the
/// terminal in use, or without it.
pub fn apply_env(text: &str, scan: &Scan, on: bool) -> Result<String> {
    if !on {
        return block::remove_with(text, &MARKERS);
    }
    let (Some(app), _) = scan.terminal() else {
        return Err(Error::other("no terminal was found to set it to"));
    };
    let body = crate::model::lua_env("TERMINAL", &app.command());
    block::splice_with(text, &body, &MARKERS)
}

/// Whether the block is in `text`.
pub fn env_on(text: &str) -> bool {
    block::split_with(text, &MARKERS).ok().flatten().is_some()
}

/// A line of the user's own that sets `TERMINAL`: the file, the line's
/// number, and the line.
pub fn env_lines(tree: &config_tree::Tree) -> Vec<(String, usize, String)> {
    tree.parts
        .iter()
        .flat_map(|p| {
            crate::walls::startup::lines_outside_blocks(&p.text)
                .filter(|(_, l)| {
                    let squeezed: String = l.chars().filter(|c| !c.is_whitespace()).collect();
                    squeezed.starts_with("hl.env(\"TERMINAL\"")
                        || squeezed.starts_with("hl.env('TERMINAL'")
                })
                .map(|(n, l)| (p.name.clone(), n, l.trim().to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_several_apps_share_is_not_named_for_the_first() {
        let app = |name: &str, exec: &str| {
            // Of a program every machine has: one that is not there is left out.
            let text = format!("[Desktop Entry]\nType=Application\nName={name}\nExec=sh\n");
            let id = format!("{name}.desktop");
            let app = App::parse(&id, &text, &[]).unwrap();
            (id, App { exec: exec.into(), program: program(exec).unwrap(), ..app })
        };
        let scan = Scan {
            apps: [
                app("Base", "libreoffice --base %U"),
                app("LibreOffice", "libreoffice %U"),
                app("Bottles", "flatpak run com.usebottles.bottles"),
                app("Spotify", "flatpak run com.spotify.Client @@u %U @@"),
                app("Foot", "foot"),
            ]
            .into_iter()
            .collect(),
            ..Default::default()
        };
        assert_eq!(scan.name_for("libreoffice"), Some("LibreOffice"));
        assert_eq!(scan.name_for("/usr/bin/foot"), Some("Foot"));
        assert_eq!(scan.name_for("flatpak"), None);
        assert_eq!(scan.flatpak_name("com.spotify.Client"), Some("Spotify"));
    }

    const LIST: &str = "# mine\n[Default Applications]\ntext/plain=gone.desktop\n\
        image/png=view.desktop\nx-scheme-handler/claude=other.desktop\n\n\
        [Added Associations]\ntext/x-csrc=gone.desktop;\n";

    /// A machine with a few apps. Every program is `sh`, `env` or `true`,
    /// which are there wherever the tests run.
    fn machine() -> (tempfile::TempDir, Places) {
        let dir = tempfile::tempdir().unwrap();
        let places = Places {
            config: vec![dir.path().join("config"), dir.path().join("etc")],
            data: vec![dir.path().join("home"), dir.path().join("usr")],
            desktops: vec!["hyprland".into()],
        };
        let apps = places.data[1].join("applications");
        std::fs::create_dir_all(&apps).unwrap();
        std::fs::create_dir_all(&places.config[0]).unwrap();
        let app = |id: &str, name: &str, rest: &str| {
            std::fs::write(
                apps.join(format!("{id}.desktop")),
                format!("[Desktop Entry]\nType=Application\nName={name}\n{rest}\n[Desktop Action x]\nName=Wrong\nExec=wrong\n"),
            )
            .unwrap();
        };
        app("view", "Viewer", "Exec=sh %U\nMimeType=image/png;image/jpeg;");
        app("web", "Browser", "Exec=env A=1 \"sh\" %U\nMimeType=image/png;image/gif;text/html;x-scheme-handler/https;x-scheme-handler/http;");
        app(
            "web-hidden",
            "Browser",
            "Exec=sh %U\nNoDisplay=true\nMimeType=image/png;x-scheme-handler/https;",
        );
        app(
            "edit",
            "Edit",
            "Exec=sh %F\nIcon=edit\nTerminal=true\nMimeType=text/plain;text/x-csrc;",
        );
        app("gedit", "Gedit", "Exec=true %F\nMimeType=text/plain;");
        app("lost", "Lost", "Exec=not-a-program-anywhere %F\nMimeType=text/plain;");
        app("term", "Term", "Exec=sh\nCategories=System;TerminalEmulator;");
        app("xt", "XT", "Exec=true\nCategories=TerminalEmulator;\nX-TerminalArgExec=--run");
        std::fs::write(
            apps.join("mimeinfo.cache"),
            "[MIME Cache]\ntext/plain=lost.desktop;edit.desktop;gedit.desktop;\n\
             text/x-csrc=edit.desktop;\nimage/gif=web.desktop;\nimage/jpeg=view.desktop;\n\
             x-scheme-handler/https=web-hidden.desktop;web.desktop;\n",
        )
        .unwrap();
        std::fs::write(places.config[0].join("mimeapps.list"), LIST).unwrap();
        (dir, places)
    }

    fn list(places: &Places) -> String {
        std::fs::read_to_string(places.config[0].join("mimeapps.list")).unwrap()
    }

    fn one(places: &Places, id: &str) -> Row {
        rows(&Scan::read(places)).into_iter().find(|r| r.id == id).unwrap()
    }

    fn choose(places: &Places, id: &str, app: &str) -> Result<String> {
        set(places, &Scan::read(places), kind(id).unwrap(), app, 3)
    }

    #[test]
    fn a_row_says_what_opens_a_kind_now() {
        let (_dir, places) = machine();
        // Chosen and gone: the first installed one in the cache opens it.
        let r = one(&places, "editor");
        assert_eq!(r.labels, ["Not chosen: Edit", "Edit", "Gedit"]);
        assert_eq!((r.at, r.wrap.as_str()), (0, "edit.desktop"));
        assert_eq!(r.notes[0], "gone was chosen, but is not installed any more.");
        // Chosen.
        let r = one(&places, "images");
        assert_eq!(r.labels, ["Not chosen", "Browser", "Viewer"]);
        assert_eq!((r.at, r.now.as_str()), (2, "Viewer"));
        assert_eq!(r.notes, ["Opened by others: GIF with Browser."]);
        // The hidden file of the same app is that app.
        let r = one(&places, "browser");
        assert_eq!(r.labels, ["Not chosen: Browser", "Browser"], "{:?}", r.notes);
        // One of no other's that only comes first is not a choice.
        let own = places.data[0].join("applications");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(
            own.join("helper.desktop"),
            "[Desktop Entry]\nName=Helper\nExec=sh\nNoDisplay=true\nMimeType=application/pdf;\n",
        )
        .unwrap();
        std::fs::write(
            own.join("mimeinfo.cache"),
            "[MIME Cache]\napplication/pdf=helper.desktop;\n",
        )
        .unwrap();
        let r = one(&places, "pdf");
        assert_eq!(r.labels, ["Not chosen: Helper"]);
        assert!(r.notes[0].contains("only because nothing is chosen"), "{:?}", r.notes);
        let r = one(&places, "mail");
        assert_eq!(r.labels, ["Not chosen"]);
        assert_eq!(r.notes, ["No installed app says it opens email links."]);
    }

    #[test]
    fn a_choice_touches_only_its_own_types() {
        let (_dir, places) = machine();
        choose(&places, "editor", "gedit.desktop").unwrap();
        let now = list(&places);
        assert!(now.starts_with("# mine\n[Default Applications]\ntext/plain=gedit.desktop\n"));
        // Every kind of text, though it only says plain text.
        assert!(now.contains("application/json=gedit.desktop\n"), "{now}");
        assert!(now.contains("x-scheme-handler/claude=other.desktop\n"));
        assert!(now.ends_with("\n\n[Added Associations]\ntext/x-csrc=gone.desktop;\n"), "{now}");
        assert_eq!(one(&places, "editor").at, 2);
        // The list of a desktop's own goes first, so it has to agree.
        let own = places.config[0].join("hyprland-mimeapps.list");
        std::fs::write(&own, "[Default Applications]\nimage/png=view.desktop\n").unwrap();
        choose(&places, "images", "web.desktop").unwrap();
        assert_eq!(
            std::fs::read_to_string(&own).unwrap(),
            "[Default Applications]\nimage/png=web.desktop\n"
        );
        let now = list(&places);
        assert!(now.contains("image/png=web.desktop\n") && now.contains("image/gif=web.desktop\n"));
        assert!(!now.contains("image/jpeg"), "{now}");
        // And out again.
        choose(&places, "images", "").unwrap();
        choose(&places, "editor", "").unwrap();
        assert_eq!(
            list(&places),
            LIST.replace("text/plain=gone.desktop\nimage/png=view.desktop\n", "")
        );
        assert!(choose(&places, "editor", "lost.desktop").is_err());
    }

    #[test]
    fn a_browser_gets_the_older_names_that_are_there() {
        let (_dir, places) = machine();
        let path = places.config[0].join("mimeapps.list");
        std::fs::write(&path, "[Default Applications]\napplication/x-extension-htm=zen.desktop\n")
            .unwrap();
        choose(&places, "browser", "web.desktop").unwrap();
        let now = list(&places);
        for t in
            ["x-scheme-handler/https", "x-scheme-handler/unknown", "application/x-extension-htm"]
        {
            assert!(now.contains(&format!("{t}=web.desktop\n")), "{t}: {now}");
        }
        assert!(!now.contains("xht=") && !now.contains("xhtml"), "{now}");
    }

    #[test]
    fn a_terminal_app_gets_a_file_that_opens_it_in_the_terminal() {
        let (_dir, places) = machine();
        let said = choose(&places, "editor", "edit.desktop").unwrap();
        assert_eq!(said, "Edit opens text, code and config files now, in Term");
        assert!(list(&places).contains("text/plain=hyprcustard-edit.desktop\n"));
        assert!(list(&places).contains("text/x-csrc=hyprcustard-edit.desktop\n"));
        let file = places.data[0].join("applications/hyprcustard-edit.desktop");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("Exec=sh -e sh %F\n") && text.contains("Icon=edit\n"), "{text}");
        // Shown as the app it is, with nothing left to say.
        let r = one(&places, "editor");
        assert_eq!((r.at, r.now.as_str(), r.wrap.as_str()), (1, "Edit", ""));
        assert!(r.notes.is_empty(), "{:?}", r.notes);
        assert!(!r.ids.iter().any(|i| i.starts_with(WRAPPED)));
        // It follows the terminal, and goes when nothing opens with it.
        set_terminal(&places, &Scan::read(&places), "xt.desktop", 3).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("Exec=true --run sh %F\n"), "{text}");
        choose(&places, "editor", "gedit.desktop").unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn the_terminal_is_first_in_its_list_and_the_rest_stays() {
        let (_dir, places) = machine();
        let r = terminal_row(&Scan::read(&places));
        assert_eq!(r.labels, ["Not chosen: Term", "Term", "XT"]);
        let path = places.config[0].join("xdg-terminals.list");
        std::fs::write(&path, "# mine\nterm.desktop\nxt.desktop:new\n").unwrap();
        let scan = Scan::read(&places);
        assert_eq!(scan.chosen_terminal().unwrap(), ["sh", "-e"]);
        set_terminal(&places, &scan, "xt.desktop", 3).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\nxt.desktop\nterm.desktop\n");
        let scan = Scan::read(&places);
        assert_eq!(terminal_row(&scan).at, 2);
        assert_eq!(scan.chosen_terminal().unwrap(), ["true", "--run"]);
        let lua = "hl.env(\"A\", \"b\")\n";
        let on = apply_env(lua, &scan, true).unwrap();
        assert!(env_on(&on) && on.contains("hl.env(\"TERMINAL\", \"true\", true)\n"), "{on}");
        assert_eq!(apply_env(&on, &scan, false).unwrap(), lua);
        assert!(set_terminal(&places, &scan, "view.desktop", 3).is_err());
        set_terminal(&places, &scan, "", 3).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\n");
    }

    #[test]
    fn a_key_starts_what_is_chosen() {
        let (_dir, places) = machine();
        let start = |id: &str| Scan::read(&places).start(id);
        // Nothing chosen: what would open a link, without a link.
        assert_eq!(start("browser").unwrap(), ["env", "A=1", "sh"]);
        assert_eq!(start("editor").unwrap(), ["sh", "-e", "sh"]);
        assert_eq!(start(TERMINAL).unwrap(), ["sh"]);
        assert!(start("mail").is_err() && start("nope").is_err());
        choose(&places, "editor", "gedit.desktop").unwrap();
        assert_eq!(start("editor").unwrap(), ["true"]);
        // A terminal app, through the file that opens it in one.
        choose(&places, "editor", "edit.desktop").unwrap();
        assert_eq!(start("editor").unwrap(), ["sh", "-e", "sh"]);
        assert_eq!(Scan::read(&places).opener("editor").unwrap().name, "Edit");
        assert_eq!(bare("app --title 50%% -- %U"), ["app", "--title", "50%", "--"]);
    }

    #[test]
    fn a_key_of_their_own_is_known_by_its_program() {
        let of = |programs: &[&str]| Opener {
            name: String::new(),
            programs: programs.iter().map(|p| p.to_string()).collect(),
        };
        let (t, f, b) = (of(&["kitty", "foot"]), of(&["yazi", "thunar"]), of(&["firefox"]));
        let all = [('t', &t), ('f', &f), ('b', &b)];
        for (command, what) in [
            ("kitty", Some('t')),
            ("/usr/bin/kitty --single-instance", Some('t')),
            ("uwsm app -- foot", Some('t')),
            ("kitty yazi", Some('f')),
            ("kitty -e yazi ~/Downloads", Some('f')),
            ("kitty btop", None),
            ("thunar", Some('f')),
            ("thunar ~/Downloads", None),
            ("firefox --new-window", Some('b')),
            ("firefox https://example.org", None),
            ("rofi -show drun", None),
            ("", None),
        ] {
            assert_eq!(recognize(command, &all, 't'), what, "{command}");
        }
    }

    #[test]
    fn a_terminal_run_through_flatpak_is_started_by_its_app_id() {
        let exec = "/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=wezterm \
                    --file-forwarding org.wezfurlong.wezterm start --cwd . @@u %U @@";
        let (start, name) = launch_of(exec, "/usr/bin/flatpak");
        assert_eq!(start, ["flatpak", "run", "org.wezfurlong.wezterm"]);
        assert_eq!(name, "wezterm");
        assert_eq!(terminal_args(&name), ["start", "--"]);
        let (start, name) = launch_of("flatpak run com.mitchellh.ghostty", "flatpak");
        assert_eq!((start.len(), name.as_str()), (3, "ghostty"));
        assert_eq!(
            launch_of("kitty --single-instance", "kitty"),
            (vec!["kitty".into()], "kitty".into())
        );
    }

    #[test]
    fn an_exec_line_gives_its_program() {
        assert_eq!(program("\"/opt/my app/run\" %U").as_deref(), Some("/opt/my app/run"));
        assert_eq!(program("env -u X A=b kitty").as_deref(), Some("kitty"));
        assert_eq!(program("sh -c \"echo $HOME\"").as_deref(), Some("sh"));
        assert_eq!(program("").as_deref(), None);
    }
}
