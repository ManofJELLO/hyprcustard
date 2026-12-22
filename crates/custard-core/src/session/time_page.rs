//! The Date and time page's half of the session.
//!
//! timedated is asked when the page shows and after a change. A change asks
//! for a password through the polkit agent, so the bridge runs it on a
//! thread: [`Session::time_change`] checks it, [`crate::datetime::apply`]
//! makes it there, and [`Session::time_done`] reads timedated again.

use serde_json::{json, Value};

use super::Session;
use crate::datetime::{self, Change, Scan};
use crate::error::{Error, Result};

impl Session {
    pub(super) fn time_command(&mut self, name: &str, payload: &Value) -> Result<Option<String>> {
        match name {
            "time.refresh" => {
                self.desk.time = Some(Scan::read());
                Ok(None)
            }
            "time.clock24" => {
                let on = payload
                    .get("on")
                    .and_then(Value::as_bool)
                    .ok_or_else(|| Error::other("time.clock24 needs on"))?;
                let format = datetime::with_24(&self.settings.bar.clock_format, on);
                if format != self.settings.bar.clock_format {
                    self.command("bar.set", &json!({ "clock_format": format }))?;
                }
                if self.settings.lock.clock_24 != on {
                    self.command("lock.set", &json!({ "clock_24": on }))?;
                }
                Ok(None)
            }
            other => Err(Error::other(format!("unknown command `{other}`"))),
        }
    }

    /// The change a `timeSet` payload asks for, checked against what
    /// timedated said.
    pub fn time_change(&mut self, payload: &Value) -> Result<Change> {
        let scan = self.desk.time.get_or_insert_with(Scan::read);
        if !scan.found {
            return Err(Error::other("timedatectl did not answer (it comes with systemd)"));
        }
        if self.desk.time_busy {
            return Err(Error::other("a change is still waiting for your password"));
        }
        let change = Change::from_payload(payload, scan)?;
        self.desk.time_busy = true;
        Ok(change)
    }

    /// After a change, ran on a thread: read timedated again.
    pub fn time_done(&mut self, outcome: Result<String>) -> Result<Option<String>> {
        self.desk.time = Some(Scan::read());
        self.desk.time_busy = false;
        outcome.map(Some)
    }

    pub(super) fn time_view(&self) -> Value {
        let mut v = match &self.desk.time {
            Some(scan) => {
                let mut v = datetime::view(scan);
                v["scanned"] = json!(true);
                v
            }
            None => json!({ "scanned": false }),
        };
        v["busy"] = json!(self.desk.time_busy);
        v["clock24"] = json!(datetime::is_24(&self.settings.bar.clock_format));
        v["clockFormat"] = json!(self.settings.bar.clock_format);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::rule_session;
    use serde_json::json;

    #[test]
    fn the_24_hour_switch_turns_the_bars_clock_and_the_lock_screens() {
        let (_dir, _cfg, mut s) = rule_session("");
        assert!(!s.settings.lock.clock_24);
        s.command("time.clock24", &json!({ "on": true })).unwrap();
        assert_eq!(s.settings.bar.clock_format, "ddd MM/dd  HH:mm");
        assert!(s.settings.lock.clock_24);
        assert_eq!(s.time_view()["clock24"], true);
        s.command("time.clock24", &json!({ "on": false })).unwrap();
        assert_eq!(s.settings.bar.clock_format, "ddd MM/dd  h:mm AP");
        assert!(!s.settings.lock.clock_24);
    }
}
