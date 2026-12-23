//! The Sound page's half of the session: the default speakers and
//! microphone, each device's profile, and the night light's schedule on the
//! Displays page.
//!
//! PipeWire is asked when the page shows and after a change; a choice is
//! made at once.

use serde_json::{json, Value};

use super::Session;
use crate::error::{Error, Result};
use crate::night_light::{self as night, Conf, NightSettings, Run};
use crate::{bar, block, desktop, paths, sound};

impl Session {
    pub(super) fn sound_command(&mut self, name: &str, payload: &Value) -> Result<Option<String>> {
        let number = |key: &str| payload.get(key).and_then(Value::as_u64);
        match name {
            "sound.refresh" => {
                self.desk.sound = Some(sound::Scan::read());
                Ok(None)
            }
            "sound.default" => {
                let id = number("id").ok_or_else(|| Error::other("sound.default needs an id"))?;
                let output = payload.get("output").and_then(Value::as_bool).unwrap_or(true);
                let scan = self.desk.sound.take().unwrap_or_else(sound::Scan::read);
                let result = sound::set_default(&scan, id, output);
                self.finish_sound(scan, result)
            }
            "sound.profile" => {
                let id = number("id").ok_or_else(|| Error::other("sound.profile needs an id"))?;
                let index =
                    number("index").ok_or_else(|| Error::other("sound.profile needs an index"))?;
                let scan = self.desk.sound.take().unwrap_or_else(sound::Scan::read);
                let result = sound::set_profile(&scan, id, index);
                self.finish_sound(scan, result)
            }
            other => Err(Error::other(format!("unknown command `{other}`"))),
        }
    }

    fn finish_sound(
        &mut self,
        before: sound::Scan,
        result: Result<(String, sound::Scan)>,
    ) -> Result<Option<String>> {
        match result {
            Ok((said, now)) => {
                self.desk.sound = Some(now);
                Ok(Some(said))
            }
            Err(e) => {
                self.desk.sound = Some(before);
                Err(e)
            }
        }
    }

    pub(super) fn sound_view(&self) -> Value {
        match &self.desk.sound {
            Some(scan) => {
                let mut v = sound::view(scan);
                v["scanned"] = json!(true);
                v
            }
            None => json!({ "scanned": false }),
        }
    }

    // -----------------------------------------------------------------------
    // The night light
    // -----------------------------------------------------------------------

    pub(super) fn night_command(&mut self, payload: &Value) -> Result<Option<String>> {
        let text = |key: &str| payload.get(key).and_then(Value::as_str);
        let mut next = self.settings.night.clone();
        if let Some(on) = payload.get("schedule").and_then(Value::as_bool) {
            next.schedule = on;
        }
        for (key, slot) in [("from", &mut next.from), ("to", &mut next.to)] {
            if let Some(t) = text(key) {
                *slot = night::time(t).ok_or_else(|| Error::other(format!("{t} is not a time")))?;
            }
        }
        if next.schedule && next.from == next.to {
            return Err(Error::other("the night light would start and stop at the same time"));
        }
        let mut kelvin = self.settings.bar.night_light_temperature;
        if let Some(k) = payload.get("temperature").and_then(Value::as_u64) {
            kelvin = (k as u32).clamp(1000, 6000);
        }
        if next.schedule && !night::installed() && !cfg!(test) {
            return Err(Error::other("hyprsunset is not installed"));
        }
        let was = self.settings.night.schedule;
        let said = if next.schedule {
            self.night_on(&next, kelvin, was)?
        } else if was {
            self.night_off()?
        } else {
            None
        };
        let warmth = kelvin != self.settings.bar.night_light_temperature;
        self.settings.night = next;
        self.settings.bar.night_light_temperature = kelvin;
        self.settings.save()?;
        if warmth {
            // The bar's night light warms the screen as much.
            let home = paths::apps_config_home();
            if bar::installed(&home) {
                bar::write_settings(&home, &self.bar_drawn(), &self.bar_machine())?;
            }
        }
        Ok(said)
    }

    /// Write the schedule, have hyprsunset start at login unless something
    /// does already, and start it again so it reads the file.
    fn night_on(&mut self, n: &NightSettings, kelvin: u32, was: bool) -> Result<Option<String>> {
        let path = self.settings.resolved_config_path();
        let tree = crate::config_tree::read(&path);
        let lines = tree.gather(desktop::lines, |l, f| l.file = f.to_string());
        let starts = {
            let scan = self.desk.desktop_scan.get_or_insert_with(desktop::Scan::read);
            desktop::starts(scan, &lines, night::PROGRAM)
        };
        // Worked out before anything is written, so a config that cannot be
        // edited changes nothing.
        let edit = if starts {
            None
        } else {
            let text = if path.exists() { paths::read_to_string(&path)? } else { String::new() };
            block::split_with(&text, &desktop::MARKERS)?;
            let next = desktop::set_started(&text, night::PART, &[night::PROGRAM.to_string()])?;
            (next != text).then_some((text, next))
        };
        if edit.is_some() {
            crate::setup::require(&path)?;
        }
        let conf = Conf::of();
        let aside = conf.set_up(&night::render(n, kelvin))?;
        if let Some((text, next)) = edit {
            if let Err(e) = self.write_config_text(&path, &text, &next) {
                // As it was: the user's own file back, when there was one.
                if !was {
                    conf.take_out()?;
                }
                return Err(e);
            }
        }
        night::run_later(Run::Restart);
        self.rescan_desktop();
        if was {
            return Ok(None);
        }
        let mut msg = format!("The screen warms at {} and clears at {}", n.from, n.to);
        if let Some(aside) = aside {
            msg.push_str(&format!(
                "; your own hyprsunset.conf waits as {} until you turn this off",
                paths::contract(&aside)
            ));
        }
        Ok(Some(msg))
    }

    /// Put the user's file back, if there was one, and stop starting
    /// hyprsunset from the block.
    fn night_off(&mut self) -> Result<Option<String>> {
        // The config's edit is worked out first, so one that cannot be
        // made leaves the file and the schedule as they are.
        let path = self.settings.resolved_config_path();
        let edit = if path.exists() {
            let text = paths::read_to_string(&path)?;
            let next = desktop::set_started(&text, night::PART, &[])?;
            if next != text {
                crate::setup::require(&path)?;
            }
            Some((text, next))
        } else {
            None
        };
        let back = Conf::of().take_out()?;
        if let Some((text, next)) = edit {
            self.write_config_text(&path, &text, &next)?;
        }
        if night::running() {
            night::run_later(if back { Run::Restart } else { Run::Stop });
        }
        self.rescan_desktop();
        Ok(Some(if back {
            "The schedule is off, and your own hyprsunset.conf is back".into()
        } else {
            "The schedule is off".to_string()
        }))
    }

    pub(super) fn night_view(&self) -> Value {
        let n = &self.settings.night;
        let conf = Conf::of();
        let path = self.settings.resolved_config_path();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        json!({
            "schedule": n.schedule,
            "from": n.from,
            "to": n.to,
            "temperature": self.settings.bar.night_light_temperature,
            "installed": cfg!(test) || night::installed(),
            "theirs": !n.schedule && conf.theirs(),
            "waiting": conf.aside.exists().then(|| paths::contract(&conf.aside)),
            "fromBlock": !desktop::started_by(&text, night::PART).is_empty(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::rule_session;
    use super::*;

    #[test]
    fn the_schedule_writes_hyprsunsets_file_and_a_start_and_takes_both_out() {
        let mine = "hl.config({ general = { gaps_in = 4 } })\n";
        let (_dir, path, mut s) = rule_session(mine);
        assert!(s.command("night.set", &json!({ "from": "25:00" })).is_err());
        let msg = s
            .command(
                "night.set",
                &json!({ "schedule": true, "from": "20:30", "temperature": 3500 }),
            )
            .unwrap()
            .unwrap();
        assert!(msg.contains("20:30"), "{msg}");
        let conf = Conf::of();
        let file = std::fs::read_to_string(&conf.main).unwrap();
        assert!(file.contains("time = 20:30\n    temperature = 3500"), "{file}");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with(mine) && text.contains("hl.exec_cmd(app(\"hyprsunset\"))"),
            "{text}"
        );
        assert_eq!(s.settings.bar.night_light_temperature, 3500);
        assert_eq!(s.state()["sound"]["night"]["fromBlock"], true);
        assert!(s.command("night.set", &json!({ "to": "20:30" })).is_err(), "same time");

        s.command("night.set", &json!({ "schedule": false })).unwrap();
        assert!(!conf.main.exists());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), mine);
        assert_eq!(s.state()["sound"]["night"]["schedule"], false);
    }

    #[test]
    fn a_config_that_cannot_be_written_leaves_hyprsunsets_file_as_it_was() {
        let (_dir, path, mut s) = rule_session("x = 1\n");
        let conf = Conf::of();
        std::fs::create_dir_all(conf.main.parent().unwrap()).unwrap();
        std::fs::write(&conf.main, "profile {\n    temperature = 5000\n}\n").unwrap();
        // Broken markers: the block cannot be written.
        std::fs::write(&path, format!("{}\nx = 1\n", desktop::MARKERS.begin)).unwrap();
        assert!(s.command("night.set", &json!({ "schedule": true })).is_err());
        assert!(std::fs::read_to_string(&conf.main).unwrap().contains("5000"));
        assert!(!conf.aside.exists());
        assert!(!s.settings.night.schedule);
        // No config at all: refused before the user's file is moved.
        std::fs::remove_file(&path).unwrap();
        assert!(s.command("night.set", &json!({ "schedule": true })).is_err());
        assert!(std::fs::read_to_string(&conf.main).unwrap().contains("5000"));
        assert!(!conf.aside.exists());

        // On, then a config that breaks: turning it off changes nothing,
        // and works once the config is mended.
        std::fs::write(&path, "x = 1\n").unwrap();
        s.command("night.set", &json!({ "schedule": true })).unwrap();
        assert!(conf.ours() && conf.aside.exists());
        let good = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{}\n{}", desktop::MARKERS.begin, good)).unwrap();
        assert!(s.command("night.set", &json!({ "schedule": false })).is_err());
        assert!(conf.ours() && conf.aside.exists() && s.settings.night.schedule);
        std::fs::write(&path, good).unwrap();
        s.command("night.set", &json!({ "schedule": false })).unwrap();
        assert!(std::fs::read_to_string(&conf.main).unwrap().contains("5000"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "x = 1\n");
    }

    #[test]
    fn the_sound_page_reads_nothing_until_asked() {
        let (_dir, _path, mut s) = rule_session("");
        assert_eq!(s.state()["sound"]["scanned"], false);
        s.command("sound.refresh", &json!({})).unwrap();
        assert_eq!(s.state()["sound"]["scanned"], true);
        assert_eq!(s.state()["sound"]["found"], false);
        assert!(s.command("sound.default", &json!({ "id": 3 })).is_err());
        assert!(s.command("sound.profile", &json!({ "id": 3, "index": 1 })).is_err());
    }
}
