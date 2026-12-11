//! The Input page's half of the session: the keyboard's layouts, which the
//! page edits as a list rather than as three comma strings, and which kinds
//! of device are there.
//!
//! The rest of the page is look options (see [`crate::look`]), set through
//! `look.set` like the Look page's. The layouts are look options too —
//! `input.kb_layout`, `kb_variant` and `kb_options` — set here all at once,
//! so the desktop never has a layout paired with another's variant.

use serde_json::{json, Value};

use super::Session;
use crate::error::{Error, Result};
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
        })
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
                let (layout, variant, options) = k.settings();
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
                if self.look_is_live() {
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
            "input.resetKeyboard" => {
                let mut any = false;
                for k in KEYS {
                    any |= self.look.values.remove(k).is_some();
                    self.look.keep_values.remove(k);
                }
                if any && self.look_is_live() {
                    self.resync_look()?;
                }
                Ok(None)
            }
            _ => Err(Error::other(format!("unknown command {name}"))),
        }
    }
}
