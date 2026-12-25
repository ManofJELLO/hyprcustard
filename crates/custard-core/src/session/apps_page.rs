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
use crate::{bar, desktop, keyring, login_apps, paths};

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
            "apps.keyring" => {
                let id = text("id").unwrap_or("");
                Some(keyring::choose(&places, &keyring::Scan::read(&places), id)?)
            }
            "apps.login" => {
                let id = text("id").ok_or_else(|| Error::other("apps.login needs an id"))?;
                let on = payload.get("on").and_then(Value::as_bool).unwrap_or(true);
                let scan = login_apps::Scan::read(&places);
                Some(login_apps::set_on(&places, &scan, id, on, keep)?)
            }
            "apps.loginAdd" => {
                let app = text("app").ok_or_else(|| Error::other("apps.loginAdd needs an app"))?;
                Some(login_apps::add(&places, &Scan::read(&places), app, keep)?)
            }
            "apps.loginRemove" => {
                let id = text("id").ok_or_else(|| Error::other("apps.loginRemove needs an id"))?;
                Some(login_apps::remove(&places, &login_apps::Scan::read(&places), id)?)
            }
            "apps.configStart" => {
                let file = text("file").unwrap_or("");
                let line =
                    text("text").ok_or_else(|| Error::other("apps.configStart needs text"))?;
                let number = payload.get("number").and_then(Value::as_u64).unwrap_or(0) as usize;
                let on = payload.get("on").and_then(Value::as_bool).unwrap_or(true);
                let main = self.settings.resolved_config_path();
                let tree = crate::config_tree::read(&main);
                let part =
                    tree.parts.iter().find(|p| p.name == file).ok_or_else(|| {
                        Error::other(format!("{file} is not part of your config"))
                    })?;
                let next = login_apps::set_line(&part.text, number, line, on)?;
                let start = self
                    .desk
                    .config_starts
                    .iter()
                    .find(|s| s.file == file && s.number == number)
                    .cloned();
                let what = start
                    .as_ref()
                    .map(|s| login_apps::config_label(s, self.desk.apps_scan.as_ref()))
                    .unwrap_or_else(|| "It".into());
                let shown = paths::contract(&part.path);
                if part.path == main {
                    self.write_config_text(&main, &part.text, &next)?;
                } else {
                    let main_text = paths::read_to_string(&main)?;
                    self.write_split(&main, &main_text, &main_text, &[(part.clone(), next)])?;
                }
                // Without the line, its own entry starts it, where something
                // starts those.
                let scan = login_apps::Scan::read(&places);
                let ours = self.desk.login_apps_ours;
                let runs = login_apps::runner(&scan, &self.desk.run_lines, ours);
                let entry = start
                    .as_ref()
                    .and_then(|s| login_apps::entry_beside(&scan, s))
                    .filter(|_| runs != login_apps::Runner::Nobody);
                Some(if on {
                    format!("{what} starts again from your next login")
                } else if let Some(e) = entry {
                    format!(
                        "That line of {shown} is turned off, but {what} still starts at login: \
                         {} asks to as well. Turn it off in the list too",
                        e.name
                    )
                } else {
                    format!(
                        "{what} does not start at login any more; its line stays in {shown}, \
                         turned off"
                    )
                })
            }
            "apps.loginRunner" => {
                let on = payload.get("on").and_then(Value::as_bool).unwrap_or(true);
                let path = self.settings.resolved_config_path();
                let text =
                    if path.exists() { paths::read_to_string(&path)? } else { String::new() };
                let commands = if on { vec![login_apps::COMMAND.to_string()] } else { Vec::new() };
                let next = desktop::set_started(&text, login_apps::PART, &commands)?;
                self.write_config_text(&path, &text, &next)?;
                Some(if on {
                    format!(
                        "They start at your next login, from a block at the end of {}",
                        paths::contract(&path)
                    )
                } else {
                    format!("They are not started from {} any more", paths::contract(&path))
                })
            }
            other => return Err(Error::other(format!("unknown command `{other}`"))),
        };
        self.desk.apps_scan = Some(Scan::read(&places));
        self.desk.keyring = Some(keyring::Scan::read(&places));
        self.desk.login_apps = Some(login_apps::Scan::read(&places));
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
            "keyring": self.desk.keyring.as_ref().map(keyring::view),
            "login": self.desk.login_apps.as_ref().map(|l| login_apps::view(
                l,
                &self.desk.run_lines,
                &self.desk.config_starts,
                self.desk.login_apps_ours,
                Some(scan),
            )),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::rule_session;
    use super::*;

    /// The start lines of the user's own config are listed with the apps
    /// at login, and turn off and on there, in the files it loads too.
    #[test]
    fn start_lines_of_ones_own_config_are_listed_and_turn_off() {
        let mine = "require(\"autostart\")\n\
                    hl.on(\"hyprland.start\", function()\n    \
                    hl.exec_cmd(\"uwsm app -- mpvpaper ALL ~/w/\")\n\
                    end)\n";
        let (dir, cfg, mut s) = rule_session(mine);
        let other = dir.path().join("autostart.lua");
        let theirs = "hl.exec_cmd(\"wl-clip-persist --clipboard regular\")\n";
        std::fs::write(&other, theirs).unwrap();
        s.command("apps.refresh", &json!({})).unwrap();
        let listed = |s: &Session| s.state()["apps"]["login"]["config"].as_array().unwrap().clone();
        let rows = listed(&s);
        let names: Vec<(&str, &str, bool)> = rows
            .iter()
            .map(|r| {
                (
                    r["name"].as_str().unwrap(),
                    r["file"].as_str().unwrap(),
                    r["on"].as_bool().unwrap(),
                )
            })
            .collect();
        assert_eq!(names, [("mpvpaper", "", true), ("wl-clip-persist", "autostart.lua", true)]);

        let off =
            json!({ "file": "autostart.lua", "number": 1, "text": rows[1]["text"], "on": false });
        let msg = s.command("apps.configStart", &off).unwrap().unwrap();
        assert!(msg.starts_with("wl-clip-persist does not start at login"), "{msg}");
        let text = std::fs::read_to_string(&other).unwrap();
        assert_eq!(text, format!("{}{theirs}", login_apps::OFF));
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), mine);
        assert_eq!(listed(&s)[1]["on"], false);

        let on =
            json!({ "file": "autostart.lua", "number": 1, "text": rows[1]["text"], "on": true });
        s.command("apps.configStart", &on).unwrap();
        assert_eq!(std::fs::read_to_string(&other).unwrap(), theirs);
        // Removing hyprcustard turns such a line on again too.
        s.command("apps.configStart", &off).unwrap();
        let out =
            crate::uninstall::hyprland_file(&std::fs::read_to_string(&other).unwrap(), "").unwrap();
        assert_eq!(out.text, theirs);
        assert!(out.what.iter().any(|w| w.contains("turned off")), "{:?}", out.what);

        let stale =
            json!({ "file": "", "number": 3, "text": "hl.exec_cmd(\"other\")", "on": false });
        assert!(s.command("apps.configStart", &stale).is_err());
        assert!(s
            .command("apps.configStart", &json!({ "file": "nope.lua", "number": 1, "text": "x" }))
            .is_err());
    }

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

    #[test]
    fn the_apps_at_login_start_from_the_overviews_block_and_stop_again() {
        let mine = "hl.config({ general = { gaps_in = 4 } })\n";
        let (_dir, path, mut s) = rule_session(mine);
        s.command("apps.refresh", &json!({})).unwrap();
        assert_eq!(s.state()["apps"]["login"]["runner"], "nobody");
        assert!(s.state()["apps"]["keyring"]["status"].is_string());
        s.command("apps.loginRunner", &json!({ "on": true })).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with(mine) && text.contains(login_apps::COMMAND), "{text}");
        assert_eq!(s.state()["apps"]["login"]["runner"], "ours");
        s.command("apps.loginRunner", &json!({ "on": false })).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), mine);
        assert_eq!(s.state()["apps"]["login"]["runner"], "nobody");
        // Nothing asks, so there is nothing to turn off or take out.
        assert!(s.command("apps.login", &json!({ "id": "x.desktop", "on": false })).is_err());
        assert!(s.command("apps.loginRemove", &json!({ "id": "x.desktop" })).is_err());
        assert!(s.command("apps.keyring", &json!({ "id": "kwallet" })).is_err());
    }
}
