//! The Overview page's half of the session: what fills each part of the
//! desktop, and the programs it starts at login for the user.

use serde_json::{json, Value};

use super::Session;
use crate::config_tree::Tree;
use crate::desktop_keys::Action;
use crate::error::{Error, Result};
use crate::{bar, bar_keys, default_apps, desktop, paths};

impl Session {
    pub(super) fn desktop_command(
        &mut self,
        name: &str,
        payload: &Value,
    ) -> Result<Option<String>> {
        match name {
            "desktop.refresh" => {
                self.desk.desktop_scan = Some(desktop::Scan::read());
                self.apps_command("apps.refresh", &json!({}))?;
                // The power menu's Lock depends on the machine too.
                if self.desk.bar_scan.is_none() {
                    self.bar_command("bar.refresh", &json!({}))?;
                }
                Ok(None)
            }
            "desktop.start" => {
                let id = payload.get("id").and_then(Value::as_str).unwrap_or("");
                let on = payload.get("on").and_then(Value::as_bool).unwrap_or(true);
                let part = self
                    .desk
                    .desktop_parts
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or_else(|| Error::other(format!("there is no desktop part `{id}`")))?;
                let label = part.label;
                let commands = match (on, desktop::offered(&self.desk.desktop_parts, id)) {
                    (false, _) => Vec::new(),
                    (true, Some(c)) => c,
                    (true, None) => {
                        return Err(Error::other(format!("{label} has nothing to add a start for")))
                    }
                };
                let path = self.settings.resolved_config_path();
                let text =
                    if path.exists() { paths::read_to_string(&path)? } else { String::new() };
                let next = desktop::set_started(&text, id, &commands)?;
                self.write_config_text(&path, &text, &next)?;
                let started = if on { commands.clone() } else { desktop::started_by(&text, id) };
                let part = self.desk.desktop_parts.iter().find(|p| p.id == id);
                let what = part.map(|p| desktop::what_starts(p, &started)).unwrap_or_default();
                let verb = if id == crate::login_apps::PART { "start" } else { "starts" };
                Ok(Some(if on {
                    format!(
                        "{what} {verb} at your next login, from a block at the end of {}",
                        paths::contract(&path)
                    )
                } else if id == crate::login_apps::PART {
                    format!("{what} are not started from {} any more", paths::contract(&path))
                } else {
                    format!("The start of {what} is out of {}", paths::contract(&path))
                }))
            }
            "desktop.units" => {
                // In every file the config loads: a refusal in one changes none.
                let path = self.settings.resolved_config_path();
                let text = paths::read_to_string(&path)?;
                let (next, mut changed) = desktop::give_units(&text);
                let others = self.edit_others(|t, _| Ok(desktop::give_units(t).0))?;
                changed +=
                    others.iter().map(|(part, _)| desktop::give_units(&part.text).1).sum::<usize>();
                if changed == 0 {
                    return Ok(Some("No line of yours needs a unit of its own".into()));
                }
                self.write_split(&path, &text, &next, &others)?;
                Ok(Some(match changed {
                    1 => "One line now starts its program through uwsm app --, from your next login"
                        .to_string(),
                    n => format!(
                        "{n} lines now start their programs through uwsm app --, from your next login"
                    ),
                }))
            }
            other => Err(Error::other(format!("unknown command `{other}`"))),
        }
    }

    /// Look at the machine again, if the page ever did.
    pub fn rescan_desktop(&mut self) {
        if self.desk.desktop_scan.is_some() {
            self.desk.desktop_scan = Some(desktop::Scan::read());
        }
    }

    /// Work the parts out again, from what the rest of the desk found.
    pub(super) fn refresh_desktop(&mut self, tree: &Tree) {
        let lines = tree.gather(desktop::lines, |l, f| l.file = f.to_string());
        self.desk.run_lines = lines.clone();
        self.desk.config_starts =
            tree.gather(crate::login_apps::config_starts, |s, f| s.file = f.to_string());
        let settings = &self.settings.bar;
        let machine = self.desk.bar_scan.as_ref().map(|s| s.machine.clone()).unwrap_or_default();
        let is = |b: &&bar_keys::Bind| b.kind == bar_keys::Kind::Launcher;
        let keys = self.settings.keys.keys.iter().filter(|k| k.enabled);
        let keys: std::collections::BTreeSet<&'static str> = keys
            .filter_map(|k| match k.action {
                Action::Lock => Some("lock"),
                Action::Launcher => Some("launcher"),
                Action::Clipboard => Some("clipboard"),
                a if a.group() == "shots" => Some("shots"),
                _ => None,
            })
            .collect();
        let known = desktop::Known {
            bar_installed: self.desk.bar_installed,
            bar_running: self.desk.bar_running,
            bar_at_login: self.desk.bar_login_block.is_some(),
            bar_notifies: settings.notifications,
            launcher_key: self.desk.bar_keys_moved.iter().any(|b| is(&b))
                || keys.contains("launcher"),
            keys,
            apps: self.desk.apps_scan.as_ref().map(default_apps::summary).unwrap_or_default(),
            launcher_button: settings.modules.iter().any(|m| m == "launcher"),
            keyring: self.desk.keyring.clone(),
            login: self.desk.login_apps.clone(),
            lock: bar::power_commands(settings, &machine)["lock"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            launcher_binds: self
                .desk
                .bar_keys
                .iter()
                .filter(is)
                .map(|b| (b.number, b.text.clone()))
                .collect(),
        };
        let main = tree.parts.first().map(|p| p.text.as_str()).unwrap_or("");
        self.desk.desktop_parts =
            desktop::parts(self.desk.desktop_scan.as_ref(), &lines, &known, main);
    }

    /// The parts, in groups, for the page.
    pub(super) fn desktop_view(&self) -> Value {
        json!({
            "scanned": self.desk.desktop_scan.is_some(),
            "groups": desktop::GROUPS.iter().map(|(id, label)| json!({
                "id": id,
                "label": label,
                "parts": self.desk.desktop_parts.iter()
                    .filter(|p| p.group == *id)
                    .collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })
    }
}
