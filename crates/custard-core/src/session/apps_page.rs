//! The Default apps page's half of the session: which app opens what, and
//! the terminal.
//!
//! Finding the apps reads every `.desktop` file, so it happens when the page
//! asks and after a change. A choice is written at once.

use serde_json::{json, Value};

use super::Session;
use crate::config_tree::Tree;
use crate::default_apps::{self as apps, Places, Scan};
use crate::error::{Error, Result};
use crate::{bar, paths};

/// What the Hyprland config says about `TERMINAL`.
#[derive(Debug, Clone, Default)]
pub(super) struct Env {
    /// The app's block sets it.
    on: bool,
    /// The user's own lines that do: file, line number, text.
    theirs: Vec<(String, usize, String)>,
}

impl Env {
    pub(super) fn read(text: &str, tree: &Tree) -> Env {
        Env { on: apps::env_on(text), theirs: apps::env_lines(tree) }
    }
}

impl Session {
    pub(super) fn apps_command(&mut self, name: &str, payload: &Value) -> Result<Option<String>> {
        let places = Places::session();
        let keep = self.settings.backups_to_keep;
        let text = |key: &str| payload.get(key).and_then(Value::as_str);
        let said = match name {
            "apps.refresh" => None,
            "apps.set" => {
                let kind = text("kind").and_then(apps::kind);
                let kind = kind.ok_or_else(|| Error::other("apps.set: no such kind"))?;
                let app = text("app").ok_or_else(|| Error::other("apps.set needs an app"))?;
                Some(apps::set(&places, &Scan::read(&places), kind, app, keep)?)
            }
            "apps.setTerminal" => {
                let app =
                    text("app").ok_or_else(|| Error::other("apps.setTerminal needs an app"))?;
                let said = apps::set_terminal(&places, &Scan::read(&places), app, keep)?;
                let scan = Scan::read(&places);
                if self.desk.apps_env.on {
                    self.write_terminal_env(&scan, true)?;
                }
                self.bar_follows_terminal()?;
                Some(said)
            }
            "apps.env" => {
                let on = payload.get("on").and_then(Value::as_bool).unwrap_or(true);
                self.write_terminal_env(&Scan::read(&places), on)?;
                Some(if on {
                    "Programs started from now on are told which terminal to use".into()
                } else {
                    "TERMINAL is out of your config again".to_string()
                })
            }
            other => return Err(Error::other(format!("unknown command `{other}`"))),
        };
        self.desk.apps_scan = Some(Scan::read(&places));
        Ok(said)
    }

    fn write_terminal_env(&mut self, scan: &Scan, on: bool) -> Result<()> {
        let path = self.settings.resolved_config_path();
        let text = if path.exists() { paths::read_to_string(&path)? } else { String::new() };
        let next = apps::apply_env(&text, scan, on)?;
        self.write_config_text(&path, &text, &next)
    }

    /// The bar opens terminal apps in the chosen terminal too, and so do the
    /// Wi-Fi and Bluetooth programs it found that need one.
    fn bar_follows_terminal(&mut self) -> Result<()> {
        if let Some(scan) = self.desk.bar_scan.as_mut() {
            scan.machine = bar::Machine::detect();
        }
        let home = paths::apps_config_home();
        if bar::installed(&home) {
            bar::write_settings(&home, &self.bar_drawn(), &self.bar_machine())?;
        }
        Ok(())
    }

    pub(super) fn apps_view(&self) -> Value {
        let env = &self.desk.apps_env;
        let Some(scan) = &self.desk.apps_scan else { return json!({ "scanned": false }) };
        json!({
            "scanned": true,
            "rows": apps::rows(scan),
            "terminal": apps::terminal_row(scan),
            "terminalExec": scan.terminal_exec,
            "env": env.on,
            "envLines": env.theirs.iter().map(|(file, number, text)| json!({
                "file": file, "number": number, "text": text,
            })).collect::<Vec<_>>(),
            // One typed on the Bar page goes before the one chosen here.
            "barTerminal": self.settings.bar.terminal,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::rule_session;
    use super::*;

    #[test]
    fn the_page_is_read_when_asked_and_keeps_to_what_is_there() {
        let (_dir, path, mut s) = rule_session("hl.env(\"TERMINAL\", \"foot\")\n");
        assert_eq!(s.state()["apps"]["scanned"], false);
        s.command("apps.refresh", &json!({})).unwrap();
        let view = s.state()["apps"].clone();
        assert_eq!(view["rows"].as_array().unwrap().len(), apps::KINDS.len());
        assert_eq!(view["envLines"][0]["number"], 1);
        assert_eq!(view["env"], false);
        // No app is installed in a test, so there is nothing to choose, and
        // nothing is written.
        for (command, with) in [
            ("apps.set", json!({ "kind": "browser", "app": "nope.desktop" })),
            ("apps.set", json!({ "kind": "nope", "app": "" })),
            ("apps.setTerminal", json!({ "app": "nope.desktop" })),
            ("apps.env", json!({ "on": true })),
        ] {
            assert!(s.command(command, &with).is_err(), "{command} {with}");
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "hl.env(\"TERMINAL\", \"foot\")\n");
    }
}
