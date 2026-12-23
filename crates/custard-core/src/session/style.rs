//! One style for everything that draws one.
//!
//! The app's own style is the desktop's: the bar, the title bars, Qt apps
//! drawn by Custard, GTK apps drawn by Custard (always: it has no style of
//! its own to keep), hyprtoolkit apps and FSC's popup follow it. Each is
//! still written where it always was, on its own page; a change of style
//! here, or in Settings, reaches all that follow.
//!
//! A part follows while it is in the app's style and has not been told to
//! keep its own. One that was given another style, on its page or by its
//! own means (FSC's tray has a style menu), is left as it is until it is
//! asked to follow again, also when the app's style passes over its own.

use serde_json::{json, Map, Value};

use super::Session;
use crate::error::{Error, Result};
use crate::settings::STYLES;
use crate::{fsc, paths, toolkit_themes as tt};

/// What can follow besides the app, by id, with what the page calls it and
/// the page with its own settings.
const PARTS: &[(&str, &str, &str)] = &[
    ("bar", "The bar and its menus", "bar"),
    ("titlebars", "Title bars", "titlebars"),
    ("qt", "Qt apps (Custard)", "toolkits"),
    ("fsc", "Fishsticks & Custard's popup", "fsc"),
];

/// What a style is called.
pub(super) fn label(style: &str) -> &str {
    match style {
        "neumorphic" => "Neumorphic",
        "neubrutalism" => "Neubrutalism",
        "acrylic" => "Frosted acrylic",
        "original" => "Its original look",
        "flat" => "Flat",
        "own" => "Its own colors and size",
        other => other,
    }
}

/// The app's style before a command, and who followed it then.
pub(super) struct Before {
    style: String,
    followers: Vec<&'static str>,
}

impl Session {
    /// A part's style now; `None` where it has not been chosen.
    fn style_of(&self, id: &str) -> Option<String> {
        match id {
            "bar" if self.settings.bar.style == "app" => Some(self.settings.style.clone()),
            "bar" => Some(self.settings.bar.style.clone()),
            "titlebars" if self.look.bars_style_file.is_some() => Some(self.settings.style.clone()),
            "titlebars" => Some("own".into()),
            "qt" => Some(tt::custard_look(&paths::apps_config_home()).look),
            "fsc" => {
                self.desk.fsc_values.get("ui.style").and_then(Value::as_str).map(str::to_string)
            }
            _ => None,
        }
    }

    /// Whether a part is there to follow at all.
    fn style_part_here(&self, id: &str) -> bool {
        match id {
            "bar" => crate::bar::installed(&paths::apps_config_home()),
            "titlebars" => self.titlebars_here(),
            "qt" => tt::custard_conf(&paths::apps_config_home()).is_file() || self.desk.qt_custard,
            "fsc" => {
                fsc::config_path().is_file() || (!cfg!(test) && paths::which("fscd").is_some())
            }
            _ => false,
        }
    }

    /// Whether a part takes the next style the app does.
    pub(super) fn style_follows(&self, id: &str) -> bool {
        match id {
            "bar" => self.settings.bar.style == "app",
            "titlebars" => self.look.bars_style_file.is_some(),
            // One not here yet follows: it is given nothing, so its default
            // falls behind the app's and must not count as a choice of its own.
            _ => {
                !self.settings.style_own.iter().any(|o| o == id)
                    && (!self.style_part_here(id)
                        || self.style_of(id).is_none_or(|s| s == self.settings.style))
            }
        }
    }

    /// Before a command that may change the app's style: who follows it.
    pub(super) fn style_before(&self, name: &str) -> Option<Before> {
        matches!(name, "settings.update" | "style.set").then(|| Before {
            style: self.settings.style.clone(),
            followers: PARTS.iter().map(|p| p.0).filter(|id| self.style_follows(id)).collect(),
        })
    }

    /// After it: when the style changed, those that followed it still do.
    /// Returns what could not.
    pub(super) fn style_after(&mut self, before: Before) -> Vec<String> {
        if before.style == self.settings.style {
            return Vec::new();
        }
        let mut failed = Vec::new();
        // One with a style of its own keeps it when the desktop's passes
        // over that style and goes on to another.
        for id in ["qt", "fsc"] {
            let own = &mut self.settings.style_own;
            if !before.followers.contains(&id) && !own.iter().any(|o| o == id) {
                own.push(id.into());
            }
        }
        if let Err(e) = self.settings.save() {
            failed.push(format!("who keeps their own style ({e})"));
        }
        for (id, what, _) in PARTS {
            if before.followers.contains(id) && self.style_part_here(id) {
                if let Err(e) = self.give_style(id) {
                    failed.push(format!("{what} ({e})"));
                }
            }
        }
        // And what the style comes with, where that was left to it.
        if let Err(e) = self.opacity_to_style() {
            failed.push(format!("the opacity ({e})"));
        }
        failed.extend(self.fonts_to_style());
        failed
    }

    /// Set one key in FSC's config: whatever else is staged on the FSC page
    /// stays staged. Whether it changed.
    pub(super) fn write_fsc(&mut self, key: &str, value: Value) -> Result<bool> {
        let path = fsc::config_path();
        let text = fsc::read_config(&path)?;
        let mut change = Map::new();
        change.insert(key.into(), value);
        let written = fsc::edit_config(&text, &change)?;
        if written == text {
            return Ok(false);
        }
        paths::backup(&path, self.settings.backups_to_keep)?;
        paths::write_atomic(&path, &written)?;
        self.desk.fsc_values = fsc::config_values(&written)?;
        Ok(true)
    }

    /// Draw a part in the app's style.
    fn give_style(&mut self, id: &str) -> Result<()> {
        let style = self.settings.style.clone();
        match id {
            // Both are told which style "the app's" is by what restyles
            // them after the command.
            "bar" => {
                if self.settings.bar.style != "app" {
                    self.run_command("bar.set", &json!({ "style": "app" }))?;
                }
            }
            "titlebars" => {
                if self.look.bars_style_file.is_none() {
                    self.run_command("bars.follow", &json!({ "on": true }))?;
                }
            }
            "qt" => {
                self.run_command("toolkits.custardLook", &json!({ "look": style }))?;
            }
            "fsc" => {
                self.write_fsc("ui.style", json!(style))?;
                fsc::wear(&style);
            }
            _ => return Err(Error::other(format!("nothing called `{id}` has a style"))),
        }
        Ok(())
    }

    /// `style.set`: the style, and who follows it.
    pub(super) fn style_command(&mut self, payload: &Value) -> Result<Option<String>> {
        if let Some(style) = payload.get("style").and_then(Value::as_str) {
            if !STYLES.contains(&style) {
                return Err(Error::other(format!("there is no style called `{style}`")));
            }
            let mut settings = serde_json::to_value(&self.settings)?;
            settings["style"] = json!(style);
            self.run_command("settings.update", &json!({ "settings": settings }))?;
            return Ok(Some(format!(
                "{} it is. Qt apps that are open take it when they next start",
                label(style)
            )));
        }
        let Some(follow) = payload.get("follow").and_then(Value::as_object) else {
            return Err(Error::other("style.set needs a style, or who follows it"));
        };
        let mut said = None;
        for (id, on) in follow {
            let Some((id, what, _)) = PARTS.iter().find(|p| p.0 == id) else {
                return Err(Error::other(format!("nothing called `{id}` has a style")));
            };
            let on = on.as_bool().unwrap_or(true);
            if on {
                self.give_style(id)?;
            } else {
                match *id {
                    // Left in what it wears now.
                    "bar" => {
                        let now = self.settings.style.clone();
                        self.run_command("bar.set", &json!({ "style": now }))?;
                    }
                    "titlebars" => {
                        self.run_command("bars.follow", &json!({ "on": false }))?;
                    }
                    _ => {}
                }
            }
            self.settings.style_own.retain(|o| o != id);
            if !on && matches!(*id, "qt" | "fsc") {
                self.settings.style_own.push(id.to_string());
            }
            self.settings.save()?;
            said = Some(match (*id, on) {
                ("titlebars", _) => format!("{what}: shown now, written to your config on Save"),
                (_, true) => {
                    format!("{what}: {} now, and from here on", label(&self.settings.style))
                }
                (_, false) => format!("{what} keeps the style it has"),
            });
        }
        Ok(said)
    }

    /// The Themes page's card.
    pub(super) fn style_view(&self) -> Value {
        json!({
            "now": self.settings.style,
            "styles": STYLES
                .iter()
                .map(|s| json!({ "id": s, "label": label(s) }))
                .collect::<Vec<_>>(),
            "parts": PARTS
                .iter()
                .filter(|(id, ..)| self.style_part_here(id))
                .map(|(id, what, page)| json!({
                    "id": id,
                    "label": what,
                    "page": page,
                    "value": self.style_of(id).as_deref().map(label).unwrap_or("Not chosen yet"),
                    "follows": self.style_follows(id),
                }))
                .collect::<Vec<_>>(),
        })
    }
}
