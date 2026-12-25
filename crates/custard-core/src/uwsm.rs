//! Whether the session runs under uwsm, the Universal Wayland Session
//! Manager.
//!
//! uwsm runs the compositor as a systemd user service,
//! `wayland-wm@<id>.service`, and asks two things of what runs in the
//! session: start apps in units of their own (`uwsm app -- <command>`), not
//! inside the compositor's service, and end the session with `uwsm stop`, not
//! the compositor's own exit.
//!
//! Where Hyprland runs is what gives it away: under uwsm its control group is
//! that service. The other signs mislead.
//! - `graphical-session.target` is active in a plain session too, since
//!   Hyprland starts its own `hyprland-session.target`. So `uwsm check
//!   is-active`, which counts that target, says yes there.
//! - `MANAGERPID`, which Hyprland itself goes by, is set in every systemd
//!   service, the colors watcher started as a user service included.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

use crate::model::lua_quote;

/// What starts a program in a unit of its own.
pub const APP: [&str; 3] = ["uwsm", "app", "--"];

/// Programs that only run a moment, or start something elsewhere
/// themselves, which no unit of their own is wanted for.
const BRIEF: &[&str] = &[
    "systemctl",
    "hyprctl",
    "hyprpm",
    "notify-send",
    "dbus-update-activation-environment",
    "busctl",
    "uwsm",
    "uwsm-app",
    "app2unit",
    "runapp",
    "systemd-run",
    "exec",
    "xhost",
    "xrdb",
    "xsetroot",
    "setxkbmap",
    "gsettings",
    "dconf",
    "wpctl",
    "pactl",
    "brightnessctl",
    "playerctl",
];

/// What starts a program in a unit of its own already.
const IN_UNIT: &[&str] = &["uwsm app", "uwsm-app", "app2unit", "runapp", "systemd-run"];

/// Whether `command`, a line for a shell, can run as `uwsm app -- <command>`:
/// one program with its arguments, not a shell's `;`, `&&`, pipe,
/// redirection or `VAR=value` in front, and not one that is over at once or
/// starts something elsewhere ([`BRIEF`]).
pub fn wrappable(command: &str) -> bool {
    simple(command) && !brief(command)
}

/// Whether `command`'s program is one of [`BRIEF`].
fn brief(command: &str) -> bool {
    let Some(first) = command.split_whitespace().next() else { return false };
    let first = first.trim_matches(|c| c == '\'' || c == '"');
    BRIEF.contains(&first.rsplit('/').next().unwrap_or(first))
}

/// Whether `command` is one program with its arguments: no shell `;`, `&&`,
/// pipe, redirection, group, open quote or `VAR=value` in front, nor
/// Hyprland's window rules (`[workspace 2 silent] kitty`), which only count
/// at the very start.
pub(crate) fn simple(command: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for c in command.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        match (quote, c) {
            (Some('\''), '\'') => quote = None,
            (Some('\''), _) => {}
            (_, '\\') => escaped = true,
            (Some('"'), '"') => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, ';' | '&' | '|' | '<' | '>' | '(' | ')' | '\n') => return false,
            _ => {}
        }
    }
    let Some(first) = command.split_whitespace().next() else { return false };
    quote.is_none() && !first.contains('=') && !first.starts_with('[')
}

/// `command` past what starts it in a unit of its own (`uwsm app --` and
/// the like), as it runs in the end.
pub(crate) fn past_launcher(command: &str) -> &str {
    let mut rest = command.trim_start();
    for launcher in ["uwsm app", "uwsm-app", "app2unit", "runapp"] {
        if let Some(r) = rest.strip_prefix(launcher) {
            if r.is_empty() || r.starts_with(char::is_whitespace) {
                rest = r.trim_start();
                rest = rest.strip_prefix("--").map(str::trim_start).unwrap_or(rest);
                break;
            }
        }
    }
    rest
}

/// How a line of the user's own config that starts something at login
/// stands with uwsm, which asks each program to start in a unit of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// In a unit of its own already, or over at once: nothing to do.
    Fine,
    /// One program, which [`in_unit`] can start through `uwsm app --`.
    Movable,
    /// More than one command, or one this cannot read: for the user to
    /// split, one program to a line.
    ByHand,
}

/// How `line` stands, `command` being what it runs as far as it could be
/// read (else the line itself).
pub fn start(line: &str, command: &str) -> Start {
    if IN_UNIT.iter().any(|u| line.contains(u)) {
        Start::Fine
    } else if !simple(command) {
        Start::ByHand
    } else if brief(command) {
        Start::Fine
    } else if in_unit(line).is_some() {
        Start::Movable
    } else {
        Start::ByHand
    }
}

/// `line`, a call of `exec_cmd`, made to start its program through
/// `uwsm app --`: inside its string where it is given one, else in front of
/// the name that holds it (`"uwsm app -- " .. terminal`). `None` where its
/// argument is neither. The rest of the line, comment and indent included,
/// stays as it was.
///
/// The words are there in every session, not decided at login as in
/// hyprcustard's own blocks: they are the user's lines, kept as plain as
/// uwsm's own advice. `uwsm app` works in a session uwsm does not run too,
/// so the line still starts its program there, as long as uwsm is
/// installed.
pub fn in_unit(line: &str) -> Option<String> {
    let (a, b) = crate::bar_keys::exec_arg(line)?;
    let arg = &line[a..b];
    let at = a + (arg.len() - arg.trim_start().len());
    let body = arg.trim();
    let prefix = format!("{} ", APP.join(" "));
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let new = match body.chars().next()? {
        q @ ('"' | '\'') if literal_end(body) == Some(body.len()) => {
            format!("{q}{prefix}{}", &body[1..])
        }
        c if !c.is_ascii_digit() && body.chars().all(ident) => format!("\"{prefix}\" .. {body}"),
        _ => return None,
    };
    Some(format!("{}{new}{}", &line[..at], &line[at + body.len()..]))
}

/// Where the Lua string `s` opens with ends: the byte after its closing
/// quote.
fn literal_end(s: &str) -> Option<usize> {
    let quote = s.chars().next()?;
    let mut escaped = false;
    for (i, c) in s.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            c if c == quote => return Some(i + 1),
            _ => {}
        }
    }
    None
}

/// `command` as Hyprland should run it now: through `uwsm app --` in a uwsm
/// session when it can be ([`wrappable`]), else as it is.
pub fn now(command: &str) -> String {
    if session() && wrappable(command) {
        format!("{} {command}", APP.join(" "))
    } else {
        command.to_string()
    }
}

/// A command to start `argv` with, which outlives the caller: in a uwsm
/// session through `uwsm app --`, so it gets a unit of its own rather than
/// staying in the caller's, and as it is otherwise.
///
/// The process started is the program itself in the end: `uwsm app` hands
/// over to `systemd-run --scope`, which hands over to it, so its process id
/// is the program's.
pub fn command<S: AsRef<OsStr>>(argv: &[S]) -> Command {
    let brief = argv
        .first()
        .and_then(|p| Path::new(p.as_ref()).file_name())
        .and_then(OsStr::to_str)
        .is_some_and(|n| BRIEF.contains(&n));
    if session() && !brief {
        // A scope whatever the user presets: as a service it would run
        // apart from the process started here, which would end at once.
        let mut c = Command::new(APP[0]);
        c.args([APP[1], "-t", "scope", APP[2]]).args(argv);
        c
    } else {
        let mut c = Command::new(argv.first().map(AsRef::as_ref).unwrap_or(OsStr::new("true")));
        c.args(argv.iter().skip(1));
        c
    }
}

/// Wait until the process `pid`, started by [`command`], has become the
/// program asked for: until then it is uwsm, then systemd-run, which can
/// take most of a second on a busy machine. Not for longer than `limit`.
pub fn wait_handed_over(pid: u32, limit: std::time::Duration) {
    if !session() {
        return;
    }
    let until = std::time::Instant::now() + limit;
    while std::time::Instant::now() < until {
        match std::fs::read(format!("/proc/{pid}/cmdline")) {
            Ok(c) if handing_over(&c) => {}
            _ => return,
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// Whether a `/proc/<pid>/cmdline` is still uwsm's, by itself or run by
/// Python, or systemd-run's.
fn handing_over(cmdline: &[u8]) -> bool {
    cmdline.split(|b| *b == 0).take(2).any(|word| {
        let name = word.rsplit(|b| *b == b'/').next().unwrap_or(word);
        name == b"uwsm" || name == b"systemd-run"
    })
}

/// Start `argv` on its own, so it outlives the caller, and do not wait for
/// it: in a uwsm session in a unit of its own ([`command`]), otherwise in a
/// session of its own (`setsid -f`), or else a process group.
pub fn start_detached<S: AsRef<OsStr>>(argv: &[S]) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    let quiet = |c: &mut Command| {
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    };
    if !session() {
        if let Some(setsid) = crate::paths::which("setsid") {
            let mut c = Command::new(setsid);
            c.arg("-f").args(argv);
            quiet(&mut c);
            return c.status().map(|_| ());
        }
    }
    let mut c = command(argv);
    quiet(&mut c);
    // Its own process group, so a Ctrl-C meant for the caller in a terminal
    // does not reach it.
    let mut child = c.process_group(0).spawn()?;
    // Reaped if it ends while the caller runs, so it leaves no zombie.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// `custard-watch --logout`: end the session as it was started ([`logout`]).
pub const LOGOUT: &str = "--logout";

/// What ends a session uwsm does not run: a Lua config's dispatcher first,
/// then a .conf one's.
pub const EXIT: &str = "hyprctl dispatch 'hl.dsp.exit()' || hyprctl dispatch exit";

/// What ends this session. Under uwsm, `uwsm stop`, which stops the session's
/// units in order, the apps before the compositor: uwsm asks never to use
/// the compositor's own exit, which pulls it out from under them. Otherwise
/// Hyprland's exit ([`EXIT`]).
pub fn logout() -> Command {
    if session() {
        let mut c = Command::new("uwsm");
        c.arg("stop");
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", EXIT]);
        c
    }
}

/// Lua that runs `commands` once Hyprland is up: each a shell command, with
/// the comment that follows it on its line, if any.
///
/// Whether the session runs under uwsm is decided there, at each login, from
/// where Hyprland itself runs, as [`session`] decides it. So one config
/// serves a login through uwsm and one without, and lines written in one need
/// no change for the other.
pub fn at_login(commands: &[(&str, Option<&str>)]) -> String {
    let mut out = String::from("hl.on(\"hyprland.start\", function()\n");
    if commands.iter().any(|(c, _)| wrappable(c)) {
        out.push_str(
            "    -- Under uwsm, each program starts in a unit of its own, as uwsm asks.\n\
             \x20   local cgroup = io and io.open and io.open(\"/proc/self/cgroup\")\n\
             \x20   local uwsm = cgroup and cgroup:read(\"a\"):find(\"/wayland%-wm@\") ~= nil\n\
             \x20   if cgroup then cgroup:close() end\n\
             \x20   local function app(command) return uwsm and \"uwsm app -- \" .. command or command end\n",
        );
    }
    for (command, comment) in commands {
        let call = if wrappable(command) {
            format!("app({})", lua_quote(command))
        } else {
            lua_quote(command)
        };
        out.push_str(&format!("    hl.exec_cmd({call})"));
        if let Some(c) = comment {
            out.push_str(&format!(" -- {c}"));
        }
        out.push('\n');
    }
    out.push_str("end)\n");
    out
}

/// `inner`, a managed block's lines, with its start at login written again
/// by [`at_login`], as an older version that ran each command as it is
/// wrote it. `None` when it is written that way already, or has a line
/// [`at_login`] would not have written, which is then left alone.
pub fn renew_at_login(inner: &str) -> Option<String> {
    const START: &str = "hl.on(\"hyprland.start\", function()";
    let lines: Vec<&str> = inner.split_inclusive('\n').collect();
    let start = lines.iter().position(|l| l.trim() == START)?;
    let end = start + lines[start..].iter().position(|l| l.trim() == "end)")?;
    let helper = |t: &str| {
        t.starts_with("-- Under uwsm,")
            || t.starts_with("local cgroup =")
            || t.starts_with("local uwsm =")
            || t.starts_with("if cgroup then")
            || t.starts_with("local function app(")
    };
    let mut commands: Vec<(String, Option<String>)> = Vec::new();
    for l in &lines[start + 1..end] {
        let t = l.trim();
        if helper(t) {
            continue;
        }
        let (code, comment) = match t.rsplit_once(" -- ") {
            Some((code, c)) if code.ends_with(')') => (code, Some(c.trim().to_string())),
            _ => (t, None),
        };
        let command =
            crate::walls::startup::lua_string(exec_arg(code.strip_prefix("hl.exec_cmd(")?))?;
        commands.push((command, comment));
    }
    let as_lines: Vec<(&str, Option<&str>)> =
        commands.iter().map(|(c, m)| (c.as_str(), m.as_deref())).collect();
    let renewed =
        format!("{}{}{}", lines[..start].concat(), at_login(&as_lines), lines[end + 1..].concat());
    (renewed != inner).then_some(renewed)
}

/// The command a line [`at_login`] wrote runs, from the text after
/// `hl.exec_cmd(`: the Lua string, inside `app(...)` or not.
pub fn exec_arg(after_call: &str) -> &str {
    after_call.strip_prefix("app(").unwrap_or(after_call)
}

/// Whether this session's Hyprland runs under uwsm. Never from a unit test:
/// tests run inside the developer's own session.
pub fn session() -> bool {
    if cfg!(test) {
        return false;
    }
    let (Some(runtime), Ok(signature)) =
        (std::env::var_os("XDG_RUNTIME_DIR"), std::env::var("HYPRLAND_INSTANCE_SIGNATURE"))
    else {
        return false;
    };
    runs_under_uwsm(Path::new(&runtime), &signature, Path::new("/proc"))
}

/// Whether the Hyprland instance `signature` runs in uwsm's compositor
/// service: its process id is the first line of its lock file under
/// `runtime`, and its control group is in `proc`.
pub fn runs_under_uwsm(runtime: &Path, signature: &str, proc: &Path) -> bool {
    if signature.is_empty() || signature.contains('/') {
        return false;
    }
    let lock = runtime.join("hypr").join(signature).join("hyprland.lock");
    let Some(pid) = std::fs::read_to_string(lock)
        .ok()
        .and_then(|l| l.lines().next().and_then(|p| p.trim().parse::<u32>().ok()))
    else {
        return false;
    };
    std::fs::read_to_string(proc.join(pid.to_string()).join("cgroup"))
        .is_ok_and(|c| in_compositor_unit(&c))
}

/// Whether a `/proc/<pid>/cgroup` puts the process in uwsm's compositor
/// service. One `0::<path>` line under cgroup v2; a line for each hierarchy
/// under v1, where systemd's is `1:name=systemd:<path>`.
fn in_compositor_unit(cgroup: &str) -> bool {
    cgroup.lines().filter_map(|l| l.splitn(3, ':').nth(2)).any(|path| {
        path.split('/').any(|unit| unit.starts_with("wayland-wm@") && unit.ends_with(".service"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A runtime folder with instance `sig`'s lock naming `pid`, and a
    /// `/proc` where that process has `cgroup`.
    fn machine(pid: &str, cgroup: Option<&str>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let hypr = dir.path().join("run/hypr/sig");
        std::fs::create_dir_all(&hypr).unwrap();
        std::fs::write(hypr.join("hyprland.lock"), format!("{pid}\nwayland-1\n")).unwrap();
        if let Some(c) = cgroup {
            let p = dir.path().join("proc").join(pid);
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join("cgroup"), c).unwrap();
        }
        dir
    }

    fn under(dir: &tempfile::TempDir, sig: &str) -> bool {
        runs_under_uwsm(&dir.path().join("run"), sig, &dir.path().join("proc"))
    }

    #[test]
    fn hyprland_in_uwsms_service_is_a_uwsm_session() {
        let d = machine(
            "1040",
            Some(
                "0::/user.slice/user-1000.slice/user@1000.service/session.slice/\
                 wayland-wm@hyprland.desktop.service\n",
            ),
        );
        assert!(under(&d, "sig"));
        // A separate instance, such as a nested one, is not this one.
        assert!(!under(&d, "other"));
        assert!(!under(&d, "../sig"));
        assert!(!under(&d, ""));
    }

    #[test]
    fn a_login_session_or_another_service_is_not() {
        // Started by a display manager or from a TTY: the login session's
        // scope, as on the machine this was written on.
        let d = machine("1040", Some("0::/user.slice/user-1000.slice/session-1.scope\n"));
        assert!(!under(&d, "sig"));
        // Started by some other user service.
        let d = machine(
            "7",
            Some("0::/user.slice/user-1000.slice/user@1000.service/app.slice/hyprland.service\n"),
        );
        assert!(!under(&d, "sig"));
        // A process that is gone.
        assert!(!under(&machine("7", None), "sig"));
        assert!(!under(&machine("not a pid", None), "sig"));
    }

    #[test]
    fn one_program_with_its_arguments_can_have_a_unit_of_its_own() {
        for yes in [
            "qs -p '/home/a b/.config/quickshell/hyprcustard'",
            "/usr/bin/custard-watch",
            "custard-watch --keep-clipboard",
            "mpvpaper -o 'no-audio --loop-file' ALL \"/w/a;b.mp4\"",
            "wl-paste --type text --watch cliphist store",
            "env GDK_BACKEND=wayland foot",
            "/usr/lib/polkit-gnome/polkit-gnome-authentication-agent-1",
        ] {
            assert!(wrappable(yes), "{yes}");
        }
        for no in [
            "",
            "systemctl --user start hyprpolkitagent",
            "hyprctl setcursor Adwaita 24",
            "/usr/bin/hyprpm reload",
            "uwsm app -- foot",
            "sleep 3 && hyprctl dispatch x",
            "waybar; dunst",
            "cliphist list | wofi",
            "foot > /dev/null",
            "GDK_BACKEND=wayland foot",
            "pidof hyprlock || hyprlock",
            "(foot)",
            "foot 'unclosed",
            "exec foot",
            "[workspace 2 silent] foot",
        ] {
            assert!(!wrappable(no), "{no}");
        }
    }

    #[test]
    fn a_program_is_waited_for_until_uwsm_has_handed_over() {
        let argv = |s: &str| s.replace(' ', "\0").into_bytes();
        assert!(handing_over(&argv("/usr/bin/python3 /usr/bin/uwsm app -t scope -- swaybg")));
        assert!(handing_over(&argv("/usr/bin/systemd-run --user --scope -- swaybg -i /a.png")));
        assert!(!handing_over(&argv("swaybg -i /a.png")));
        assert!(!handing_over(b""), "gone, or a zombie");
    }

    #[test]
    fn a_line_with_window_rules_is_left_to_the_user() {
        let line = "hl.exec_cmd(\"[workspace 2 silent] firefox\")";
        assert_eq!(start(line, "[workspace 2 silent] firefox"), Start::ByHand);
    }

    #[test]
    fn outside_a_session_commands_start_as_they_are() {
        // Tests never count as a uwsm session.
        let c = command(&["foot", "--server"]);
        assert_eq!(c.get_program(), "foot");
        assert_eq!(c.get_args().collect::<Vec<_>>(), ["--server"]);
        assert_eq!(now("foot --server"), "foot --server");
    }

    #[test]
    fn a_line_of_ones_own_learns_uwsm_where_it_can() {
        let cases = [
            (
                "    hl.exec_cmd(\"wl-clip-persist --clipboard regular\")",
                "wl-clip-persist --clipboard regular",
                Start::Movable,
                Some("    hl.exec_cmd(\"uwsm app -- wl-clip-persist --clipboard regular\")"),
            ),
            (
                "hl.exec_cmd('mpvpaper -o \"a b\" ALL ~/w/') -- wall",
                "mpvpaper -o \"a b\" ALL ~/w/",
                Start::Movable,
                Some("hl.exec_cmd('uwsm app -- mpvpaper -o \"a b\" ALL ~/w/') -- wall"),
            ),
            (
                "hl.exec_cmd( terminal )",
                "kitty",
                Start::Movable,
                Some("hl.exec_cmd( \"uwsm app -- \" .. terminal )"),
            ),
            ("hl.exec_cmd(\"sleep 2; \" .. terminal)", "sleep 2; ", Start::ByHand, None),
            (
                "hl.exec_cmd(\"(sleep 2; \" .. top .. \") & steam\")",
                "hl.exec_cmd(...)",
                Start::ByHand,
                None,
            ),
            (
                "hl.exec_cmd(\"systemctl --user start hyprpolkitagent\")",
                "systemctl --user start hyprpolkitagent",
                Start::Fine,
                Some("hl.exec_cmd(\"uwsm app -- systemctl --user start hyprpolkitagent\")"),
            ),
            (
                "hl.exec_cmd(\"xhost si:localuser:root\")",
                "xhost si:localuser:root",
                Start::Fine,
                Some("hl.exec_cmd(\"uwsm app -- xhost si:localuser:root\")"),
            ),
            (
                "hl.exec_cmd(\"uwsm app -- waybar\")",
                "uwsm app -- waybar",
                Start::Fine,
                Some("hl.exec_cmd(\"uwsm app -- uwsm app -- waybar\")"),
            ),
            ("hl.exec_cmd(\"uwsm app -- \" .. terminal)", "hl.exec_cmd(...)", Start::Fine, None),
            ("hl.exec_cmd(\"kitty\", { workspace = 2 })", "hl.exec_cmd(...)", Start::ByHand, None),
        ];
        for (line, command, stands, rewritten) in cases {
            assert_eq!(start(line, command), stands, "{line}");
            assert_eq!(in_unit(line).as_deref(), rewritten, "{line}");
        }
    }

    #[test]
    fn outside_uwsm_log_out_is_hyprlands_exit() {
        // Tests never count as a uwsm session.
        let c = logout();
        assert_eq!(c.get_program(), "sh");
        assert_eq!(c.get_args().collect::<Vec<_>>(), ["-c", EXIT]);
    }

    #[test]
    fn a_login_block_wraps_only_what_it_can() {
        let lua = at_login(&[
            ("qs -p /b", None),
            ("systemctl --user start hyprpolkitagent", Some("polkit")),
        ]);
        assert!(lua.contains("    hl.exec_cmd(app(\"qs -p /b\"))\n"), "{lua}");
        assert!(
            lua.contains("    hl.exec_cmd(\"systemctl --user start hyprpolkitagent\") -- polkit\n")
        );
        assert_eq!(exec_arg("app(\"qs -p /b\"))"), "\"qs -p /b\"))");
        assert_eq!(exec_arg("\"x\")"), "\"x\")");
        // Nothing to wrap, no helper.
        let plain = at_login(&[("hyprctl setcursor a 24", None)]);
        assert_eq!(plain, "hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"hyprctl setcursor a 24\")\nend)\n");
    }

    #[test]
    fn an_older_login_block_is_written_again_once() {
        let old = "-- Mine.\nhl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"hypridle\") -- idle\n\
                   \x20   hl.exec_cmd(\"systemctl --user start hyprpolkitagent\") -- polkit\nend)\n";
        let new = renew_at_login(old).unwrap();
        assert_eq!(
            new,
            format!(
                "-- Mine.\n{}",
                at_login(&[
                    ("hypridle", Some("idle")),
                    ("systemctl --user start hyprpolkitagent", Some("polkit"))
                ])
            )
        );
        assert_eq!(renew_at_login(&new), None, "once");
        // A line it would not have written: left alone.
        assert_eq!(
            renew_at_login("hl.on(\"hyprland.start\", function()\n    print(1)\nend)\n"),
            None
        );
        assert_eq!(renew_at_login("-- no start here\n"), None);
    }

    /// The block run by Lua itself, as Hyprland runs it, with `hl` stood in
    /// for and `/proc/self/cgroup` read from `cgroup`: what it runs.
    fn run_block(lua: &str, cgroup: &str) -> Option<Vec<String>> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("cgroup"), cgroup).unwrap();
        let script = format!(
            "local real = io.open\n\
             io.open = function(p, ...) if p == \"/proc/self/cgroup\" then p = {} end return real(p, ...) end\n\
             hl = {{ on = function(_, f) f() end, exec_cmd = function(c) print(c) end }}\n{lua}",
            lua_quote(&dir.path().join("cgroup").to_string_lossy())
        );
        let out = Command::new("lua")
            .arg("-")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .ok()
            .map(|mut child| {
                use std::io::Write;
                child.stdin.take().unwrap().write_all(script.as_bytes()).unwrap();
                child.wait_with_output().unwrap()
            })?;
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        Some(String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect())
    }

    #[test]
    fn the_login_block_decides_at_login() {
        let lua = at_login(&[("qs -p '/a b'", None), ("hyprctl setcursor a 24", None)]);
        let uwsm = "0::/user.slice/user-1000.slice/user@1000.service/session.slice/\
                    wayland-wm@hyprland.desktop.service\n";
        let Some(under) = run_block(&lua, uwsm) else {
            eprintln!("no lua here to run the block with");
            return;
        };
        assert_eq!(under, ["uwsm app -- qs -p '/a b'", "hyprctl setcursor a 24"]);
        let plain = run_block(&lua, "0::/user.slice/user-1000.slice/session-1.scope\n").unwrap();
        assert_eq!(plain, ["qs -p '/a b'", "hyprctl setcursor a 24"]);
    }

    #[test]
    fn cgroup_v1_names_systemds_hierarchy() {
        let d = machine(
            "9",
            Some(
                "12:pids:/user.slice\n\
                 1:name=systemd:/user.slice/user-1000.slice/user@1000.service/session.slice/\
                 wayland-wm@hyprland\\x2duwsm.desktop.service\n0::/user.slice\n",
            ),
        );
        assert!(under(&d, "sig"));
    }
}
