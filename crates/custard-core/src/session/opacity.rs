//! One opacity for every background that has one.
//!
//! The bar, popups, terminals, the app's frosted cards, Qt's and FSC's popup
//! each keep an opacity of their own, on their own pages. While the Themes
//! page's switch is on, they are kept in step: changing any one of them, on
//! any page, changes the rest to match, except those the user leaves out.
//! Each is still written where it always was; the switch only moves them
//! together.
//!
//! Hyprland's window opacity is not among them: it fades a whole window,
//! its text too, where these are backgrounds behind sharp text.

use serde_json::{json, Map, Value};

use super::Session;
use crate::error::{Error, Result};
use crate::{fsc, paths, toolkit_themes as tt};

/// Everything that can follow, by id, with what the page calls it.
pub(super) const MEMBERS: &[(&str, &str)] = &[
    ("bar", "The bar"),
    ("popups", "Popups and panels: rofi, waybar, dunst"),
    ("terminals", "Terminal backgrounds: kitty, Ghostty"),
    ("app", "hyprcustard's frosted window"),
    ("qt", "Qt apps' frosted windows (Custard)"),
    ("qt_menus", "Qt menus and tooltips (Custard)"),
    ("fsc", "FSC's popup"),
];

/// The commands that can change one of them.
const MOVERS: &[&str] = &[
    "bar.set",
    "colors.set",
    "settings.update",
    "toolkits.custardLook",
    "toolkits.custardPopups",
    "fsc.config",
];

/// Closer than this, two opacities are the same: the pages round to a
/// percent.
const SAME: f64 = 0.005;

/// Each member's opacity before a command, to find the one it moved.
pub(super) type Before = Vec<(&'static str, Option<f64>)>;

impl Session {
    /// A member's opacity now, 0 to 1; none where it has none to set.
    fn opacity_of(&self, id: &str) -> Option<f64> {
        let home = paths::apps_config_home();
        match id {
            "bar" => Some(self.settings.bar.opacity),
            "popups" => Some(self.settings.colors.opacity),
            "terminals" => self.settings.colors.terminal_opacity,
            "app" => Some(self.settings.acrylic_opacity),
            "qt" => Some(f64::from(tt::custard_look(&home).opacity) / 100.0),
            "qt_menus" => Some(f64::from(tt::custard_popup_opacity(&home)) / 100.0),
            "fsc" => fsc::config_path().is_file().then(|| {
                self.desk.fsc_values.get("ui.opacity").and_then(Value::as_f64).unwrap_or(0.92)
            }),
            _ => None,
        }
    }

    /// Whether a member is there to follow at all.
    fn opacity_member_here(&self, id: &str) -> bool {
        match id {
            "fsc" => fsc::config_path().is_file(),
            // Custard keeps its settings in custard.conf; without one, no
            // Qt app is drawn by it to follow.
            "qt" | "qt_menus" => tt::custard_conf(&paths::apps_config_home()).is_file(),
            _ => true,
        }
    }

    /// Set a member's opacity the way its own page does.
    fn set_opacity_of(&mut self, id: &str, v: f64) -> Result<()> {
        match id {
            "bar" => {
                self.run_command("bar.set", &json!({ "opacity": v }))?;
            }
            "popups" => {
                self.run_command("colors.set", &json!({ "opacity": v }))?;
            }
            "terminals" => {
                self.run_command("colors.set", &json!({ "terminal_opacity": v }))?;
            }
            "app" => {
                let lo = crate::settings::ACRYLIC_OPACITIES;
                self.settings.acrylic_opacity = v.clamp(lo.0, lo.1);
                self.settings.save()?;
            }
            "qt" => {
                self.run_command("toolkits.custardLook", &json!({ "opacity": v * 100.0 }))?;
            }
            "qt_menus" => {
                self.run_command("toolkits.custardPopups", &json!({ "opacity": v * 100.0 }))?;
            }
            "fsc" => {
                // Only this key: whatever else is staged on the FSC page
                // stays staged.
                let path = fsc::config_path();
                let text = fsc::read_config(&path)?;
                let mut change = Map::new();
                change.insert("ui.opacity".into(), json!(v));
                let written = fsc::edit_config(&text, &change)?;
                if written != text {
                    paths::write_atomic(&path, &written)?;
                    self.desk.fsc_values = fsc::config_values(&written)?;
                }
            }
            _ => return Err(Error::other(format!("there is no opacity called `{id}`"))),
        }
        Ok(())
    }

    /// Before a command that may move a member: where each stands.
    pub(super) fn opacity_before(&self, name: &str) -> Option<Before> {
        if !self.settings.opacity.sync || !MOVERS.contains(&name) {
            return None;
        }
        Some(MEMBERS.iter().map(|(id, _)| (*id, self.opacity_of(id))).collect())
    }

    /// After it: when it moved a member that follows, the rest follow it.
    pub(super) fn opacity_after(&mut self, before: Before) {
        let moved = before.iter().find_map(|(id, was)| {
            let now = self.opacity_of(id)?;
            let changed = was.is_none_or(|w| (w - now).abs() > SAME);
            (self.settings.opacity.follows(id) && changed).then_some(now)
        });
        if let Some(v) = moved {
            self.opacity_by_hand(v);
            let _ = self.share_opacity(v);
        }
    }

    /// The opacity the style comes with.
    fn style_opacity(&self) -> f64 {
        crate::settings::style_defaults(&self.settings.style).opacity
    }

    /// An opacity set by hand, other than the style's, is no longer the
    /// style's to change.
    fn opacity_by_hand(&mut self, v: f64) {
        if (v - self.style_opacity()).abs() > SAME {
            self.settings.opacity.by_style = false;
        }
    }

    /// After a change of style: its opacity, where the shared one is the
    /// style's.
    pub(super) fn opacity_to_style(&mut self) -> Result<()> {
        if self.settings.opacity.sync && self.settings.opacity.by_style {
            self.share_opacity(self.style_opacity())?;
        }
        Ok(())
    }

    /// Make `v` the shared opacity and give it to every member that follows.
    fn share_opacity(&mut self, v: f64) -> Result<()> {
        let range = crate::settings::OpacitySync::RANGE;
        let v = v.clamp(range.0, range.1);
        self.settings.opacity.value = v;
        self.settings.save()?;
        let mut app_moved = false;
        for (id, _) in MEMBERS {
            if !self.settings.opacity.follows(id) || !self.opacity_member_here(id) {
                continue;
            }
            if self.opacity_of(id).is_some_and(|now| (now - v).abs() <= SAME) {
                continue;
            }
            self.set_opacity_of(id, v)?;
            app_moved |= *id == "app";
        }
        if app_moved {
            // The app's frosted window is what title bars and hyprtoolkit
            // apps are frosted to.
            self.restyle_hyprtoolkit();
            self.restyle_titlebars();
        }
        Ok(())
    }

    /// `opacity.set`: the switch, the shared value or the style's, and who
    /// follows.
    pub(super) fn opacity_command(&mut self, payload: &Value) -> Result<Option<String>> {
        let was = self.settings.opacity.sync;
        if let Some(on) = payload.get("sync").and_then(Value::as_bool) {
            self.settings.opacity.sync = on;
        }
        if let Some(follow) = payload.get("follow").and_then(Value::as_object) {
            for (id, on) in follow {
                if !MEMBERS.iter().any(|(m, _)| m == id) {
                    return Err(Error::other(format!("there is no opacity called `{id}`")));
                }
                self.settings.opacity.own.retain(|o| o != id);
                if on.as_bool() == Some(false) {
                    self.settings.opacity.own.push(id.clone());
                }
            }
        }
        if let Some(on) = payload.get("byStyle").and_then(Value::as_bool) {
            self.settings.opacity.by_style = on;
        }
        let value = payload.get("value").and_then(Value::as_f64);
        if let Some(v) = value {
            self.opacity_by_hand(v);
        }
        self.settings.save()?;
        if !self.settings.opacity.sync {
            return Ok((was && payload.get("sync").is_some())
                .then(|| "Each opacity is its own again".into()));
        }
        // Turned on, joined, or moved: everyone that follows takes the
        // shared value.
        let shared = &self.settings.opacity;
        let kept = if shared.by_style { self.style_opacity() } else { shared.value };
        self.share_opacity(value.unwrap_or(kept))?;
        Ok((!was).then(|| {
            format!(
                "Every opacity that follows is {:.0}% now, and they move together",
                self.settings.opacity.value * 100.0
            )
        }))
    }

    /// Every opacity as it is, for a theme.
    pub(super) fn worn_opacity(&self) -> crate::preset::ThemeOpacity {
        let shared = &self.settings.opacity;
        crate::preset::ThemeOpacity {
            sync: shared.sync,
            value: shared.value,
            by_style: shared.sync && shared.by_style,
            own: MEMBERS
                .iter()
                .filter(|(id, _)| !shared.follows(id) && self.opacity_member_here(id))
                .filter_map(|(id, _)| Some((id.to_string(), self.opacity_of(id)?)))
                .collect(),
        }
    }

    /// And as a theme has them. Those it does not name follow the shared
    /// one, or, with nothing shared, stay.
    pub(super) fn put_on_opacity(&mut self, o: &crate::preset::ThemeOpacity) -> Result<()> {
        self.settings.opacity.sync = false;
        for (id, _) in MEMBERS {
            if let Some(v) = o.own.get(*id).filter(|_| self.opacity_member_here(id)) {
                self.set_opacity_of(id, v.clamp(0.0, 1.0))?;
            }
        }
        self.settings.opacity.own = MEMBERS
            .iter()
            .map(|(id, _)| id.to_string())
            .filter(|id| o.sync && o.own.contains_key(id))
            .collect();
        self.settings.opacity.sync = o.sync;
        self.settings.opacity.by_style = o.by_style;
        self.settings.save()?;
        if o.sync {
            self.share_opacity(if o.by_style { self.style_opacity() } else { o.value })?;
        }
        Ok(())
    }

    /// The Themes page's card.
    pub(super) fn opacity_view(&self) -> Value {
        json!({
            "sync": self.settings.opacity.sync,
            "value": self.settings.opacity.value,
            "byStyle": self.settings.opacity.by_style,
            "styleValue": self.style_opacity(),
            "members": MEMBERS
                .iter()
                .filter(|(id, _)| self.opacity_member_here(id))
                .map(|(id, label)| json!({
                    "id": id,
                    "label": label,
                    "value": self.opacity_of(id),
                    "follows": !self.settings.opacity.own.iter().any(|o| o == id),
                }))
                .collect::<Vec<_>>(),
        })
    }
}
