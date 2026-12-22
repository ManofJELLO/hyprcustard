//! The keyring: the program that keeps the passwords apps save, such as a
//! browser's, a mail app's and Git's, behind one password of its own.
//!
//! Apps ask for it on the session bus by the name `org.freedesktop.secrets`
//! (the Secret Service). GNOME and KDE start one with the session; plain
//! Hyprland starts none, so apps either ask for every password again or
//! keep them in plain files.
//!
//! A keyring is chosen the way the bus itself starts programs: a D-Bus
//! service file in the user's own folder ([`service_path`]) says which
//! program to start when an app first asks. The bus reads the user's folder
//! before the system's, so the choice also wins over a keyring that is only
//! installed, which matters because gnome-keyring takes the name from
//! KeePassXC whenever it starts. Nothing is added to the Hyprland config.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::default_apps::{base, Places};
use crate::error::{Error, Result};
use crate::paths;

/// The name apps ask for.
pub const BUS_NAME: &str = "org.freedesktop.secrets";

/// What the bus calls the file that starts a program for a name.
const SERVICE_FILE: &str = "org.freedesktop.secrets.service";

/// The first line of the file hyprcustard writes, by which it knows its own.
const MARK: &str = "# Written by hyprcustard";

/// Where programs live that are not meant to be typed.
const LIBEXEC: &[&str] = &["/usr/lib", "/usr/libexec", "/usr/local/lib", "/usr/local/libexec"];

/// A keyring hyprcustard knows.
#[derive(Debug, PartialEq, Eq)]
pub struct Keyring {
    /// Its name in commands.
    pub id: &'static str,
    /// What the page calls it.
    pub name: &'static str,
    /// The package that has it.
    pub package: &'static str,
    /// The programs that answer for it, the one to start first.
    programs: &'static [&'static str],
    /// What goes after the program.
    args: &'static str,
    /// What to know about it.
    note: &'static str,
}

/// The keyrings, best known first.
pub const KEYRINGS: &[Keyring] = &[
    Keyring {
        id: "gnome-keyring",
        name: "GNOME Keyring",
        package: "gnome-keyring",
        programs: &["gnome-keyring-daemon"],
        args: "--start --foreground --components=secrets",
        note: "It unlocks with your login password only if your login screen hands that over; \
               otherwise it asks for a password of its own the first time an app needs one.",
    },
    Keyring {
        id: "keepassxc",
        name: "KeePassXC",
        package: "keepassxc",
        programs: &["keepassxc"],
        args: "",
        note: "It answers only with Secret Service integration turned on in its settings and \
               a database open.",
    },
    Keyring {
        id: "kwallet",
        name: "KWallet",
        package: "kwallet",
        programs: &["ksecretd", "kwalletd6", "kwalletd5"],
        args: "",
        note: "It asks for its password the first time an app needs one.",
    },
    Keyring {
        id: "oo7",
        name: "oo7",
        package: "oo7",
        programs: &["oo7-daemon"],
        args: "",
        note: "",
    },
];

/// The keyring a program answers for. A process's name is cut at 15
/// letters, so `gnome-keyring-d` is gnome-keyring too.
pub fn by_program(name: &str) -> Option<&'static Keyring> {
    let name = base(name);
    if name.is_empty() {
        return None;
    }
    KEYRINGS.iter().find(|k| {
        k.programs.iter().any(|p| *p == name || (name.len() == 15 && p.starts_with(name)))
    })
}

/// The file the bus starts a keyring by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Starter {
    /// Where it is.
    pub path: PathBuf,
    /// The program it starts, without its folder.
    pub program: String,
    /// It is in the user's own folder.
    pub mine: bool,
    /// hyprcustard wrote it.
    pub ours: bool,
}

/// What was found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// The installed keyrings, each with the program that starts it.
    pub installed: Vec<(&'static Keyring, PathBuf)>,
    /// The process that has the name now, as the bus tells it.
    pub serving: String,
    /// The file that starts one when an app asks, the first the bus reads.
    pub starter: Option<Starter>,
    /// KeePassXC's Secret Service integration is off, as its settings say.
    pub keepassxc_off: bool,
    /// KWallet's is.
    pub kwallet_off: bool,
}

/// The user's own service file, where a choice is written.
pub fn service_path(places: &Places) -> PathBuf {
    places.data[0].join("dbus-1/services").join(SERVICE_FILE)
}

impl Scan {
    /// Look at the machine: files, and one question to the session bus.
    pub fn read(places: &Places) -> Scan {
        let find = |p: &str| {
            if cfg!(test) {
                return None;
            }
            paths::which(p)
                .or_else(|| LIBEXEC.iter().map(|d| Path::new(d).join(p)).find(|f| f.is_file()))
        };
        let installed = KEYRINGS
            .iter()
            .filter_map(|k| k.programs.iter().find_map(|p| find(p)).map(|path| (k, path)))
            .collect();
        let config =
            |name: &str| std::fs::read_to_string(places.config[0].join(name)).unwrap_or_default();
        let ini = crate::colors::toolkits::ini_get;
        Scan {
            installed,
            serving: serving(),
            starter: starter(places),
            keepassxc_off: ini(&config("keepassxc/keepassxc.ini"), "FdoSecrets", "Enabled")
                .is_some_and(|v| v != "true"),
            kwallet_off: ini(&config("kwalletrc"), BUS_NAME, "apiEnabled")
                .is_some_and(|v| v == "false"),
        }
    }

    /// The keyring that has the name now.
    pub fn running(&self) -> Option<&'static Keyring> {
        by_program(&self.serving)
    }

    /// The keyring the bus would start.
    pub fn on_demand(&self) -> Option<&'static Keyring> {
        self.starter.as_ref().and_then(|s| by_program(&s.program))
    }

    /// The keyring chosen here, if one is.
    pub fn chosen(&self) -> Option<&'static Keyring> {
        self.starter.as_ref().filter(|s| s.ours).and_then(|s| by_program(&s.program))
    }

    /// The service file is the user's own, not hyprcustard's: then the
    /// choice is theirs.
    pub fn theirs(&self) -> Option<&Starter> {
        self.starter.as_ref().filter(|s| s.mine && !s.ours)
    }
}

/// The process that has the name: its command, as the bus tells it.
fn serving() -> String {
    if cfg!(test) {
        return String::new();
    }
    let out = std::process::Command::new("busctl").args(["--user", "status", BUS_NAME]).output();
    let Ok(out) = out else { return String::new() };
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines().find_map(|l| l.strip_prefix("Comm=")).unwrap_or("").trim().to_string()
}

/// The first service file for the name, in the order the bus reads them.
fn starter(places: &Places) -> Option<Starter> {
    for (i, data) in places.data.iter().enumerate() {
        let Ok(rd) = std::fs::read_dir(data.join("dbus-1/services")) else { continue };
        let mut files: Vec<PathBuf> = rd.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        // The file named for the service first: the one the bus prefers.
        files.sort_by_key(|p| p.file_name().is_none_or(|n| n != SERVICE_FILE));
        for path in files {
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            if !text.lines().any(|l| l.trim() == format!("Name={BUS_NAME}")) {
                continue;
            }
            let exec = text.lines().find_map(|l| l.trim().strip_prefix("Exec="));
            let program = exec.and_then(|e| e.split_whitespace().next()).unwrap_or("");
            return Some(Starter {
                program: base(program).to_string(),
                mine: i == 0,
                ours: text.starts_with(MARK),
                path,
            });
        }
    }
    None
}

/// Ask the bus to read its service files again, so a choice counts at once.
fn reload() {
    if cfg!(test) {
        return;
    }
    let _ = std::process::Command::new("busctl")
        .args([
            "--user",
            "call",
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "ReloadConfig",
        ])
        .output();
}

/// Choose the keyring `id`, or with an empty `id` take the choice out.
/// Says what happened.
pub fn choose(places: &Places, scan: &Scan, id: &str) -> Result<String> {
    let path = service_path(places);
    if let Some(theirs) = scan.theirs() {
        return Err(Error::other(format!(
            "{} is your own, and chooses {}; it is left to you",
            paths::contract(&theirs.path),
            theirs.program
        )));
    }
    if id.is_empty() {
        if path.is_file() {
            std::fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
        }
        reload();
        let now = Scan { starter: starter(places), ..scan.clone() };
        return Ok(match now.on_demand() {
            Some(k) => format!("No keyring is chosen here now; {} starts as installed", k.name),
            None => "No keyring is chosen now".into(),
        });
    }
    let (keyring, program) = scan
        .installed
        .iter()
        .find(|(k, _)| k.id == id)
        .ok_or_else(|| Error::other(format!("{id} is not an installed keyring")))?;
    let exec = format!("{} {}", program.display(), keyring.args);
    let text = format!(
        "{MARK}'s Default apps page: the keyring that starts when an app\n\
         # first asks for a saved password. Choose another there.\n\
         [D-BUS Service]\nName={BUS_NAME}\nExec={}\n",
        exec.trim()
    );
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    paths::write_atomic(&path, &text)?;
    reload();
    Ok(match scan.running() {
        Some(now) if now.id != keyring.id => format!(
            "{} keeps passwords from your next login; {} has them until then",
            keyring.name, now.name
        ),
        Some(_) => format!("{} keeps passwords", keyring.name),
        None => format!("{} keeps passwords now, starting when an app first asks", keyring.name),
    })
}

/// How it stands, in a sentence.
pub fn status(scan: &Scan) -> String {
    let theirs = scan.theirs().map(|s| paths::contract(&s.path));
    match (scan.running(), scan.on_demand()) {
        (Some(now), Some(next)) if now.id != next.id && scan.chosen().is_some() => format!(
            "{} has your passwords until you log out; {} does from your next login.",
            now.name, next.name
        ),
        (Some(now), _) => format!("{} is running and keeps your passwords.", now.name),
        (None, Some(k)) => match theirs {
            Some(file) => format!("{} starts when an app first asks, as {file} says.", k.name),
            None => format!("{} starts when an app first asks.", k.name),
        },
        (None, None) if !scan.serving.is_empty() => {
            format!("{} keeps your passwords.", scan.serving)
        }
        (None, None) if scan.installed.is_empty() => {
            "No keyring is installed, so apps keep passwords in plain files or ask for them \
             each time. gnome-keyring, KeePassXC or KWallet keeps them."
                .into()
        }
        (None, None) => "Nothing keeps them yet, so apps keep passwords in plain files or ask \
                         for them each time. Choose one, and it starts when an app first asks."
            .into(),
    }
}

/// The page's row.
pub fn view(scan: &Scan) -> Value {
    let mut ids = vec![""];
    let mut labels = vec!["Not chosen".to_string()];
    for (k, _) in &scan.installed {
        ids.push(k.id);
        labels.push(k.name.to_string());
    }
    let at = scan.chosen().and_then(|c| ids.iter().position(|i| *i == c.id)).unwrap_or(0);
    let mut notes = Vec::new();
    let shown = scan.chosen().or(scan.running()).or(scan.on_demand());
    if let Some(k) = shown {
        if !k.note.is_empty() {
            notes.push(k.note.to_string());
        }
        if k.id == "keepassxc" && scan.keepassxc_off {
            notes.push("Its Secret Service integration is off now.".into());
        }
        if k.id == "kwallet" && scan.kwallet_off {
            notes.push("Its Secret Service API is turned off in ~/.config/kwalletrc.".into());
        }
    }
    json!({
        "status": status(scan),
        "ids": ids,
        "labels": labels,
        "at": at,
        "notes": notes,
        "theirs": scan.theirs().map(|s| paths::contract(&s.path)),
        "installed": !scan.installed.is_empty(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> (tempfile::TempDir, Places) {
        let dir = tempfile::tempdir().unwrap();
        let places = Places {
            config: vec![dir.path().join("config")],
            data: vec![dir.path().join("home"), dir.path().join("usr")],
            desktops: vec!["hyprland".into()],
        };
        (dir, places)
    }

    fn system(places: &Places, program: &str) {
        let dir = places.data[1].join("dbus-1/services");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(SERVICE_FILE),
            format!("[D-BUS Service]\nName={BUS_NAME}\nExec=/usr/bin/{program} --start\n"),
        )
        .unwrap();
    }

    fn installed(ids: &[&str]) -> Vec<(&'static Keyring, PathBuf)> {
        let k = |id: &str| KEYRINGS.iter().find(|k| k.id == id).unwrap();
        ids.iter().map(|id| (k(id), PathBuf::from(format!("/usr/bin/{id}")))).collect()
    }

    #[test]
    fn a_process_name_cut_short_is_still_known() {
        assert_eq!(by_program("gnome-keyring-d").unwrap().id, "gnome-keyring");
        assert_eq!(by_program("/usr/bin/ksecretd").unwrap().id, "kwallet");
        assert_eq!(by_program("keepassxc").unwrap().id, "keepassxc");
        assert!(by_program("gnome-k").is_none() && by_program("").is_none());
    }

    #[test]
    fn a_choice_goes_before_the_systems_and_comes_out_again() {
        let (_dir, places) = places();
        system(&places, "gnome-keyring-daemon");
        let mut scan =
            Scan { installed: installed(&["gnome-keyring", "keepassxc"]), ..Scan::default() };
        scan.starter = starter(&places);
        assert_eq!(scan.on_demand().unwrap().id, "gnome-keyring");
        assert!(scan.chosen().is_none());
        assert_eq!(view(&scan)["at"], 0);

        choose(&places, &scan, "keepassxc").unwrap();
        scan.starter = starter(&places);
        assert_eq!(scan.chosen().unwrap().id, "keepassxc");
        assert_eq!(scan.on_demand().unwrap().id, "keepassxc");
        assert_eq!(view(&scan)["at"], 2);
        let text = std::fs::read_to_string(service_path(&places)).unwrap();
        assert!(text.contains("Exec=/usr/bin/keepassxc\n"), "{text}");

        // A running one keeps the name until the next login.
        scan.serving = "gnome-keyring-d".into();
        assert!(status(&scan).contains("from your next login"), "{}", status(&scan));

        let said = choose(&places, &scan, "").unwrap();
        assert!(said.contains("GNOME Keyring starts as installed"), "{said}");
        assert!(!service_path(&places).exists());
        assert!(choose(&places, &scan, "kwallet").is_err());
    }

    #[test]
    fn a_service_file_of_the_users_own_is_left_alone() {
        let (_dir, places) = places();
        let path = service_path(&places);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let theirs = format!("[D-BUS Service]\nName={BUS_NAME}\nExec=/usr/bin/kwalletd6\n");
        std::fs::write(&path, &theirs).unwrap();
        let scan = Scan {
            installed: installed(&["gnome-keyring"]),
            starter: starter(&places),
            ..Scan::default()
        };
        assert!(scan.theirs().is_some());
        assert!(choose(&places, &scan, "gnome-keyring").is_err());
        assert!(choose(&places, &scan, "").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), theirs);
        assert!(view(&scan)["theirs"].as_str().is_some());
    }

    #[test]
    fn with_nothing_installed_the_packages_are_named() {
        let scan = Scan::default();
        assert!(status(&scan).contains("gnome-keyring, KeePassXC or KWallet"));
        assert_eq!(view(&scan)["labels"].as_array().unwrap().len(), 1);
    }
}
