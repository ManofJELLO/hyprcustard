//! The Lock and idle page's half of the session: hyprlock and hypridle on
//! the app's configs.
//!
//! Neither is needed, and nothing is set up until the user asks. From then
//! on the app's two files are written again whenever what they come from
//! changes: the look, the wallpaper, a choice on the page.

use serde_json::{json, Value};

use super::Session;
use crate::error::{Error, Result};
use crate::hypr_conf::{Left, Owner};
use crate::look::LookValue;
use crate::{block, desktop, idle, lock, paths};

/// What the page shows that is read from the machine, after every command.
#[derive(Debug, Clone, Default)]
pub(super) struct Away {
    lock: Owner,
    idle: Owner,
    /// A config of the user's is waiting under another name.
    lock_aside: bool,
    idle_aside: bool,
    hyprlock: bool,
    hypridle: bool,
    running: bool,
    fingerprints: bool,
    machine: idle::Machine,
    /// The still every screen has behind the lock screen, and its time.
    picture: Option<(String, i64)>,
}

impl Away {
    pub(super) fn read(bar: &crate::bar::BarSettings) -> Away {
        let (l, i) = (lock::conf(), idle::conf());
        Away {
            lock: l.owner(),
            idle: i.owner(),
            lock_aside: l.aside().exists(),
            idle_aside: i.aside().exists(),
            hyprlock: cfg!(test) || paths::which("hyprlock").is_some(),
            hypridle: cfg!(test) || paths::which("hypridle").is_some(),
            running: idle::running(),
            fingerprints: idle::fingerprints(),
            machine: idle::Machine::read(bar),
            picture: lock::picture(),
        }
    }
}

/// `now` with the keys in `payload` changed.
fn merged<T>(now: &T, payload: &Value) -> Result<T>
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    let mut v = serde_json::to_value(now)?;
    let (Some(to), Some(from)) = (v.as_object_mut(), payload.as_object()) else {
        return Err(Error::other("the choices are not an object"));
    };
    for (k, new) in from {
        if !to.contains_key(k) {
            return Err(Error::other(format!("there is no setting `{k}`")));
        }
        to.insert(k.clone(), new.clone());
    }
    Ok(serde_json::from_value(v)?)
}

impl Session {
    pub(super) fn away_command(&mut self, name: &str, payload: &Value) -> Result<Option<String>> {
        match name {
            "lock.set" => {
                let next = merged(&self.settings.lock, payload)?.sanitized();
                let before = std::mem::replace(&mut self.settings.lock, next);
                if let Err(e) = self.settings.save() {
                    self.settings.lock = before;
                    return Err(e);
                }
                self.restyle_lock()?;
                if before.background != self.settings.lock.background {
                    self.lock_pictures_later();
                }
                Ok(None)
            }
            "lock.setUp" => {
                if paths::which("hyprlock").is_none() && !cfg!(test) {
                    return Err(Error::other("hyprlock is not installed"));
                }
                let text =
                    lock::render(&self.app_look(), &self.settings.lock, &lock::Facts::read());
                let aside = lock::conf().set_up(&text)?;
                self.lock_pictures_later();
                self.rescan_desktop();
                Ok(Some(match aside {
                    Some(p) => format!(
                        "hyprlock has hyprcustard's look now. Your own config waits in {}",
                        paths::contract(&p)
                    ),
                    None => "The lock screen is set up. Try it to see it".into(),
                }))
            }
            "lock.takeOut" => {
                let left = lock::conf().take_out(self.settings.backups_to_keep)?;
                self.rescan_desktop();
                Ok(Some(
                    match left {
                        Left::Nothing => {
                            "The lock screen is taken out. hyprlock has no config now, so nothing \
                         locks the screen"
                        }
                        Left::Theirs => "hyprlock is back on your own config",
                        Left::Added => {
                            "hyprcustard's part is out of hyprlock.conf; what you added stays"
                        }
                    }
                    .into(),
                ))
            }
            "lock.tryIt" => {
                if lock::conf().owner() == Owner::None {
                    return Err(Error::other("set the lock screen up first"));
                }
                if !self.live.running {
                    return Err(Error::other("Hyprland is not running, so nothing can be locked"));
                }
                // Started by Hyprland, so it stays if the app goes.
                if !cfg!(test) {
                    crate::look::eval(&format!(
                        "hl.exec_cmd(\"pidof hyprlock || hyprlock --grace {}\")",
                        TRY_SECONDS
                    ))?;
                }
                Ok(None)
            }
            "idle.set" => {
                let next = merged(&self.settings.idle, payload)?.sanitized();
                let before = std::mem::replace(&mut self.settings.idle, next);
                if let Err(e) = self.settings.save() {
                    self.settings.idle = before;
                    return Err(e);
                }
                idle::refresh(&self.settings.idle, &idle::Machine::read(&self.settings.bar))?;
                Ok(None)
            }
            "idle.setUp" => self.set_up_idle().map(Some),
            "idle.takeOut" => {
                let left = idle::conf().take_out(self.settings.backups_to_keep)?;
                let path = self.settings.resolved_config_path();
                if path.exists() {
                    let text = paths::read_to_string(&path)?;
                    let next = desktop::set_started(&text, "idle", &[])?;
                    self.write_config_text(&path, &text, &next)?;
                }
                // With a config of their own back, a running one reads that.
                let theirs = left != Left::Nothing && self.desk.away.running;
                idle::run_later(if theirs { idle::Run::Restart } else { idle::Run::Stop });
                self.desk.away.running = theirs;
                self.rescan_desktop();
                Ok(Some(match left {
                    Left::Nothing => "Nothing happens any more while you are away".into(),
                    _ => "hypridle is back on your own config".into(),
                }))
            }
            other => Err(Error::other(format!("unknown command `{other}`"))),
        }
    }

    /// Write hypridle's config, have it start at login unless something
    /// does already, and start it.
    fn set_up_idle(&mut self) -> Result<String> {
        if paths::which("hypridle").is_none() && !cfg!(test) {
            return Err(Error::other("hypridle is not installed"));
        }
        let path = self.settings.resolved_config_path();
        let starts = {
            let tree = crate::config_tree::read(&path);
            let lines = tree.gather(desktop::lines, |l, f| l.file = f.to_string());
            let scan = self.desk.desktop_scan.get_or_insert_with(desktop::Scan::read);
            desktop::starts(scan, &lines, "hypridle")
        };
        // Read and worked out before anything is written, so a config that
        // cannot be edited changes nothing.
        let edit = if starts {
            None
        } else {
            let text = paths::read_to_string(&path)?;
            block::split_with(&text, &desktop::MARKERS)?;
            let next = desktop::set_started(&text, "idle", &["hypridle".to_string()])?;
            Some((text, next))
        };
        let machine = idle::Machine::read(&self.settings.bar);
        let aside = idle::conf().set_up(&idle::render(&self.settings.idle, &machine))?;
        if let Some((text, next)) = edit {
            self.write_config_text(&path, &text, &next)?;
        }
        idle::run_later(idle::Run::Restart);
        self.rescan_desktop();
        let mut msg = if starts {
            "hypridle uses these times now".to_string()
        } else {
            format!(
                "hypridle uses these times now, and starts at login from a block at the end of {}",
                paths::contract(&path)
            )
        };
        if let Some(p) = aside {
            msg.push_str(&format!(". Your own config waits in {}", paths::contract(&p)));
        }
        Ok(msg)
    }

    /// Write the lock screen's config again in the look as it is now, when
    /// hyprlock uses it.
    pub(super) fn restyle_lock(&self) -> Result<()> {
        lock::refresh(&self.app_look(), &self.settings.lock, &self.settings.colors.monitor, false)
    }

    /// [`Session::restyle_lock`] with the wallpaper's stills, on a thread.
    pub(super) fn lock_pictures_later(&self) {
        lock::refresh_later(
            self.app_look(),
            self.settings.lock.clone(),
            self.settings.colors.monitor.clone(),
        );
    }

    /// The screen whose wallpaper the others fall back to, for a thread that
    /// makes the page's picture.
    pub fn lock_monitor(&self) -> String {
        self.settings.colors.monitor.clone()
    }

    pub(super) fn away_view(&self) -> Value {
        let a = &self.desk.away;
        let layouts = matches!(
            self.live.look.get("input.kb_layout"),
            Some(LookValue::Text(t)) if t.contains(',')
        );
        json!({
            "lock": {
                "owner": a.lock,
                "path": paths::contract(&lock::conf().main),
                "aside": a.lock_aside,
                "installed": a.hyprlock,
                "fingerprints": a.fingerprints,
                "picture": a.picture.as_ref().map(|(p, _)| p),
                "pictureStamp": a.picture.as_ref().map(|(_, t)| t),
                "user": std::env::var("USER").unwrap_or_default(),
                "trySeconds": TRY_SECONDS,
                "settings": self.settings.lock,
                "sketch": lock::sketch(&self.look_shown(), &self.settings.lock, layouts),
            },
            "idle": {
                "owner": a.idle,
                "path": paths::contract(&idle::conf().main),
                "aside": a.idle_aside,
                "installed": a.hypridle,
                "running": a.running,
                "machine": a.machine,
                "minutes": idle::MINUTES,
                "settings": self.settings.idle,
            },
        })
    }
}

/// How long "Try it" lets the pointer or a key unlock, in seconds.
const TRY_SECONDS: u32 = 15;

#[cfg(test)]
mod tests {
    use super::super::tests::rule_session;
    use super::*;

    const MINE: &str = "hl.exec_cmd(\"waybar\")\n";

    fn read(p: &std::path::Path) -> String {
        std::fs::read_to_string(p).unwrap_or_default()
    }

    #[test]
    fn the_lock_screen_is_written_only_once_asked_for() {
        let (_dir, cfg, mut s) = rule_session(MINE);
        let conf = lock::conf();
        s.command("lock.set", &json!({ "clock": false })).unwrap();
        assert!(!conf.ours.exists() && !conf.main.exists());
        assert!(s.command("lock.tryIt", &json!({})).is_err());

        s.command("lock.setUp", &json!({})).unwrap();
        assert_eq!(s.state()["away"]["lock"]["owner"], "ours");
        assert!(!read(&conf.ours).contains("%-I:%M"), "the clock is off");
        // A choice, and a style, reach it at once.
        s.command("lock.set", &json!({ "clock": true })).unwrap();
        assert!(read(&conf.ours).contains("%-I:%M"));
        s.command("style.set", &json!({ "style": "neubrutalism" })).unwrap();
        assert!(read(&conf.ours).contains("in the neubrutalism style"), "{}", read(&conf.ours));
        assert!(s.command("lock.set", &json!({ "clocks": true })).is_err());

        s.command("lock.takeOut", &json!({})).unwrap();
        assert_eq!(s.state()["away"]["lock"]["owner"], "none");
        assert_eq!(read(&cfg), MINE, "the Hyprland config is not part of it");
    }

    #[test]
    fn idle_starts_at_login_and_stops_when_taken_out() {
        let (_dir, cfg, mut s) = rule_session(MINE);
        s.command("idle.setUp", &json!({})).unwrap();
        assert!(read(&cfg).contains("hl.exec_cmd(app(\"hypridle\")) -- idle"), "{}", read(&cfg));
        let conf = idle::conf();
        assert!(read(&conf.ours).contains("timeout = 720"));
        s.command("idle.set", &json!({ "screen": 20 })).unwrap();
        assert!(read(&conf.ours).contains("timeout = 1200"));
        s.command("idle.takeOut", &json!({})).unwrap();
        assert_eq!(read(&cfg), MINE);
        assert!(!conf.main.exists());
    }

    #[test]
    fn a_hypridle_they_start_already_is_not_started_twice() {
        let mine = "hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"hypridle\")\nend)\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        let conf = idle::conf();
        std::fs::create_dir_all(conf.main.parent().unwrap()).unwrap();
        std::fs::write(&conf.main, "listener {\n}\n").unwrap();
        let msg = s.command("idle.setUp", &json!({})).unwrap().unwrap();
        assert!(msg.contains("hypridle.conf.yours"), "{msg}");
        assert_eq!(read(&cfg), mine);
        s.command("idle.takeOut", &json!({})).unwrap();
        assert_eq!(read(&conf.main), "listener {\n}\n");
        assert_eq!(read(&cfg), mine);
    }

    #[test]
    fn taking_the_app_out_takes_both_out() {
        let _lock = crate::colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (_dir, cfg, mut s) = rule_session(MINE);
        let conf = lock::conf();
        std::fs::create_dir_all(conf.main.parent().unwrap()).unwrap();
        std::fs::write(&conf.main, "background {\n}\n").unwrap();
        s.command("lock.setUp", &json!({})).unwrap();
        s.command("idle.setUp", &json!({})).unwrap();
        s.command("app.removePlan", &json!({})).unwrap();
        let plan = s.state()["removal"]["files"].to_string();
        assert!(plan.contains("hyprlock.conf") && plan.contains("hypridle.conf"), "{plan}");
        s.command("app.removeAll", &json!({})).unwrap();
        assert_eq!(read(&conf.main), "background {\n}\n");
        assert!(!idle::conf().main.exists());
        assert_eq!(read(&cfg), MINE);
    }
}
