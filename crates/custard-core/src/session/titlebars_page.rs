//! The Title bars page's half of the session: CustardBars' buttons, whether
//! the plugin is there, and what the preview should draw.
//!
//! The bar's options are look options (see [`crate::look`]) and go through
//! `look.set` like the Look page's. Only the buttons are kept here, in the
//! look block too, and they reach the desktop only when the saved file is
//! read again: the plugin cannot drop a button it has been given until then.

use serde_json::{json, Value};

use super::Session;
use crate::error::{Error, Result};
use crate::look::{self, LookValue};
use crate::titlebars::{self, Button};
use crate::{hyprpm, paths, preview};

/// The style file the block loads, beside the config.
pub(super) fn style_file(settings: &crate::settings::Settings) -> String {
    let path = settings.resolved_config_path();
    path.with_file_name(titlebars::STYLE_FILE).to_string_lossy().into_owned()
}

impl Session {
    /// The page's state.
    pub(super) fn titlebars_view(&self) -> Value {
        let so = hyprpm::plugin_so(titlebars::PLUGIN);
        json!({
            "loaded": self.live.bars_loaded,
            "hyprpmAtLogin": self.hyprpm_at_login,
            // The look block's own hyprpm reload: set here, and saved.
            "loadAtLogin": self.look.hyprpm_reload,
            "loadAtLoginSaved": self.saved_look.hyprpm_reload,
            // The color scheme sets the bar's colors, unless they are set here.
            "schemeColors": self.colors_applied.is_some() && self.scheme_reaches_hyprland(),
            // And its line comes after the look block, so it wins.
            "schemeWins": self.colors_applied.is_some() && self.scheme_comes_later(),
            // Title bars in the app's style, and on floating windows only.
            "follow": self.look.bars_style_file.is_some(),
            "followSaved": self.saved_look.bars_style_file.is_some(),
            "style": self.app_look().style,
            "styleFile": paths::contract(
                &self.settings.resolved_config_path().with_file_name(titlebars::STYLE_FILE),
            ),
            // Bars on floating windows only: the plugin's default.
            "floatingOnly": floating_only(&self.look),
            "floatingOnlySaved": floating_only(&self.saved_look),
            // hyprbars, which the app used before, still loaded or enabled:
            // its bars would be drawn over these.
            "oldLoaded": self.live.old_bars_loaded,
            "oldEnabled": hyprpm::list()
                .map(|l| l.iter().any(|p| p.name == titlebars::OLD_PLUGIN && p.enabled))
                .unwrap_or(false),
            "oldName": titlebars::OLD_PLUGIN,
            "built": so.is_some(),
            "soPath": so.map(|p| paths::contract(&p)).unwrap_or_default(),
            "buttons": self.look.bar_buttons
                .as_ref()
                .map(|b| b.iter().map(Button::to_json).collect::<Vec<_>>()),
            "buttonsChanged": self.look.bar_buttons != self.saved_look.bar_buttons,
            "hand": self.config_buttons.iter().map(|h| h.view()).collect::<Vec<_>>(),
            "actions": titlebars::ACTIONS
                .iter()
                .map(|(id, label, command)| json!({ "id": id, "label": label, "command": command }))
                .collect::<Vec<_>>(),
            "previewPath": titlebars::PREVIEW,
            "pluginName": titlebars::PLUGIN,
            "repoUrl": titlebars::REPO_URL,
            "repoName": titlebars::REPO_NAME,
        })
    }

    pub(super) fn titlebars_command(
        &mut self,
        name: &str,
        payload: &Value,
    ) -> Result<Option<String>> {
        let index = || -> Result<usize> {
            let i = payload.get("index").and_then(Value::as_u64).unwrap_or(u64::MAX) as usize;
            match &self.look.bar_buttons {
                Some(b) if i < b.len() => Ok(i),
                _ => Err(Error::other("that button is not there any more")),
            }
        };
        match name {
            "bars.startButtons" => {
                // The style's own three, when the bars are in the app's style.
                let from_style = payload.get("fromStyle").and_then(Value::as_bool) == Some(true);
                self.look.bar_buttons = Some(if from_style {
                    titlebars::styled(&self.app_look(), titlebars::Marks::install().as_ref()).1
                } else {
                    titlebars::starter()
                });
                Ok(None)
            }
            "bars.takeTheirs" => {
                let theirs: Vec<Button> =
                    self.config_buttons.iter().filter_map(|h| h.button.clone()).collect();
                if theirs.is_empty() {
                    return Err(Error::other(
                        "none of your buttons is written in a way the app can read",
                    ));
                }
                let n = theirs.len();
                let unread = self.config_buttons.len() - n;
                self.look.bar_buttons = Some(theirs);
                Ok(Some(if unread == 0 {
                    "Your buttons are here now. Save comments out your own lines".to_string()
                } else {
                    format!(
                        "Brought {n} here. {unread} could not be read and will be commented out \
                         with the rest on Save — add it again here"
                    )
                }))
            }
            "bars.loadAtLogin" => {
                self.look.hyprpm_reload =
                    payload.get("on").and_then(Value::as_bool).unwrap_or(true);
                Ok(None)
            }
            "bars.follow" => {
                let on = payload.get("on").and_then(Value::as_bool).unwrap_or(true);
                self.look.bars_style_file = on.then(|| style_file(&self.settings));
                Ok(None)
            }
            "bars.floatingOnly" => {
                // An option of the plugin's, on by default: only off is
                // written.
                let on = payload.get("on").and_then(Value::as_bool).unwrap_or(true);
                let key = titlebars::FLOATING_ONLY;
                let value = LookValue::Bool(on);
                if self.live.bars_loaded {
                    look::apply_live(&[(key, &value)])?;
                    self.live.look.insert(key.to_string(), value.clone());
                }
                if on {
                    self.look.values.remove(key);
                } else {
                    self.look.values.insert(key.to_string(), value);
                }
                Ok(None)
            }
            "bars.leaveButtons" => {
                self.look.bar_buttons = None;
                Ok(None)
            }
            "bars.addButton" => {
                self.look.bar_buttons.get_or_insert_with(Vec::new).push(Button {
                    bg: "#ff808080".into(),
                    fg: "#ff1e1e1e".into(),
                    icon: "•".into(),
                    action: String::new(),
                    ..titlebars::starter().remove(0)
                });
                Ok(None)
            }
            "bars.setButton" => {
                let i = index()?;
                let b = Button::from_json(payload.get("button").unwrap_or(&Value::Null))?;
                if let Some(list) = &mut self.look.bar_buttons {
                    list[i] = b;
                }
                Ok(None)
            }
            "bars.removeButton" => {
                let i = index()?;
                if let Some(list) = &mut self.look.bar_buttons {
                    list.remove(i);
                }
                Ok(None)
            }
            "bars.moveButton" => {
                let i = index()?;
                let delta = payload.get("delta").and_then(Value::as_i64).unwrap_or(0);
                if let Some(list) = &mut self.look.bar_buttons {
                    super::move_item(list, i, delta);
                }
                Ok(None)
            }
            _ => Err(Error::other(format!("unknown command {name}"))),
        }
    }

    /// The CustardBars Lua the preview runs: every option with a value to show
    /// and the buttons, as the desktop would have them after a save. It
    /// leaves out "floating windows only": the preview's windows are tiled,
    /// and are there to show the bar.
    ///
    /// An option's value is the one set here, else the running plugin's,
    /// else the color scheme's, when the colors file is loaded by the
    /// config, else the one in the user's own `hl.config`; one with none of
    /// those is left to the plugin's default. The buttons are the app's, or the
    /// user's own while the app sets none.
    pub(crate) fn titlebars_preview_lua(&self) -> String {
        // In the app's style, the style's values come under the ones set
        // here and over everything else, and the colors file leaves the
        // bar's colors to it.
        let styled = self
            .look
            .bars_style_file
            .as_ref()
            .map(|_| titlebars::styled(&self.app_look(), titlebars::Marks::install().as_ref()));
        let from_style = |key: &str| {
            styled
                .as_ref()
                .and_then(|(v, _)| v.iter().find(|(k, _)| *k == key))
                .map(|(_, v)| v.clone())
        };
        let scheme: Vec<(&str, LookValue)> = match &self.colors_applied {
            _ if styled.is_some() => Vec::new(),
            Some(s) if self.scheme_reaches_hyprland() => {
                crate::colors::targets::title_bar_colors(s).into_iter().collect()
            }
            _ => Vec::new(),
        };
        let from_scheme =
            |key: &str| scheme.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone());
        // On the desktop the later of the two wins; see `scheme_comes_later`.
        let scheme_first = self.scheme_comes_later();
        let mut values: Vec<(&str, LookValue)> = Vec::new();
        for o in look::OPTIONS.iter().filter(|o| o.group.page() == "titlebars") {
            let value = scheme_first
                .then(|| from_scheme(o.key))
                .flatten()
                .or_else(|| self.look.values.get(o.key).cloned())
                .or_else(|| from_style(o.key))
                .or_else(|| {
                    self.live.bars_loaded.then(|| self.live.look.get(o.key).cloned()).flatten()
                })
                .or_else(|| from_scheme(o.key))
                .or_else(|| {
                    self.config_values.iter().rev().find(|h| h.key == o.key).and_then(|h| {
                        let v = crate::rules::literal_table_json(&h.text)?;
                        let v = v.as_object()?.values().next()?.clone();
                        look::parse(o, &v).ok()
                    })
                });
            if let Some(v) = value {
                values.push((o.key, v));
            }
        }
        let buttons: Vec<Button> = match (&self.look.bar_buttons, styled) {
            (Some(b), _) => b.clone(),
            (None, Some((_, b))) => b,
            (None, None) => self.config_buttons.iter().filter_map(|h| h.button.clone()).collect(),
        };
        let refs: Vec<(&str, &LookValue)> = values.iter().map(|(k, v)| (*k, v)).collect();
        let mut lua = titlebars::preview_lua(&refs, &buttons);
        // What the style asks of the windows too; the preview's are tiled.
        let style = self.app_look().style;
        let rule = self.look.bars_style_file.as_ref().and_then(|_| titlebars::style_rule(&style));
        if let Some(rule) = rule {
            lua.push_str(&format!("hl.window_rule({{ match = {{ class = \".*\" }}, {rule} }})\n"));
        }
        lua
    }

    /// Whether the line loading the colors file comes after the look block
    /// in hyprland.lua, so the scheme's title bar colors win over the ones
    /// set here. With no look block yet, Save adds it at the end, after.
    pub(super) fn scheme_comes_later(&self) -> bool {
        if !self.scheme_reaches_hyprland() {
            return false;
        }
        let Ok(text) = crate::paths::read_to_string(&self.settings.resolved_config_path()) else {
            return false;
        };
        let Some(block) = text.find(look::MARKERS.begin) else { return false };
        let code = crate::import::strip_comments(&crate::rules::outside_blocks(&text));
        code.rfind("hyprcustard-colors.lua").is_some_and(|at| at > block)
    }

    /// Whether the applied color scheme reaches Hyprland: its target is on,
    /// and the config loads the colors file.
    pub(super) fn scheme_reaches_hyprland(&self) -> bool {
        !self.settings.colors.off.iter().any(|o| o == "hyprland")
            && self.desk.targets.iter().any(|t| t.id == "hyprland" && t.wired)
    }

    /// Describe a title bars preview.
    pub(super) fn titlebars_preview_request(
        &self,
        size: (u32, u32),
        background: u32,
        desktop_backdrop: bool,
    ) -> Result<preview::Request> {
        let plugin_so = hyprpm::plugin_so(titlebars::PLUGIN).ok_or_else(|| {
            Error::other(
                "could not find CustardBars.so — install CustardBars from the Plugins page first",
            )
        })?;
        Ok(preview::Request {
            original: std::path::PathBuf::from("titlebars.lua"),
            source: self.titlebars_preview_lua(),
            is_animation: false,
            is_motion_driven: false,
            plugin_so,
            size,
            hold_secs: 0.0,
            background,
            desktop_backdrop,
            bars: true,
        })
    }
}

/// Whether `look` keeps bars to floating windows: unless it turns the
/// plugin's option off.
fn floating_only(look: &look::Look) -> bool {
    look.values.get(titlebars::FLOATING_ONLY) != Some(&LookValue::Bool(false))
}
