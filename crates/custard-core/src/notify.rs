//! Notifications through hyprcustard's bar, and the other daemons that
//! show them.
//!
//! Only one program at a time can serve notifications: whichever holds
//! `org.freedesktop.Notifications` on the session bus. The bar asks for the
//! name when its notifications are turned on, and again when another daemon
//! that holds it goes, so it takes over as soon as that one stops
//! (tried with dunst on a private bus). Handing over therefore means
//! commenting out the other daemon's start line, so it does not come back
//! at the next login, and stopping it now. Giving back puts the line back
//! as it was. A daemon that the session bus starts on demand (dunst ships
//! such a file) starts by itself again when the bar is not serving. That
//! needs only one notification sent before the bar is up, at login or while
//! it restarts, and the daemon would then keep the name for good. So the bar
//! has [`take`] stop it each time it starts serving.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde::Serialize;

use crate::bar::Line;
use crate::error::{Error, Result};
use crate::walls::startup::{has_word, lines_outside_blocks, movable, split_keep};

/// What a handed-over line starts with, after its indentation.
pub const MOVED: &str = "-- [notifications moved to the HyprCustard bar] ";

/// Programs that serve notifications, as their processes are named.
pub const DAEMONS: &[&str] = &[
    "dunst",
    "mako",
    "swaync",
    "fnott",
    "xfce4-notifyd",
    "notification-daemon",
    "mate-notification-daemon",
    "lxqt-notificationd",
    "deadd-notification-center",
    "wired",
    "notify-osd",
];

/// Lines outside every managed block, not commented out and not key
/// bindings, that start another notification daemon.
pub fn user_lines(text: &str) -> Vec<Line> {
    lines_outside_blocks(text)
        .filter(|(_, l)| {
            let t = l.trim_start();
            !t.starts_with("--")
                && !t.starts_with('#')
                && t.contains("exec")
                && !t.contains("bind")
                && DAEMONS.iter().any(|w| has_word(t, w))
        })
        .map(|(number, l)| Line {
            number,
            text: l.trim().to_string(),
            movable: movable(l),
            file: String::new(),
        })
        .collect()
}

/// Lines the app commented out when the bar took notifications over.
pub fn moved_lines(text: &str) -> Vec<Line> {
    text.lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let rest = l.trim_start().strip_prefix(MOVED)?;
            Some(Line {
                number: i + 1,
                text: rest.trim().to_string(),
                movable: true,
                file: String::new(),
            })
        })
        .collect()
}

/// Comment out the user's lines that start another notification daemon, in `text`, the file `file`
/// (its name, for a refusal). Refused, with nothing changed, when such a
/// line holds other code too.
pub fn take_lines(text: &str, file: &str) -> Result<String> {
    let lines = user_lines(text);
    let stuck: Vec<String> =
        lines.iter().filter(|l| !l.movable).map(|l| l.number.to_string()).collect();
    if !stuck.is_empty() {
        return Err(Error::other(format!(
            "{} {} of {} starts a notification daemon alongside other code, so it \
             cannot be commented out on its own. Put the start command on a line of its own, \
             or remove it yourself, and try again",
            if stuck.len() == 1 { "Line" } else { "Lines" },
            stuck.join(", "),
            file
        )));
    }
    let numbers: Vec<usize> = lines.iter().map(|l| l.number).collect();
    Ok(split_keep(text)
        .into_iter()
        .enumerate()
        .map(|(i, l)| {
            if numbers.contains(&(i + 1)) {
                let indent = &l[..l.len() - l.trim_start().len()];
                format!("{indent}{MOVED}{}", &l[indent.len()..])
            } else {
                l.to_string()
            }
        })
        .collect())
}

/// Comment out the lines that start another daemon.
///
/// Refused, with nothing changed, when such a line holds other code too.
pub fn hand_over(text: &str) -> Result<String> {
    take_lines(text, "hyprland.lua")
}

/// Put the handed-over lines back as they were.
pub fn give_back(text: &str) -> String {
    split_keep(text)
        .into_iter()
        .map(|l| {
            let indent = &l[..l.len() - l.trim_start().len()];
            match l[indent.len()..].strip_prefix(MOVED) {
                Some(rest) => format!("{indent}{rest}"),
                None => l.to_string(),
            }
        })
        .collect()
}

/// Who serves notifications now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Serving {
    /// The process holding the name, as it is named; empty when none does.
    pub by: String,
    /// Whether that is a Quickshell, which hyprcustard's bar runs in.
    pub bar: bool,
}

/// Ask the session bus who holds `org.freedesktop.Notifications`.
pub fn serving() -> Serving {
    if cfg!(test) {
        return Serving::default();
    }
    let by = holder(&name_status()).map(|(_, by)| by).unwrap_or_default();
    let bar = is_bar(&by);
    Serving { by, bar }
}

/// What busctl says of the name's holder; empty when nothing holds it.
/// Asking starts no daemon.
fn name_status() -> String {
    Command::new("busctl")
        .args(["--user", "status", "org.freedesktop.Notifications"])
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

/// The holder's process and its name, from [`name_status`].
fn holder(status: &str) -> Option<(u32, String)> {
    let get = |key: &str| status.lines().find_map(|l| l.strip_prefix(key)).map(str::trim);
    Some((get("PID=")?.parse().ok()?, get("Comm=")?.to_string()))
}

/// Whether a process of this name is a Quickshell.
fn is_bar(comm: &str) -> bool {
    comm == "qs" || comm == "quickshell"
}

/// A made-up notification for "Send an example".
struct Example {
    app: &'static str,
    icon: &'static str,
    summary: &'static str,
    body: &'static str,
    /// (key, label) pairs.
    actions: &'static [(&'static str, &'static str)],
}

/// The examples "Send an example" takes turns with.
const EXAMPLES: &[Example] = &[
    Example {
        app: "Firefox",
        icon: "folder-download",
        summary: "Download finished",
        body: "report-2026.pdf is in your Downloads folder.",
        actions: &[("default", "Open"), ("show", "Show in folder")],
    },
    Example {
        app: "Mail",
        icon: "mail-unread",
        summary: "Alex Kim",
        body: "Are we still on for lunch tomorrow? I can book the place near the office.",
        actions: &[("default", "Open"), ("later", "Remind me")],
    },
    Example {
        app: "Screenshot",
        icon: "image-x-generic",
        summary: "Screenshot saved",
        body: "It is in Pictures/Screenshots.",
        actions: &[],
    },
];

/// Send example number `n` (taking turns through a few) as any app would,
/// through the session bus, so whatever serves notifications shows it with
/// its own settings: the sound, do not disturb, the place and the timeout.
/// Says which one it sent.
pub fn example(n: u64) -> Result<String> {
    let Example { app, icon, summary, body, actions } = &EXAMPLES[n as usize % EXAMPLES.len()];
    if cfg!(test) {
        return Ok(format!("Sent \u{201c}{summary}\u{201d}"));
    }
    // `--` ends busctl's own options, so the timeout's -1 is not read as one.
    let mut args: Vec<String> = [
        "--user",
        "--",
        "call",
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "Notify",
        "susssasa{sv}i",
        app,
        "0",
        icon,
        summary,
        body,
    ]
    .iter()
    .map(|a| a.to_string())
    .collect();
    args.push((actions.len() * 2).to_string());
    for (key, label) in actions.iter() {
        args.push(key.to_string());
        args.push(label.to_string());
    }
    // No hints; the server's own timeout.
    args.extend(["0", "-1"].map(String::from));
    let out = Command::new("busctl")
        .args(&args)
        .output()
        .map_err(|e| Error::other(format!("could not run busctl (from systemd): {e}")))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(Error::other(format!("Nothing took the notification: {why}")));
    }
    Ok(format!("Sent \u{201c}{summary}\u{201d}"))
}

/// The other daemons running now, by name.
pub fn running() -> Vec<String> {
    DAEMONS.iter().filter(|d| !crate::procs::named(d).is_empty()).map(|d| d.to_string()).collect()
}

/// Stop the other daemons that are running, and say which.
pub fn stop_others() -> Vec<String> {
    let names = running();
    for name in &names {
        for pid in crate::procs::named(name) {
            let _ = Command::new("kill").arg(pid.to_string()).status();
        }
    }
    names
}

/// `custard-watch --take-notifications`: [`take`].
pub const TAKE: &str = "--take-notifications";

/// Hand notifications to the bar that asks for them as it starts: stop the
/// daemon that got in first, and see that the bar has the name. Only one the
/// session bus started on demand ([`on_demand_only`]): one the user starts
/// is theirs to hand over, on the Notifications page. Says which it stopped.
pub fn take(config: &Path) -> Option<&'static str> {
    const LOOK: Duration = Duration::from_millis(200);
    let mut stopped = None;
    let mut told = Vec::new();
    // Looks until the bar has it: another notification before it does would
    // have the bus start the daemon again.
    for _ in 0..25 {
        let status = name_status();
        match holder(&status) {
            Some((_, by)) if is_bar(&by) => break,
            Some((pid, _)) if !told.contains(&pid) => {
                let daemon = daemon_running_as(pid)?;
                if !on_demand_only(daemon, &status, config) {
                    return stopped;
                }
                let _ = Command::new("kill").arg(pid.to_string()).status();
                told.push(pid);
                stopped = Some(daemon);
            }
            _ => {}
        }
        std::thread::sleep(LOOK);
    }
    stopped
}

/// Whether only the session bus starts `daemon`: it has a file for that, no
/// line of the config starts it, and it is not an enabled service. Such a
/// one comes back by itself when the bar stops serving.
fn on_demand_only(daemon: &str, status: &str, config: &Path) -> bool {
    if !crate::desktop::all_on_demand(&crate::desktop::data_dirs()).contains(daemon) {
        return false;
    }
    if started_by_config(daemon, config) {
        return false;
    }
    let unit = status.lines().find_map(|l| l.strip_prefix("UserUnit=")).map(str::trim);
    let enabled = unit.filter(|u| u.ends_with(".service")).is_some_and(|u| {
        Command::new("systemctl")
            .args(["--user", "is-enabled", u])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim().starts_with("enabled"))
    });
    !enabled
}

/// Whether a line of the config, or of a file it loads, starts `daemon`.
fn started_by_config(daemon: &str, config: &Path) -> bool {
    crate::config_tree::read(config)
        .parts
        .iter()
        .flat_map(|p| user_lines(&p.text))
        .any(|l| has_word(&l.text, daemon))
}

/// Which known daemon process `pid` is.
fn daemon_running_as(pid: u32) -> Option<&'static str> {
    DAEMONS.iter().copied().find(|d| crate::procs::named(d).contains(&pid))
}

/// Start `name` again, on its own, after the lines were given back.
pub fn start(name: &str) -> Result<()> {
    if !DAEMONS.contains(&name) {
        return Err(Error::other(format!("{name} is not a notification daemon")));
    }
    crate::uwsm::start_detached(&[name])
        .map_err(|e| Error::other(format!("could not start {name}: {e}")))
}

/// The daemon a handed-over line starts, by name.
pub fn daemon_of(line: &str) -> Option<&'static str> {
    DAEMONS.iter().copied().find(|d| has_word(line, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_holder_is_read_from_busctl() {
        let status = "PID=435463\nPIDFDId=9\nPPID=956\nComm=dunst\nCommandLine=/usr/bin/dunst\n";
        assert_eq!(holder(status), Some((435463, "dunst".into())));
        assert_eq!(holder(""), None);
        assert!(is_bar("qs") && is_bar("quickshell") && !is_bar("dunst"));
        // Only a known daemon is ever stopped: not this test, say.
        assert_eq!(daemon_running_as(std::process::id()), None);
    }

    #[test]
    fn a_daemon_the_config_starts_is_the_users_to_hand_over() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("hyprland.lua");
        std::fs::write(&config, CONFIG).unwrap();
        assert!(started_by_config("dunst", &config));
        assert!(!started_by_config("mako", &config));
        assert!(!on_demand_only("dunst", "", &config));
        std::fs::write(&config, hand_over(CONFIG).unwrap()).unwrap();
        assert!(!started_by_config("dunst", &config), "handed over");
    }

    #[test]
    fn the_examples_take_turns() {
        let first = example(0).unwrap();
        assert_ne!(first, example(1).unwrap());
        assert_eq!(first, example(EXAMPLES.len() as u64).unwrap());
    }

    const CONFIG: &str = "hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"waybar\")\n    \
                          hl.exec_cmd(\"dunst\")\nend)\n-- hl.exec_cmd(\"mako\")\n\
                          hl.bind(\"SUPER + N\", hl.dsp.exec_cmd(\"dunstctl history-pop\"))\n";

    #[test]
    fn a_daemons_start_line_is_found_and_not_a_binding_or_a_comment() {
        let lines = user_lines(CONFIG);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert_eq!((lines[0].number, lines[0].text.as_str()), (3, "hl.exec_cmd(\"dunst\")"));
        assert!(lines[0].movable);
    }

    #[test]
    fn handing_over_comments_it_out_and_giving_back_restores_it_exactly() {
        let moved = hand_over(CONFIG).unwrap();
        assert!(user_lines(&moved).is_empty());
        assert_eq!(moved_lines(&moved).len(), 1);
        assert!(moved.contains(&format!("    {MOVED}hl.exec_cmd(\"dunst\")\n")), "{moved}");
        assert_eq!(give_back(&moved), CONFIG);
        assert_eq!(daemon_of(&moved_lines(&moved)[0].text), Some("dunst"));
    }

    #[test]
    fn a_line_holding_other_code_is_refused_whole() {
        let text = "hl.exec_cmd(\"waybar\") hl.exec_cmd(\"mako\")\n";
        assert!(hand_over(text).is_err());
    }

    #[test]
    fn only_a_daemon_can_be_started() {
        assert!(start("rm").is_err());
    }
}
