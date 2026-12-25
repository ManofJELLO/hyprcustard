//! What happens when nobody is at the desk: hypridle's config.
//!
//! hypridle runs a command after a time with no input, and another when the
//! user is back. It holds off by itself while a video plays or an app asks
//! for the screen to stay on, so nothing here has to know about that.
//!
//! Locking goes the way the session does it: `loginctl lock-session` tells
//! whoever listens, and hypridle, which does, runs `lock_cmd`. So closing
//! the lid, `loginctl` and the timer all end at the same lock screen, once.
//!
//! hypridle reads its config as it starts, so a change restarts it.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::bar::BarSettings;
use crate::colors::wallpaper;
use crate::error::{Error, Result};
use crate::hypr_conf::{self, Conf, Owner};
use crate::paths;

/// The minutes each step can wait, 0 for never.
pub const MINUTES: &[u32] = &[0, 1, 2, 3, 4, 5, 8, 10, 12, 15, 20, 30, 45, 60, 90, 120, 180];

/// hypridle's systemd user unit.
pub const UNIT: &str = "hypridle.service";

/// The idle card's choices, in minutes without input; 0 is never.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IdleSettings {
    /// Turn the screen's brightness down. Only laptops and the like can.
    pub dim: u32,
    /// Lock.
    pub lock: u32,
    /// Turn the screens off.
    pub screen: u32,
    /// Suspend.
    pub suspend: u32,
    /// Lock before the machine suspends, whatever suspends it.
    pub before_sleep: bool,
}

impl Default for IdleSettings {
    fn default() -> Self {
        IdleSettings { dim: 4, lock: 10, screen: 12, suspend: 0, before_sleep: true }
    }
}

impl IdleSettings {
    /// The same, with no time over a day.
    pub fn sanitized(mut self) -> Self {
        for t in [&mut self.dim, &mut self.lock, &mut self.screen, &mut self.suspend] {
            *t = (*t).min(24 * 60);
        }
        self
    }
}

/// What the machine can do.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Machine {
    /// Its screen's brightness can be set.
    pub backlight: bool,
    /// brightnessctl, which sets it, is installed.
    pub brightnessctl: bool,
    /// What locks the screen, as a command; empty when nothing does.
    pub lock: String,
}

impl Machine {
    /// Look. The bar's power menu may name a locker of the user's.
    pub fn read(bar: &BarSettings) -> Machine {
        if cfg!(test) {
            return Machine::default();
        }
        Machine {
            backlight: std::fs::read_dir("/sys/class/backlight")
                .is_ok_and(|mut d| d.next().is_some()),
            brightnessctl: paths::which("brightnessctl").is_some(),
            lock: locker(&bar.power_lock, |p| paths::which(p).is_some()),
        }
    }
}

/// The command that locks: the user's for the bar's power menu, else the
/// first locker installed. Never `loginctl`, which would ask hypridle to
/// lock, which would run it again.
fn locker(mine: &str, installed: impl Fn(&str) -> bool) -> String {
    let mine = mine.trim();
    if !mine.is_empty() && !mine.contains("loginctl") {
        return mine.to_string();
    }
    crate::bar::LOCKERS
        .iter()
        .find(|(p, _)| installed(p))
        .map(|(_, c)| c.to_string())
        .unwrap_or_default()
}

/// hypridle's config.
pub fn conf() -> Conf {
    Conf::of("hypridle")
}

/// The program a lock command runs, past what only starts it (`env`,
/// `uwsm app --`, `setsid`): what `pidof` should look for. None for a
/// shell running a script, whose locker cannot be told from the words.
fn locker_program(command: &str) -> Option<&str> {
    const WRAPPERS: &[&str] = &["env", "setsid", "nice", "uwsm", "uwsm-app", "app2unit", "runapp"];
    const SHELLS: &[&str] = &["sh", "bash", "dash", "zsh", "fish"];
    let mut words = command.split_whitespace().peekable();
    let mut wrapped = false;
    while let Some(w) = words.next() {
        let name = w.rsplit('/').next().unwrap_or(w);
        if WRAPPERS.contains(&name) {
            wrapped = true;
            if name == "uwsm" && words.peek() == Some(&"app") {
                words.next();
            }
            continue;
        }
        if (wrapped && w.starts_with('-')) || (w.contains('=') && !w.starts_with('-')) {
            continue;
        }
        if SHELLS.contains(&name) || name.contains(['\'', '"', '$', '`']) || name.is_empty() {
            return None;
        }
        return Some(name);
    }
    None
}

/// The app's hypridle config.
pub fn render(settings: &IdleSettings, machine: &Machine) -> String {
    // On a Lua config `hyprctl dispatch` takes Lua.
    const ON: &str = "hyprctl dispatch 'hl.dsp.dpms({action = \"on\"})'";
    const OFF: &str = "hyprctl dispatch 'hl.dsp.dpms({action = \"off\"})'";
    const LOCK: &str = "loginctl lock-session";

    let mut out = String::from(
        "# What hypridle does while nobody is at the desk, from hyprcustard's Lock and\n\
         # idle page. Rewritten when a choice there changes, so change it there. Settings\n\
         # of your own go in hypridle.conf, below the line that loads this file.\n\
         \n\
         general {\n",
    );
    let locks = !machine.lock.is_empty();
    if locks {
        // One at a time, where the locker can be told by name. A second
        // one would fail anyway: a session holds one lock.
        let once = match locker_program(&machine.lock) {
            Some(program) => format!("pidof {program} || {}", machine.lock),
            None => machine.lock.clone(),
        };
        out.push_str(&format!("    lock_cmd = {}\n", hypr_conf::value(&once)));
        if settings.before_sleep {
            out.push_str(&format!("    before_sleep_cmd = {LOCK}\n"));
        }
    }
    out.push_str(&format!("    after_sleep_cmd = {ON}\n}}\n"));

    let dims = machine.backlight && machine.brightnessctl;
    for (on, minutes, then, back) in [
        (dims, settings.dim, "brightnessctl -s set 10%", "brightnessctl -r"),
        (locks, settings.lock, LOCK, ""),
        (true, settings.screen, OFF, ON),
        (true, settings.suspend, "systemctl suspend", ""),
    ] {
        if !on || minutes == 0 {
            continue;
        }
        out.push_str(&format!(
            "\nlistener {{\n    timeout = {}\n    on-timeout = {then}\n",
            minutes * 60
        ));
        if !back.is_empty() {
            out.push_str(&format!("    on-resume = {back}\n"));
        }
        out.push_str("}\n");
    }
    out
}

/// This session's hypridles.
fn pids() -> Vec<u32> {
    if cfg!(test) {
        return Vec::new();
    }
    wallpaper::session_processes(true)
        .into_iter()
        .filter(|(pid, argv)| wallpaper::program(argv) == "hypridle" && crate::procs::alive(*pid))
        .map(|(pid, _)| pid)
        .collect()
}

/// Whether hypridle runs in this session.
pub fn running() -> bool {
    !pids().is_empty()
}

/// Whether systemd starts hypridle, so it has to be asked to start it again.
pub fn by_systemd() -> bool {
    !cfg!(test)
        && Command::new("systemctl")
            .args(["--user", "is-active", "--quiet", UNIT])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
}

/// Stop hypridle, however it was started.
fn stop() -> Result<()> {
    if by_systemd() {
        systemctl("stop")?;
    }
    for signal in ["-TERM", "-KILL"] {
        let pids: Vec<String> = pids().iter().map(u32::to_string).collect();
        if pids.is_empty() {
            return Ok(());
        }
        let _ = Command::new("kill")
            .arg(signal)
            .args(&pids)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let until = Instant::now() + Duration::from_secs(2);
        while running() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    if running() {
        return Err(Error::other("hypridle did not stop, even when made to"));
    }
    Ok(())
}

fn systemctl(what: &str) -> Result<()> {
    let done = Command::new("systemctl")
        .args(["--user", what, UNIT])
        .stdin(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if done {
        Ok(())
    } else {
        Err(Error::other(format!("systemd could not {what} {UNIT}")))
    }
}

/// Start hypridle, or start it again so it reads its config.
fn restart() -> Result<()> {
    if by_systemd() {
        return systemctl("restart");
    }
    stop()?;
    // Started by Hyprland, as at login, so closing the app leaves it.
    crate::look::eval(&format!(
        "hl.exec_cmd({})",
        crate::model::lua_quote(&crate::uwsm::now("hypridle"))
    ))
}

/// What to do with the running hypridle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    /// Start it, again if it is running.
    Restart,
    /// Stop it.
    Stop,
}

/// Do it on a thread, since stopping waits until it has really gone. Of
/// several asked for at once, the last one is what counts.
pub fn run_later(what: Run) {
    static ASKED: AtomicU64 = AtomicU64::new(0);
    static TURN: Mutex<()> = Mutex::new(());
    if cfg!(test) || !crate::hyprctl::is_running() {
        return;
    }
    let mine = ASKED.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        let _turn = TURN.lock();
        if ASKED.load(Ordering::SeqCst) == mine {
            let _ = match what {
                Run::Restart => restart(),
                Run::Stop => stop(),
            };
        }
    });
}

/// Write the config again when hypridle uses it, and have a running one
/// read it. Returns whether it changed.
pub fn refresh(settings: &IdleSettings, machine: &Machine) -> Result<bool> {
    let conf = conf();
    if conf.owner() != Owner::Ours {
        return Ok(false);
    }
    let changed = conf.write(&render(settings, machine))?;
    if changed && running() {
        run_later(Run::Restart);
    }
    Ok(changed)
}

/// Whether fprintd is installed, for the lock screen's fingerprint switch.
pub fn fingerprints() -> bool {
    !cfg!(test)
        && (paths::which("fprintd-verify").is_some()
            || ["/usr/lib/fprintd", "/usr/libexec/fprintd"].iter().any(|p| Path::new(p).exists()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_locker_is_named_past_what_starts_it() {
        assert_eq!(locker_program("hyprlock"), Some("hyprlock"));
        assert_eq!(locker_program("/usr/bin/hyprlock --immediate"), Some("hyprlock"));
        assert_eq!(locker_program("uwsm app -- hyprlock"), Some("hyprlock"));
        assert_eq!(locker_program("env WAYLAND_DEBUG=0 setsid -f swaylock -f"), Some("swaylock"));
        assert_eq!(locker_program("sh -c 'hyprlock || swaylock'"), None);
        assert_eq!(locker_program("bash ~/lock.sh"), None);
    }

    fn laptop() -> Machine {
        Machine { backlight: true, brightnessctl: true, lock: "hyprlock".into() }
    }

    fn timeouts(text: &str) -> Vec<u32> {
        text.lines()
            .filter_map(|l| l.trim().strip_prefix("timeout = "))
            .map(|t| t.parse().unwrap())
            .collect()
    }

    #[test]
    fn each_step_waits_its_minutes_and_never_is_left_out() {
        let s = IdleSettings { suspend: 30, ..Default::default() };
        let text = render(&s, &laptop());
        assert_eq!(timeouts(&text), [240, 600, 720, 1800]);
        assert!(text.contains("lock_cmd = pidof hyprlock || hyprlock\n"), "{text}");
        assert!(text.contains("before_sleep_cmd = loginctl lock-session\n"));
        assert_eq!(text.matches('{').count(), text.matches('}').count());
        let s = IdleSettings { dim: 0, lock: 0, screen: 0, suspend: 0, before_sleep: false };
        let text = render(&s, &laptop());
        assert!(timeouts(&text).is_empty() && !text.contains("before_sleep_cmd"), "{text}");
    }

    #[test]
    fn a_step_the_machine_cannot_do_is_left_out() {
        let s = IdleSettings::default();
        let desk = Machine { lock: "swaylock -f".into(), ..Default::default() };
        let text = render(&s, &desk);
        assert_eq!(timeouts(&text), [600, 720]);
        assert!(text.contains("lock_cmd = pidof swaylock || swaylock -f\n"), "{text}");
        // Nothing to lock with: only the screen goes off.
        let text = render(&s, &Machine::default());
        assert_eq!(timeouts(&text), [720]);
        assert!(!text.contains("lock-session"), "{text}");
    }

    #[test]
    fn the_lock_command_never_asks_for_itself() {
        let all = |_: &str| true;
        assert_eq!(locker("", all), "hyprlock");
        assert_eq!(locker("loginctl lock-session", all), "hyprlock");
        assert_eq!(locker(" gtklock -d ", all), "gtklock -d");
        assert_eq!(locker("", |p| p == "swaylock"), "swaylock -f");
        assert_eq!(locker("loginctl lock-session", |_| false), "");
    }

    #[test]
    fn the_defaults_are_on_the_page() {
        let d = IdleSettings::default();
        for m in [d.dim, d.lock, d.screen, d.suspend] {
            assert!(MINUTES.contains(&m), "{m}");
        }
        let s: IdleSettings = toml::from_str("lock = 999999\n").unwrap();
        assert_eq!(s.sanitized().lock, 24 * 60);
    }
}
