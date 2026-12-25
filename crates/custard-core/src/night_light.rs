//! The night light's schedule, through hyprsunset.
//!
//! hyprsunset reads `~/.config/hypr/hyprsunset.conf`, and nothing else: it
//! has no flag for another file, and its config cannot load one (`source`
//! loads no profiles; tried on 0.4.0). So while the schedule is on, that
//! file is hyprcustard's, marked by its first line, and a file of the user's
//! waits beside it as `hyprsunset.conf.yours` until the schedule is turned
//! off again.
//!
//! A schedule is two profiles: warm from the evening time, and the screen's
//! own colors from the morning time. Before the first time of the day the
//! last profile holds, so a night that runs past midnight needs nothing more
//! (tried on 0.4.0). The day profile says 6500K beside `identity`: an
//! identity profile otherwise reads back as 6000K, which the bar would take
//! for a night light that is on.
//!
//! hyprsunset reads its file only when it starts, so a change starts it
//! again.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::paths;

/// The program.
pub const PROGRAM: &str = "hyprsunset";

/// Its systemd user unit.
pub const UNIT: &str = "hyprsunset.service";

/// The Overview block's id for starting it at login.
pub const PART: &str = "nightlight";

/// The first line of hyprcustard's file.
const MARK: &str = "# Written by hyprcustard";

/// The schedule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NightSettings {
    /// Whether the schedule is on.
    pub schedule: bool,
    /// When the screen turns warm, `HH:MM`.
    pub from: String,
    /// When it goes back to its own colors, `HH:MM`.
    pub to: String,
}

impl Default for NightSettings {
    fn default() -> Self {
        NightSettings { schedule: false, from: "21:00".into(), to: "07:00".into() }
    }
}

/// `HH:MM`, from 00:00 to 23:59, written with two digits each.
pub fn time(text: &str) -> Option<String> {
    let (h, m) = text.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

impl NightSettings {
    /// Times that cannot be read go back to the defaults.
    pub fn sanitized(mut self) -> Self {
        let d = NightSettings::default();
        self.from = time(&self.from).unwrap_or(d.from);
        self.to = time(&self.to).unwrap_or(d.to);
        self
    }
}

/// The file's text for the schedule, warming to `kelvin`.
pub fn render(night: &NightSettings, kelvin: u32) -> String {
    format!(
        "{MARK}'s Displays page: the night light's schedule. Turn the\n\
         # schedule off there to have your own file back, if you had one.\n\
         \n\
         # Warm from the evening.\n\
         profile {{\n    time = {}\n    temperature = {}\n}}\n\
         \n\
         # The screen's own colors from the morning.\n\
         profile {{\n    time = {}\n    temperature = 6500\n    identity = true\n}}\n",
        night.from,
        kelvin.clamp(1000, 6000),
        night.to
    )
}

/// Where hyprsunset's file is, and where the user's waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conf {
    /// The file hyprsunset reads.
    pub main: PathBuf,
    /// Where a file of the user's waits.
    pub aside: PathBuf,
}

impl Conf {
    /// This user's.
    pub fn of() -> Conf {
        Conf::under(&paths::apps_config_home())
    }

    /// [`Conf::of`] under another config home.
    pub fn under(config_home: &std::path::Path) -> Conf {
        let dir = config_home.join("hypr");
        Conf { main: dir.join("hyprsunset.conf"), aside: dir.join("hyprsunset.conf.yours") }
    }

    /// Whether the file is hyprcustard's.
    pub fn ours(&self) -> bool {
        std::fs::read_to_string(&self.main).is_ok_and(|t| t.starts_with(MARK))
    }

    /// Whether the user has a file of their own there.
    pub fn theirs(&self) -> bool {
        self.main.exists() && !self.ours()
    }

    /// Write the schedule, setting a file of the user's aside first.
    /// Returns where theirs went, the first time.
    pub fn set_up(&self, text: &str) -> Result<Option<PathBuf>> {
        if cfg!(test) {
            assert!(
                self.main.starts_with(std::env::temp_dir()),
                "a test would write {:?}",
                self.main
            );
        }
        let mut moved = None;
        if self.theirs() {
            if self.aside.symlink_metadata().is_ok() {
                return Err(Error::other(format!(
                    "{} is there already, from an earlier time yours was set aside. Move or \
                     rename it, so nothing of yours is written over, and try again",
                    paths::contract(&self.aside)
                )));
            }
            std::fs::rename(&self.main, &self.aside).map_err(|e| Error::io(&self.main, e))?;
            moved = Some(self.aside.clone());
        }
        if let Some(dir) = self.main.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        if let Err(e) = paths::write_atomic(&self.main, text) {
            if moved.is_some() {
                let _ = std::fs::rename(&self.aside, &self.main);
            }
            return Err(e);
        }
        Ok(moved)
    }

    /// Take hyprcustard's file out, and put the user's back if there was
    /// one. Returns whether theirs came back.
    pub fn take_out(&self) -> Result<bool> {
        if !self.ours() {
            return Ok(false);
        }
        if self.aside.symlink_metadata().is_ok() {
            std::fs::rename(&self.aside, &self.main).map_err(|e| Error::io(&self.aside, e))?;
            return Ok(true);
        }
        std::fs::remove_file(&self.main).map_err(|e| Error::io(&self.main, e))?;
        Ok(false)
    }
}

/// Whether hyprsunset is installed.
pub fn installed() -> bool {
    !cfg!(test) && paths::which(PROGRAM).is_some()
}

fn pids() -> Vec<u32> {
    use crate::colors::wallpaper;
    wallpaper::session_processes(true)
        .into_iter()
        .filter(|(pid, argv)| wallpaper::program(argv) == PROGRAM && crate::procs::alive(*pid))
        .map(|(pid, _)| pid)
        .collect()
}

/// Whether hyprsunset runs in this session.
pub fn running() -> bool {
    !cfg!(test) && !pids().is_empty()
}

/// Whether systemd runs it.
fn by_systemd() -> bool {
    !cfg!(test)
        && Command::new("systemctl")
            .args(["--user", "is-active", "--quiet", UNIT])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
}

fn stop() {
    if by_systemd() {
        let _ = Command::new("systemctl").args(["--user", "stop", UNIT]).status();
    }
    for signal in ["-TERM", "-KILL"] {
        let left: Vec<String> = pids().iter().map(u32::to_string).collect();
        if left.is_empty() {
            return;
        }
        // It asserts on TERM; that is harmless, and it is gone.
        let _ = Command::new("kill")
            .arg(signal)
            .args(&left)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let until = Instant::now() + Duration::from_secs(2);
        while !pids().is_empty() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}

fn restart() {
    if by_systemd() {
        let _ = Command::new("systemctl").args(["--user", "restart", UNIT]).status();
        return;
    }
    stop();
    // Started by Hyprland, as at login, so closing the app leaves it.
    let _ = crate::look::eval(&format!(
        "hl.exec_cmd({})",
        crate::model::lua_quote(&crate::uwsm::now(PROGRAM))
    ));
}

/// What to do with hyprsunset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    /// Start it, again if it is running, so it reads its file.
    Restart,
    /// Stop it, so the screen has its own colors.
    Stop,
}

/// Do it on a thread, since stopping waits. Of several asked for at once,
/// the last counts.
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
            match what {
                Run::Restart => restart(),
                Run::Stop => stop(),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_read_loosely_and_written_strictly() {
        assert_eq!(time("7:5").as_deref(), Some("07:05"));
        assert_eq!(time(" 21:00 ").as_deref(), Some("21:00"));
        for bad in ["24:00", "12:60", "noon", "12", ""] {
            assert_eq!(time(bad), None, "{bad}");
        }
        let odd = NightSettings { schedule: true, from: "25:00".into(), to: "6:30".into() };
        let s = odd.sanitized();
        assert_eq!((s.from.as_str(), s.to.as_str()), ("21:00", "06:30"));
    }

    #[test]
    fn the_file_is_warm_at_night_and_reads_as_off_by_day() {
        let text = render(&NightSettings::default(), 9000);
        assert!(text.starts_with(MARK));
        assert!(text.contains("time = 21:00\n    temperature = 6000\n"), "{text}");
        assert!(text.contains("time = 07:00\n    temperature = 6500\n    identity = true\n"));
    }

    #[test]
    fn a_file_of_theirs_waits_and_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        let c = Conf::under(dir.path());
        assert!(!c.ours() && !c.theirs());
        // None before: none after.
        assert_eq!(c.set_up(&render(&NightSettings::default(), 4000)).unwrap(), None);
        assert!(c.ours());
        assert!(!c.take_out().unwrap());
        assert!(!c.main.exists());

        let mine = "profile {\n    temperature = 5000\n}\n";
        std::fs::write(&c.main, mine).unwrap();
        assert!(c.theirs());
        assert_eq!(c.set_up("# Written by hyprcustard\n").unwrap(), Some(c.aside.clone()));
        // Written again, theirs is not touched.
        assert_eq!(c.set_up("# Written by hyprcustard, again\n").unwrap(), None);
        assert_eq!(std::fs::read_to_string(&c.aside).unwrap(), mine);
        assert!(c.take_out().unwrap());
        assert_eq!(std::fs::read_to_string(&c.main).unwrap(), mine);
        assert!(!c.aside.exists());
        // Theirs is never taken out.
        assert!(!c.take_out().unwrap());
        assert!(c.main.exists());

        // One set aside before is never written over.
        std::fs::write(&c.aside, "old\n").unwrap();
        assert!(c.set_up("# Written by hyprcustard\n").is_err());
        assert_eq!(std::fs::read_to_string(&c.main).unwrap(), mine);
    }
}
