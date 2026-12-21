//! The Fishsticks & Custard page's half of the session.
//!
//! Its start and key choices live in the app's settings and are written to
//! a managed block of their own in the Hyprland config, at once rather than
//! on Save, like the autostart block. Its config is FSC's own file, edited in
//! place on the page's own Save; changes to it are staged here until then. Installing is a job the UI runs ([`crate::fsc::job`]), so it is not
//! here at all.

use serde_json::{json, Map, Value};

use super::Session;
use crate::error::{Error, Result};
use crate::{fsc, paths};

/// The layer namespace FSC's popup uses.
const FSC_LAYER: &str = "fsc";

/// The `ignore_alpha` FSC's own `fsc.lua` gives its blur rule: off the clear
/// rounded corners, on everything else.
const FSC_IGNORE: f64 = 0.05;

impl Session {
    /// FSC's settings as the page shows them: saved, with staged edits over
    /// them.
    fn fsc_shown(&self) -> Map<String, Value> {
        let mut values = self.desk.fsc_values.clone();
        values.extend(self.fsc_pending.clone());
        values
    }

    /// Whether a blur rule for FSC's layer skips its popup, which it does
    /// when its `ignore_alpha` is at or above the popup's faintest part.
    fn fsc_blur_view(&self) -> Value {
        let Some(faintest) = fsc::panel_faintest(&self.fsc_shown()) else {
            return Value::Null;
        };
        let blur = self.layer_blur_at(FSC_LAYER, faintest);
        json!({
            "faintest": faintest,
            "blurred": blur.blurred,
            "ignore": blur.ignore,
            "hidden": blur.hidden,
            "theirs": blur.theirs,
            "fix": fsc_ignore(faintest),
        })
    }

    pub(super) fn fsc_command(&mut self, name: &str, payload: &Value) -> Result<Option<String>> {
        match name {
            // What is installed: processes to start, so only when asked.
            "fsc.refresh" => {
                self.desk.fsc_facts = Some(fsc::facts(&self.desk.fsc_values));
                Ok(None)
            }
            "fsc.set" => {
                let next: fsc::FscSettings =
                    serde_json::from_value(payload.get("settings").cloned().unwrap_or(Value::Null))
                        .map_err(|e| Error::other(format!("fsc.set: {e}")))?;
                let next = next.sanitized();
                let path = self.settings.resolved_config_path();
                let text =
                    if path.exists() { paths::read_to_string(&path)? } else { String::new() };
                let theirs = self.count_anywhere(|t| {
                    fsc::user_lines(t)
                        .into_iter()
                        .filter(|l| l.does != fsc::Does::Other)
                        .collect::<Vec<_>>()
                });
                if !fsc::managed(&text) && theirs > 0 {
                    return Err(Error::other(
                        "Your config already starts Fishsticks & Custard or binds its keys. \
                         Take those lines over first, so nothing runs twice",
                    ));
                }
                let written = fsc::apply(&text, &next)?;
                self.write_config_text(&path, &text, &written)?;
                self.settings.fsc = next;
                self.settings.save()?;
                Ok(Some(if fsc::managed(&written) {
                    format!(
                        "Fishsticks & Custard's start and keys are in {}",
                        paths::contract(&path)
                    )
                } else {
                    "Fishsticks & Custard's block is gone from your config".into()
                }))
            }
            "fsc.handOver" => {
                let path = self.settings.resolved_config_path();
                let text = paths::read_to_string(&path)?;
                // Lines in the files hyprland.lua loads too: commented out
                // where they are, their keys taken into the block here.
                let tree = crate::config_tree::read(&path);
                let elsewhere: Vec<fsc::Line> = tree
                    .others()
                    .iter()
                    .flat_map(|part| {
                        fsc::user_lines(&part.text).into_iter().map(|mut l| {
                            l.file = part.name.clone();
                            l
                        })
                    })
                    .collect();
                let others = self.edit_others(fsc::take_lines)?;
                let (written, next) = fsc::hand_over_with(&text, &elsewhere, &self.settings.fsc)?;
                let before = self.count_anywhere(fsc::moved_lines);
                self.write_split(&path, &text, &written, &others)?;
                let moved = self.count_anywhere(fsc::moved_lines) - before;
                self.settings.fsc = next;
                self.settings.save()?;
                let place = if others.is_empty() {
                    paths::contract(&path)
                } else {
                    "your config".to_string()
                };
                Ok(Some(format!(
                    "{} {} in {place} {} commented out, and the Fishsticks & Custard block does \
                     what {} did. Give them back restores them",
                    moved,
                    if moved == 1 { "line" } else { "lines" },
                    if moved == 1 { "is" } else { "are" },
                    if moved == 1 { "it" } else { "they" },
                )))
            }
            "fsc.giveBack" => {
                let path = self.settings.resolved_config_path();
                let text = paths::read_to_string(&path)?;
                let written = fsc::give_back(&text)?;
                let others = self.edit_others(|t, _| fsc::give_back(t))?;
                self.write_split(&path, &text, &written, &others)?;
                Ok(Some("Your own Fishsticks & Custard lines are back as they were".into()))
            }
            "fsc.stage" => {
                let field = payload
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| Error::other("fsc.stage needs a name"))?;
                let value = payload.get("value").cloned().unwrap_or(Value::Null);
                self.fsc_pending.insert(field.to_string(), value);
                Ok(None)
            }
            "fsc.revert" => {
                self.fsc_pending.clear();
                Ok(None)
            }
            // Write what is staged, plus any `changes` passed along. What is
            // staged stays staged when the write fails, so nothing is lost.
            "fsc.config" => {
                let mut changes = self.fsc_pending.clone();
                if let Some(more) = payload.get("changes") {
                    let more = more
                        .as_object()
                        .ok_or_else(|| Error::other("fsc.config takes an object of changes"))?;
                    changes.extend(more.clone());
                }
                let path = fsc::config_path();
                let text = fsc::read_config(&path)?;
                let written = fsc::edit_config(&text, &changes)?;
                if written == text {
                    self.fsc_pending.clear();
                    return Ok(Some("Nothing to change in FSC's config".into()));
                }
                let backup = if path.exists() {
                    paths::backup(&path, self.settings.backups_to_keep)?
                } else {
                    None
                };
                paths::write_atomic(&path, &written)?;
                self.fsc_pending.clear();
                // Now, not at the next look at the page: an opacity changed
                // here moves the ones that follow it.
                self.desk.fsc_values = fsc::config_values(&written)?;
                let mut msg = format!("Saved {}", paths::contract(&path));
                if let Some(b) = backup {
                    msg.push_str(&format!(" (backup: {})", paths::contract(&b)));
                }
                msg.push_str(". fscd reads it when it starts: restart it to use the new settings");
                Ok(Some(msg))
            }
            "fsc.matchBlur" => {
                let Some(faintest) = fsc::panel_faintest(&self.fsc_shown()) else {
                    return Ok(Some("FSC is a window, which layer rules do not reach".into()));
                };
                self.lower_layer_blur(FSC_LAYER, faintest, fsc_ignore(faintest), "FSC's popup")
            }
            // Learn the user's voice, in FSC's popup, or forget it.
            "fsc.myVoice" => {
                let action = payload.get("action").and_then(Value::as_str).unwrap_or("");
                let msg = fsc::my_voice(action)?;
                if let Some(facts) = self.desk.fsc_facts.as_mut() {
                    facts.voice_learned = fsc::voice_print().is_file();
                    facts.missing_models = fsc::facts(&self.desk.fsc_values).missing_models;
                }
                Ok(Some(msg))
            }
            "fsc.restart" => {
                let msg = fsc::restart()?;
                self.fsc_recheck_running();
                Ok(Some(msg))
            }
            other => Err(Error::other(format!("unknown command `{other}`"))),
        }
    }

    fn fsc_recheck_running(&mut self) {
        if let Some(facts) = self.desk.fsc_facts.as_mut() {
            facts.running = !crate::procs::named("fscd").is_empty();
        }
    }

    /// Read the Hyprland config's lines and FSC's config again.
    pub(super) fn refresh_fsc(&mut self, tree: &crate::config_tree::Tree) {
        let hyprland = tree.parts.first().map(|p| p.text.as_str()).unwrap_or("");
        self.desk.fsc_lines = tree.gather(fsc::user_lines, |l, f| l.file = f.to_string());
        self.desk.fsc_moved = tree.gather(fsc::moved_lines, |_, _| {});
        self.desk.fsc_block = fsc::block_text(hyprland);
        let parts: Vec<(&str, &str)> =
            tree.parts.iter().map(|p| (p.name.as_str(), p.text.as_str())).collect();
        self.desk.fsc_clashes = fsc::clashes_in(&self.settings.fsc, &parts);
        let path = fsc::config_path();
        match fsc::read_config(&path).and_then(|t| fsc::config_values(&t)) {
            Ok(values) => {
                self.desk.fsc_values = values;
                self.desk.fsc_config_error = None;
            }
            Err(e) => {
                self.desk.fsc_values = Map::new();
                self.desk.fsc_config_error = Some(e.to_string());
            }
        }
    }

    pub(super) fn fsc_view(&self) -> Value {
        let path = fsc::config_path();
        json!({
            "settings": self.settings.fsc,
            "actions": fsc::Action::ALL.iter().map(|a| json!({
                "action": a, "label": a.label(),
            })).collect::<Vec<_>>(),
            "managed": self.desk.fsc_block.is_some(),
            "block": self.desk.fsc_block.as_ref().map(|(line, text)| json!({
                "line": line, "text": text,
            })),
            "userLines": self.desk.fsc_lines,
            "moved": self.desk.fsc_moved,
            "clashes": self.desk.fsc_clashes,
            "facts": self.desk.fsc_facts,
            "configPath": paths::contract(&path),
            "configExists": path.exists(),
            "configError": self.desk.fsc_config_error,
            "pending": self.fsc_pending,
            "fields": fsc::fields_view(&self.desk.fsc_values),
            "homePage": fsc::HOME_PAGE,
            "blur": self.fsc_blur_view(),
        })
    }
}

/// The `ignore_alpha` to bring FSC's blur rule to: FSC's own, or lower still
/// for a popup fainter than that.
fn fsc_ignore(faintest: f64) -> f64 {
    FSC_IGNORE.min(((faintest * 100.0).round() - 1.0).max(0.0) / 100.0)
}
