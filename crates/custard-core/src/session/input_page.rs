//! The Input page's half of the session: the keyboard's layouts, which the
//! page edits as a list rather than as three comma strings, which kinds of
//! device are there, and each device's settings of its own.
//!
//! A device's own setting goes on the desktop at once, as the guarded
//! options do, and is held in the look block until Save, like them; one
//! that could lock someone out asks to be kept (see `guard`).
//!
//! The rest of the page is look options (see [`crate::look`]), set through
//! `look.set` like the Look page's. The layouts are look options too —
//! `input.kb_layout`, `kb_variant` and `kb_options` — set here all at once,
//! so the desktop never has a layout paired with another's variant.

use serde_json::{json, Value};

use super::Session;
use crate::error::{Error, Result};
use crate::input_devices as devices;
use crate::look::{self, LookValue};
use crate::xkb::{self, Keyboard};

/// The three settings the layouts card sets.
const KEYS: [&str; 3] = ["input.kb_layout", "input.kb_variant", "input.kb_options"];

impl Session {
    /// The page's state.
    pub(super) fn input_view(&self) -> Value {
        let d = &self.live.devices;
        json!({
            "keyboard": self.keyboard(),
            // Set here, rather than coming from the user's config.
            "keyboardSetHere": KEYS.iter().any(|k| self.look.values.contains_key(*k)),
            // The layouts to choose from are the `xkb` query's.
            "haveLayoutList": !xkb::catalog().layouts.is_empty(),
            "devices": { "touchpad": d.touchpad, "tablet": d.tablet, "touch": d.touch },
            "deviceList": self.device_view(),
            "devicesScanned": self.desk.input_devices.is_some(),
        })
    }

    /// Each device with its own settings, and what it follows otherwise.
    fn device_view(&self) -> Value {
        let empty = Vec::new();
        let connected = self.desk.input_devices.as_ref().unwrap_or(&empty);
        let global =
            |key: &str| self.look.values.get(key).or_else(|| self.live.look.get(key)).cloned();
        devices::view(
            connected,
            &self.look.devices,
            &self.saved_look.devices,
            &self.config_devices,
            &global,
        )
    }

    /// What kind of device `name` is, when it is connected.
    fn device_kind(&self, name: &str) -> Option<&'static str> {
        self.desk.input_devices.as_ref()?.iter().find(|d| d.name == name).map(|d| d.kind)
    }

    /// One of the three as it stands: set here, else on the desktop, else
    /// in the user's own config, else Hyprland's default.
    fn keyboard_setting(&self, key: &str) -> String {
        let text = |v: &LookValue| match v {
            LookValue::Text(t) => Some(t.clone()),
            _ => None,
        };
        self.look
            .values
            .get(key)
            .and_then(text)
            .or_else(|| self.live.look.get(key).and_then(text))
            .or_else(|| {
                self.config_values.iter().rev().find(|h| h.key == key).and_then(|h| {
                    let v = crate::rules::literal_table_json(&h.text)?;
                    v.as_object()?.values().next()?.as_str().map(str::to_string)
                })
            })
            .unwrap_or_else(|| if key == "input.kb_layout" { "us".into() } else { String::new() })
    }

    /// The keyboard as the page shows it.
    fn keyboard(&self) -> Keyboard {
        let mut k = Keyboard::from_settings(
            &self.keyboard_setting(KEYS[0]),
            &self.keyboard_setting(KEYS[1]),
            &self.keyboard_setting(KEYS[2]),
        );
        if k.layouts.is_empty() {
            k.layouts.push(xkb::Layout { layout: "us".into(), variant: String::new() });
        }
        k
    }

    pub(super) fn input_command(&mut self, name: &str, payload: &Value) -> Result<Option<String>> {
        match name {
            "input.setKeyboard" => {
                let k: Keyboard = serde_json::from_value(payload.clone())
                    .map_err(|e| Error::other(format!("not a keyboard: {e}")))?;
                k.check(xkb::catalog()).map_err(Error::other)?;
                // What is there now, as written, and as the page read it.
                let written: Vec<String> = KEYS.iter().map(|k| self.keyboard_setting(k)).collect();
                let before = self.keyboard();
                let (mut layout, mut variant, _) = k.settings();
                // Unchanged layouts stay as written, spaces and all.
                if k.layouts == before.layouts {
                    layout = written[0].clone();
                    variant = written[1].clone();
                }
                let options = k.options_after(&written[2], &before);
                // Only what differs from what is there: an unchanged option
                // stays the user's own, and is not taken over.
                let new: Vec<(&str, LookValue)> = KEYS
                    .iter()
                    .zip([layout, variant, options])
                    .filter(|(key, v)| self.keyboard_setting(key) != *v)
                    .map(|(key, v)| (*key, LookValue::Text(v)))
                    .collect();
                if new.is_empty() {
                    return Ok(None);
                }
                // Guarded: on the desktop at once, live edits or not.
                if self.live_for(KEYS[0]) {
                    let refs: Vec<(&str, &LookValue)> = new.iter().map(|(k, v)| (*k, v)).collect();
                    look::apply_live(&refs)?;
                    for (k, v) in &new {
                        self.live.look.insert(k.to_string(), v.clone());
                    }
                }
                for (k, v) in new {
                    self.look.values.insert(k.to_string(), v);
                }
                Ok(None)
            }
            "input.scanDevices" => {
                self.desk.input_devices =
                    Some(if cfg!(test) { Vec::new() } else { devices::read() });
                Ok(None)
            }
            "input.setDevice" => {
                let text = |k: &str| payload.get(k).and_then(Value::as_str).unwrap_or_default();
                let (name, key) = (text("name"), text("field"));
                if name.is_empty() {
                    return Err(Error::other("input.setDevice needs a device's name"));
                }
                let kind = self.device_kind(name);
                let field = devices::field(key, kind)
                    .ok_or_else(|| Error::other(format!("{key} is no setting of this device")))?;
                let value = devices::parse(field, payload.get("value").unwrap_or(&Value::Null))?;
                // "Default" on a choice is the setting for all of them.
                if value == LookValue::Text(String::new())
                    && devices::global_opt(field).is_some_and(|o| o.kind == look::Kind::Choice)
                {
                    return self
                        .run_command("input.resetDevice", &json!({ "name": name, "field": key }));
                }
                if key == "kb_layout" {
                    if let LookValue::Text(t) = &value {
                        let known = &xkb::catalog().layouts;
                        let bad: Vec<&str> = t
                            .split(',')
                            .map(str::trim)
                            .filter(|l| {
                                !l.is_empty()
                                    && !known.is_empty()
                                    && !known.iter().any(|k| k.code == *l)
                            })
                            .collect();
                        if !bad.is_empty() || t.trim().is_empty() {
                            return Err(Error::other(format!(
                                "{} is not a keyboard layout",
                                if bad.is_empty() { "nothing" } else { bad[0] }
                            )));
                        }
                    }
                }
                let one = std::collections::BTreeMap::from([(key.to_string(), value.clone())]);
                // On the desktop first, so a value Hyprland refuses is never held.
                if self.live.running && !cfg!(test) {
                    look::eval(&devices::call(name, &one))?;
                }
                self.look
                    .devices
                    .entry(name.to_string())
                    .or_default()
                    .insert(key.to_string(), value);
                Ok(None)
            }
            "input.resetDevice" => {
                let name = payload.get("name").and_then(Value::as_str).unwrap_or_default();
                let field = payload.get("field").and_then(Value::as_str);
                let gone = match (self.look.devices.get_mut(name), field) {
                    (Some(fields), Some(f)) => fields.remove(f).is_some(),
                    (Some(fields), None) => {
                        let any = !fields.is_empty();
                        fields.clear();
                        any
                    }
                    (None, _) => false,
                };
                if self.look.devices.get(name).is_some_and(|f| f.is_empty()) {
                    self.look.devices.remove(name);
                }
                // Only a config reload takes a device's setting back.
                if gone && self.live.running {
                    self.resync_look()?;
                }
                Ok(None)
            }
            "input.resetKeyboard" => {
                let mut any = false;
                for k in KEYS {
                    any |= self.look.values.remove(k).is_some();
                    self.look.keep_values.remove(k);
                }
                if any && self.live_for(KEYS[0]) {
                    self.resync_look()?;
                }
                Ok(None)
            }
            _ => Err(Error::other(format!("unknown command {name}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::rule_session;
    use super::*;

    #[test]
    fn a_devices_own_setting_is_held_saved_and_taken_back() {
        let (_dir, cfg, mut s) =
            rule_session("hl.device({ name = \"logi-mouse\", natural_scroll = true })\n");
        s.read_theirs();
        s.desk.input_devices =
            Some(vec![devices::Device { name: "logi-mouse".into(), kind: "mouse" }]);
        let set = |s: &mut Session, field: &str, value: Value| {
            s.command(
                "input.setDevice",
                &json!({ "name": "logi-mouse", "field": field, "value": value }),
            )
        };
        // Checked as the input option it stands in for.
        assert!(
            set(&mut s, "tap_to_click", json!(true)).is_err(),
            "no touchpad setting on a mouse"
        );
        set(&mut s, "sensitivity", json!(5)).unwrap();
        assert_eq!(
            s.look.devices["logi-mouse"]["sensitivity"],
            LookValue::Float(1.0),
            "brought into range"
        );
        set(&mut s, "sensitivity", json!(-0.5)).unwrap();
        // "Default" leaves it to the setting for every mouse.
        set(&mut s, "accel_profile", json!("")).unwrap();
        assert!(!s.look.devices["logi-mouse"].contains_key("accel_profile"));

        let row = &s.state()["input"]["deviceList"][0];
        let field = |k: &str| {
            row["fields"].as_array().unwrap().iter().find(|f| f["key"] == k).cloned().unwrap()
        };
        assert_eq!(field("sensitivity")["value"], json!(-0.5));
        assert_eq!(field("natural_scroll")["value"], true, "from their own line");
        assert_eq!(s.state()["look"]["dirty"], true);

        s.save().unwrap();
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(
            text.contains("hl.device({ name = \"logi-mouse\", sensitivity = -0.5 })"),
            "{text}"
        );
        assert!(
            text.starts_with("hl.device({ name = \"logi-mouse\", natural_scroll = true })"),
            "theirs stays"
        );

        s.command("input.resetDevice", &json!({ "name": "logi-mouse" })).unwrap();
        assert!(s.look.devices.is_empty());
        s.save().unwrap();
        assert!(!std::fs::read_to_string(&cfg).unwrap().contains("sensitivity = -0.5"));
    }

    #[test]
    fn a_device_setting_that_could_lock_someone_out_asks_to_be_kept() {
        let (_dir, _cfg, mut s) = rule_session("");
        s.desk.input_devices = Some(vec![
            devices::Device { name: "logi-mouse".into(), kind: "mouse" },
            devices::Device { name: "usb-keyboard".into(), kind: "keyboard" },
        ]);
        let set = |s: &mut Session, name: &str, field: &str, value: Value| {
            s.command("input.setDevice", &json!({ "name": name, "field": field, "value": value }))
                .unwrap();
        };
        // With no Hyprland it is only staged: nothing to keep or take back.
        set(&mut s, "logi-mouse", "left_handed", json!(true));
        assert!(s.state()["guard"].is_null(), "staged, not on a desktop");
        s.look.devices.clear();
        s.live.running = true;
        set(&mut s, "logi-mouse", "scroll_factor", json!(2.0));
        assert!(s.state()["guard"].is_null(), "scrolling faster locks no one out");
        set(&mut s, "logi-mouse", "left_handed", json!(true));
        let g = s.state()["guard"].clone();
        assert_eq!(g["labels"], json!(["left-handed of logi-mouse"]));
        assert_eq!(g["keyboard"], false);
        assert!(s
            .command(
                "input.setDevice",
                &json!({ "name": "usb-keyboard", "field": "kb_layout", "value": "xx" })
            )
            .is_err());
        set(&mut s, "usb-keyboard", "kb_layout", json!("de"));
        // Not guarded, set while it waits: it stays when the rest goes back.
        set(&mut s, "logi-mouse", "natural_scroll", json!(true));
        let g2 = s.state()["guard"].clone();
        assert_eq!(g2["keyboard"], true);
        assert_eq!(g2["labels"].as_array().unwrap().len(), 2);

        // Putting back reloads the desktop, which a test may not reach.
        let reverted = s.command("look.guardRevert", &json!({ "id": g2["id"] }));
        assert!(reverted.is_err_and(|e| e.to_string().contains("no hyprctl from a test")));
        assert!(s.state()["guard"].is_null());
        assert_eq!(
            s.look.devices["logi-mouse"].keys().collect::<Vec<_>>(),
            ["natural_scroll", "scroll_factor"],
            "only what asked to be kept goes back"
        );
        assert!(!s.look.devices.contains_key("usb-keyboard"));
    }
}
