//! The Keys page's desktop keys: volume, screenshots, the lock screen and
//! the rest of [`crate::desktop_keys`].
//!
//! Its choices live in the app's settings and are written to a managed
//! block of their own at once, like the assistant's keys. What the user's
//! own keys do is asked of the running Hyprland when the page opens, so a
//! key that already does one of these is named instead of bound twice.

use serde_json::{json, Value};

use super::Session;
use crate::desktop_keys::{self as keys, Note, Tools};
use crate::error::{Error, Result};
use crate::hotkeys::Live;
use crate::paths;

/// What the page last found.
#[derive(Debug, Clone, Default)]
pub(super) struct KeyScan {
    tools: Tools,
    /// The user's own keys.
    live: Vec<Live>,
    /// Why Hyprland's keys could not be read, if they could not.
    problem: Option<String>,
}

impl Session {
    pub(super) fn keys_command(&mut self, name: &str, payload: &Value) -> Result<Option<String>> {
        match name {
            "keys.refresh" => {
                self.scan_keys();
                Ok(None)
            }
            // One key's combination, or whether it is on.
            "keys.set" => {
                let action: keys::Action =
                    serde_json::from_value(payload.get("action").cloned().unwrap_or(Value::Null))
                        .map_err(|e| Error::other(format!("keys.set: {e}")))?;
                let mut next = self.settings.keys.clone().sanitized();
                let k = next
                    .keys
                    .iter_mut()
                    .find(|k| k.action == action)
                    .ok_or_else(|| Error::other("keys.set: no such key"))?;
                if let Some(key) = payload.get("key").and_then(Value::as_str) {
                    let key = key.trim();
                    if !key.is_empty() {
                        keys::check_key(key)?;
                    }
                    k.key = key.to_string();
                    k.enabled = !key.is_empty();
                }
                if let Some(on) = payload.get("enabled").and_then(Value::as_bool) {
                    k.enabled = on;
                }
                if k.enabled
                    && action == keys::Action::WindowSwitcher
                    && keys::switcher(&k.key).is_none()
                {
                    return Err(Error::other(
                        "the window switcher needs a key held down with it, such as ALT + Tab",
                    ));
                }
                if k.enabled {
                    self.key_ready(action)?;
                }
                let (label, key, on) = (action.label(), k.key.clone(), k.enabled);
                self.write_keys(next)?;
                Ok(Some(if on {
                    format!("{label} is on {key}")
                } else {
                    format!("{label} is off")
                }))
            }
            "keys.shots" => {
                let mut next = self.settings.keys.clone();
                next.shots =
                    payload.get("folder").and_then(Value::as_str).unwrap_or_default().to_string();
                let next = next.sanitized();
                let folder = next.shots.clone();
                self.write_keys(next)?;
                Ok(Some(format!("Screenshots are saved in {folder}")))
            }
            // Each action this machine can do that has no key yet, on its
            // suggested key where that is free.
            "keys.suggest" => {
                self.scan_keys();
                let now = self.settings.keys.clone().sanitized();
                let next = keys::suggest(&now, &self.key_notes());
                let on = |s: &keys::KeySettings| s.keys.iter().filter(|k| k.enabled).count();
                let more = on(&next) - on(&now);
                if more == 0 {
                    return Ok(Some("Every action with a free key has one already".into()));
                }
                self.write_keys(next)?;
                Ok(Some(format!("{more} {} on", if more == 1 { "key is" } else { "keys are" })))
            }
            // The block again, for what is installed now.
            "keys.rewrite" => {
                self.scan_keys();
                self.write_keys(self.settings.keys.clone())?;
                Ok(Some("The keys are written again".into()))
            }
            other => Err(Error::other(format!("unknown command `{other}`"))),
        }
    }

    /// Why an action cannot be turned on, if it cannot.
    fn key_ready(&self, action: keys::Action) -> Result<()> {
        let tools = self.key_tools();
        keys::command(action, &tools, &self.settings.keys.shots).map(|_| ()).map_err(|needs| {
            Error::other(format!(
                "{}: {}{}",
                action.label(),
                needs[..1].to_lowercase(),
                &needs[1..]
            ))
        })
    }

    /// Write `next` to the config, then keep it.
    fn write_keys(&mut self, next: keys::KeySettings) -> Result<()> {
        let path = self.settings.resolved_config_path();
        let text = if path.exists() { paths::read_to_string(&path)? } else { String::new() };
        let written = keys::apply(&text, &next, &self.key_tools())?;
        if written != text {
            self.write_config_text(&path, &text, &written)?;
        }
        self.settings.keys = next;
        self.settings.save()
    }

    fn scan_keys(&mut self) {
        let tools =
            Tools::read(&self.settings.bar, &self.bar_machine(), &paths::apps_config_home());
        let live = if cfg!(test) { Ok(Vec::new()) } else { crate::hotkeys::read() };
        let (live, problem) = match live {
            Ok(l) => (l, None),
            Err(e) => (Vec::new(), Some(e.to_string())),
        };
        // Told apart from the app's own now, while its block is what they came
        // from: a key turned off a moment later is not then taken for one of
        // the user's.
        let written = self.desk.key_block.as_ref().map(|(_, t)| t.as_str()).unwrap_or("");
        let live = keys::yours(live, written);
        self.desk.key_scan = Some(KeyScan { tools, live, problem });
    }

    fn key_tools(&self) -> Tools {
        match &self.desk.key_scan {
            Some(s) => s.tools.clone(),
            None => {
                Tools::read(&self.settings.bar, &self.bar_machine(), &paths::apps_config_home())
            }
        }
    }

    fn key_notes(&self) -> Vec<Note> {
        let scan = self.desk.key_scan.clone().unwrap_or_default();
        keys::notes(&self.settings.keys, &scan.tools, &scan.live)
    }

    pub(super) fn keys_view(&self) -> Value {
        let scan = self.desk.key_scan.as_ref();
        let notes = match scan {
            Some(_) => self.key_notes(),
            // Not looked at yet: nothing is said to be missing.
            None => vec![Note::default(); self.settings.keys.keys.len()],
        };
        let mut out = keys::view(&self.settings.keys, &notes);
        out["scanned"] = json!(scan.is_some());
        out["problem"] = json!(scan.and_then(|s| s.problem.clone()));
        out["shotsDefault"] = json!(keys::SHOTS);
        // Recordings are the bar's: it runs wf-recorder.
        out["recordings"] = json!(self.settings.bar.recordings);
        out["recordingsDefault"] = json!(crate::bar::RECORDINGS);
        out["recordAudio"] = json!(self.settings.bar.record_audio);
        out["recorder"] = json!(paths::which("wf-recorder").is_some());
        out["block"] = match &self.desk.key_block {
            Some((line, text)) => json!({ "line": line, "text": text }),
            None => Value::Null,
        };
        // What is installed changed since the keys were written.
        out["stale"] = json!(match (scan, &self.desk.key_block) {
            (Some(s), Some((_, text))) => {
                keys::body(&self.settings.keys, &s.tools).trim_end() != text.as_str()
            }
            _ => false,
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::rule_session;
    use super::*;

    #[test]
    fn a_key_is_written_at_once_and_comes_out_again() {
        let before = "hl.exec_cmd(\"waybar\")\n";
        let (_dir, path, mut s) = rule_session(before);
        // Nothing is installed in a test, so one action is given its tool.
        s.command("keys.refresh", &json!({})).unwrap();
        let e = s
            .command("keys.set", &json!({ "action": "lock", "key": "SUPER + L" }))
            .unwrap_err()
            .to_string();
        assert!(e.contains("needs a lock screen"), "{e}");
        s.desk.key_scan.as_mut().unwrap().tools.lock = "hyprlock".into();
        assert!(s.command("keys.set", &json!({ "action": "lock", "key": "SUPPER + L" })).is_err());
        s.command("keys.set", &json!({ "action": "lock", "key": "SUPER + L" })).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("hl.bind(\"SUPER + L\", hl.dsp.exec_cmd(\"hyprlock\")"), "{text}");
        let view = s.state();
        assert!(view["keys"]["block"]["line"].as_u64().is_some(), "{}", view["keys"]);
        s.command("keys.set", &json!({ "action": "lock", "enabled": false })).unwrap();
        let after = std::fs::read_to_string(&path).unwrap();
        assert_eq!(after, before);
        // The key is kept for when it is turned on again.
        let lock = s.settings.keys.keys.iter().find(|k| k.action == keys::Action::Lock).unwrap();
        assert_eq!(lock.key, "SUPER + L");
    }
}
