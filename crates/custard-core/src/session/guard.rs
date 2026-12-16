//! "Keep these settings?": a change that could leave someone unable to undo
//! it themselves — buttons swapped, a keyboard layout they cannot type in, a
//! cursor that vanished — is put back on its own unless they say to keep it.
//!
//! Two things put it back. The page counts down and asks the session to
//! revert, which restores what the app holds as well. And a small process,
//! started apart from the app, does it on the desktop a little later: if the
//! app has hung, crashed, or is closed, the change still does not stay. Keep
//! stops both.

use std::collections::BTreeMap;
use std::process::{Child, Command, Stdio};

use serde_json::{json, Value};

use super::Session;
use crate::error::Result;
use crate::look::{self, LookValue};

/// How long the page gives, in seconds.
pub const SECONDS: u64 = 15;

/// The process waits this much longer, so the page, when it is there to
/// answer, is the one that puts things back.
const WATCHDOG_SECONDS: u64 = SECONDS + 3;

/// A change waiting to be kept.
#[derive(Debug)]
pub(crate) struct Guard {
    /// Counts up with every change it covers, so the page restarts its
    /// countdown.
    id: u64,
    /// What each option was on the desktop before the first change.
    live_before: BTreeMap<String, LookValue>,
    /// And whether the look block set it, and to what.
    set_before: BTreeMap<String, Option<LookValue>>,
    /// The process that puts it back if the app does not.
    watchdog: Option<Child>,
}

impl Guard {
    /// Stop the process: kept, put back by the app, or replaced. Never on
    /// its own when the app closes, so the guard has no `Drop` that would.
    fn stop(&mut self) {
        if let Some(mut c) = self.watchdog.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// The guarded options as they stand on the desktop and in the block.
pub(crate) struct Snapshot {
    live: BTreeMap<String, LookValue>,
    set: BTreeMap<String, Option<LookValue>>,
}

impl Session {
    /// Before a command that may change a guarded option.
    pub(super) fn guard_snapshot(&self) -> Snapshot {
        let keys = look::OPTIONS.iter().filter(|o| look::guarded(o.key)).map(|o| o.key);
        Snapshot {
            live: keys
                .clone()
                .filter_map(|k| self.live.look.get(k).map(|v| (k.to_string(), v.clone())))
                .collect(),
            set: keys.map(|k| (k.to_string(), self.look.values.get(k).cloned())).collect(),
        }
    }

    /// After it: start, extend or end the wait for the user's say-so.
    pub(super) fn guard_after(&mut self, before: Snapshot) {
        let changed: Vec<&String> = before
            .live
            .iter()
            .filter(|(k, v)| !self.live.look.get(*k).is_some_and(|now| now.same_as(v)))
            .map(|(k, _)| k)
            .collect();
        if changed.is_empty() {
            return;
        }
        let (id, mut live_before, mut set_before) = match self.guard.take() {
            Some(mut g) => {
                g.stop();
                (g.id + 1, std::mem::take(&mut g.live_before), std::mem::take(&mut g.set_before))
            }
            None => (self.guard_ids + 1, BTreeMap::new(), BTreeMap::new()),
        };
        self.guard_ids = id;
        // The first value each had is the one to go back to.
        for k in changed {
            live_before.entry(k.clone()).or_insert_with(|| before.live[k].clone());
            set_before.entry(k.clone()).or_insert_with(|| before.set.get(k).cloned().flatten());
        }
        // One changed back by hand needs no keeping.
        live_before.retain(|k, v| !self.live.look.get(k).is_some_and(|now| now.same_as(v)));
        set_before.retain(|k, _| live_before.contains_key(k));
        if live_before.is_empty() {
            return;
        }
        let watchdog = spawn_watchdog(&live_before);
        self.guard = Some(Guard { id, live_before, set_before, watchdog });
    }

    /// Keep the change: it was there to be kept.
    pub(super) fn guard_keep(&mut self) {
        if let Some(mut g) = self.guard.take() {
            g.stop();
        }
    }

    /// Put it back, on the desktop and in the block. `id` is the countdown
    /// that ran out; a newer change has a countdown of its own.
    pub(super) fn guard_revert(&mut self, id: Option<u64>) -> Result<Option<String>> {
        let Some(mut g) = self.guard.take() else { return Ok(None) };
        if id.is_some_and(|id| id != g.id) {
            self.guard = Some(g);
            return Ok(None);
        }
        for (k, v) in &g.set_before {
            match v {
                Some(v) => self.look.values.insert(k.clone(), v.clone()),
                None => self.look.values.remove(k),
            };
        }
        let labels = labels(&g);
        let done = if self.live.running { self.resync_look() } else { Ok(()) };
        match done {
            Ok(()) => {
                g.stop();
                Ok(Some(format!("Put back {}", labels.join(", "))))
            }
            Err(e) => {
                // The process is the change's last way back: let it run.
                // Dropping its handle does not stop it.
                g.watchdog.take();
                Err(crate::error::Error::other(format!(
                    "Could not put back {} ({e}); it goes back by itself in a few seconds",
                    labels.join(", ")
                )))
            }
        }
    }

    /// The page's view of it: `null`, or what it is waiting on.
    pub(super) fn guard_view(&self) -> Value {
        match &self.guard {
            None => Value::Null,
            Some(g) => json!({
                "id": g.id,
                "seconds": SECONDS,
                "labels": labels(g),
                // A keyboard change is tried by typing: the dialog has a
                // field for it, since it covers the page's.
                "keyboard": g.live_before.keys().any(|k| k.starts_with("input.kb_") || k.starts_with("input.repeat_")),
            }),
        }
    }
}

fn labels(g: &Guard) -> Vec<String> {
    g.live_before
        .keys()
        .map(|k| look::find(k).map_or(k.clone(), |o| o.label.to_lowercase()))
        .collect()
}

/// The Lua putting `before` back, or `None` when one of them is a value
/// Hyprland reports but takes no name for (see [`look::writable`]), which
/// only a reload of the config gives back.
fn revert_lua(before: &BTreeMap<String, LookValue>) -> Option<String> {
    if before.iter().any(|(k, v)| !look::writable(k, v)) {
        return None;
    }
    let pairs: Vec<(&str, &LookValue)> = before.iter().map(|(k, v)| (k.as_str(), v)).collect();
    Some(look::config_call(&pairs))
}

/// Start the process that puts `before` back after a while: on its own
/// process group, so it outlives the app, talking to the same Hyprland.
fn spawn_watchdog(before: &BTreeMap<String, LookValue>) -> Option<Child> {
    match revert_lua(before) {
        Some(lua) => spawn(r#"sleep "$1" && exec hyprctl eval "$2""#, &lua),
        None => spawn_reload_watchdog(),
    }
}

/// The same, having Hyprland read its config again: everything that is only
/// on the desktop goes.
pub(super) fn spawn_reload_watchdog() -> Option<Child> {
    spawn(r#"sleep "$1" && exec hyprctl reload config-only"#, "")
}

fn spawn(script: &str, arg: &str) -> Option<Child> {
    use std::os::unix::process::CommandExt;
    // Never against a desktop from a test.
    if cfg!(test) || !crate::hyprctl::is_running() {
        return None;
    }
    Command::new("sh")
        .args(["-c", script, "hyprcustard-keep", &WATCHDOG_SECONDS.to_string(), arg])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unset_choice_is_put_back_by_a_reload() {
        let mut b = BTreeMap::new();
        b.insert("input.left_handed".to_string(), LookValue::Bool(false));
        let lua = revert_lua(&b).expect("plain values are written back");
        assert!(lua.contains("left_handed = false"), "{lua}");
        b.insert("input.accel_profile".to_string(), LookValue::Text(String::new()));
        assert_eq!(revert_lua(&b), None);
        let mut t = BTreeMap::new();
        t.insert("input.tablet.region_size".to_string(), LookValue::Vec2([0.0, 0.0]));
        assert_eq!(revert_lua(&t), None, "0 × 0 is refused, so it is reloaded");
    }
}
