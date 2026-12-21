//! Whole-desktop themes: saving one from what is on the desktop, putting
//! one on, and putting back what was there before.
//!
//! Each part goes on through the command its own page uses, so a theme can
//! do nothing a page could not, and a theme file is checked the way a click
//! is. Hyprland's part is shown at once and kept on Save, as on the Look
//! page; the rest is written as it is applied.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::{titlebars_page, Session};
use crate::error::{Error, Result};
use crate::look::{self, Look};
use crate::model::{Borders, LayerEntry, WindowRule};
use crate::preset::{self, Preset, ThemeFonts, ThemeIcons, ThemeTitlebars};
use crate::preset::{ThemeStyle, ThemeToolkits};
use crate::{colors, fonts, icons, paths, toolkit_themes as tt};

/// What a theme replaced, to put back.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Before {
    /// The theme that replaced it.
    theme: String,
    /// The parts it replaced.
    parts: Vec<String>,
    /// Those parts as they were.
    preset: Preset,
    /// Whether the colors were following the wallpaper.
    following: bool,
    /// The look, rules and shaders as the app had them, unsaved edits too.
    /// Gone once the app is closed; the preset's own do then.
    #[serde(skip)]
    exact: Option<Exact>,
}

/// The look and the shaders as the app had them before a theme.
#[derive(Debug, Clone)]
pub(super) struct Exact {
    look: Look,
    rules: Vec<WindowRule>,
    layers: Vec<LayerEntry>,
    borders: Borders,
}

/// Where [`Before`] is kept.
fn before_path() -> std::path::PathBuf {
    paths::app_config_dir().join("before-theme.json")
}

/// What was replaced last, from when the app was last open.
pub(super) fn read_before() -> Option<Before> {
    serde_json::from_str(&std::fs::read_to_string(before_path()).ok()?).ok()
}

/// That a font is missing, and what has it where that is known.
fn missing_font(family: &str) -> String {
    crate::settings::STYLES
        .iter()
        .map(|s| crate::settings::style_defaults(s))
        .find(|d| d.font == family)
        .map_or_else(
            || format!("{family} is not installed"),
            |d| super::toolkits_page::not_installed(&d),
        )
}

impl Session {
    // -----------------------------------------------------------------------
    // What is on the desktop
    // -----------------------------------------------------------------------

    /// The desktop now as a theme, every part it has one for.
    fn worn(&self, name: &str, description: &str) -> Preset {
        let mut p = preset::snapshot(
            name,
            description,
            &self.look,
            &self.live.look,
            &self.live.motion,
            &self.config_curves,
        );
        // A border or shadow color that is the scheme's stays the scheme's.
        if self.colors_applied.is_some() && self.scheme_reaches_hyprland() {
            for key in colors::targets::HYPRLAND_KEYS {
                if !self.look.values.contains_key(key) {
                    p.options.remove(key);
                }
            }
        }
        // The desktop's font is the fonts' part.
        p.options.remove("misc.font_family");
        p.shaders = preset::capture_shaders(&self.config);
        p.style =
            Some(ThemeStyle { style: self.settings.style.clone(), caret: self.settings.caret });
        p.colors = self.worn_colors();
        let home = paths::apps_config_home();
        let now = fonts::read(&home);
        if let (Some(interface), Some(mono)) = (now.interface, now.mono) {
            p.fonts =
                Some(ThemeFonts { interface, mono, by_style: self.settings.font_by_style.clone() });
        }
        p.opacity = Some(self.worn_opacity());
        if crate::bar::installed(&home) {
            let all = serde_json::to_value(&self.settings.bar).unwrap_or_default();
            p.bar = Some(
                preset::BAR_KEYS
                    .iter()
                    .filter_map(|k| Some((k.to_string(), all.get(*k)?.clone())))
                    .collect(),
            );
        }
        if self.titlebars_here() {
            p.titlebars = Some(ThemeTitlebars {
                follow: self.look.bars_style_file.is_some(),
                options: self
                    .look
                    .values
                    .iter()
                    .filter(|(k, _)| look::page_of(k) == "titlebars")
                    .map(|(k, v)| (k.clone(), v.to_json()))
                    .collect(),
            });
        }
        let set = icons::current(&icons::Places::session());
        let worn = ThemeIcons {
            icons: set.icons.first().map(|s| s.value.clone()),
            cursor: set.cursors.first().map(|s| s.value.clone()),
            cursor_size: set.cursor_size,
        };
        p.icons = (worn != ThemeIcons::default()).then_some(worn);
        p.toolkits = self.worn_toolkits();
        p.wallpaper = self.worn_wallpaper();
        p
    }

    /// The colors on the desktop now: the scheme last applied, and the
    /// Colors page's choices when they are what made it.
    fn worn_colors(&self) -> Option<preset::ThemeColors> {
        let scheme = self.colors_applied.clone()?;
        let choices = colors::choices_of(&scheme).or_else(|| {
            // Applied before its choices were kept.
            match (&self.colors_built, colors::follow::following()) {
                (Some(Ok(b)), _) if b.scheme == scheme => {
                    Some(preset::ColorChoices::of(&self.settings.colors))
                }
                // The watcher made it, from the choices it was given.
                (_, Some(following)) => Some(preset::ColorChoices::of(&following)),
                _ => None,
            }
        });
        Some(preset::ThemeColors { scheme, choices })
    }

    /// The wallpaper on screen now: the first monitor's.
    fn worn_wallpaper(&self) -> Option<preset::ThemeWallpaper> {
        let found = match &self.wall_scan {
            Some(scan) if !scan.found.wallpapers.is_empty() => scan.found.clone(),
            _ => colors::wallpaper::detect(),
        };
        let wall = found.for_monitor("")?;
        Some(preset::ThemeWallpaper {
            path: paths::contract(&wall.path),
            fit: self.settings.wallpaper.fit.clone(),
        })
    }

    fn worn_toolkits(&self) -> Option<ThemeToolkits> {
        let scan = self.read_toolkits();
        let qt = &scan.qt_now;
        let kvantum = if qt.base.is_empty() { &qt.theme } else { &qt.base };
        let worn = ThemeToolkits {
            gtk: Some(scan.gtk_now.clone()).filter(|t| !t.is_empty()),
            custard: qt.uses_custard(),
            kvantum: (qt.uses_kvantum() && !kvantum.is_empty()).then(|| kvantum.clone()),
            recolor: !qt.base.is_empty(),
        };
        (worn.gtk.is_some() || worn.custard || worn.kvantum.is_some()).then_some(worn)
    }

    // -----------------------------------------------------------------------
    // Saying what is in one
    // -----------------------------------------------------------------------

    /// A theme's parts, for the page to list with a switch each: the theme
    /// `payload` names, or, with no name, what is on the desktop now.
    pub fn preset_parts(&self, payload: &Value) -> Result<Value> {
        let named = payload.get("name").and_then(Value::as_str).is_some();
        let p = if named { self.preset_named(payload)?.preset.clone() } else { self.worn("", "") };
        Ok(Value::Array(
            preset::PARTS
                .iter()
                .filter(|(id, _)| p.has(id))
                .map(|(id, label)| {
                    let (detail, cannot) = self.part_detail(&p, id);
                    json!({
                        "id": id,
                        "label": label,
                        "detail": detail,
                        // Why it would do nothing here, or empty.
                        "cannot": if named { cannot } else { String::new() },
                        // Kept on Save rather than at once.
                        "onSave": matches!(*id, "look" | "rules" | "shaders" | "titlebars"),
                    })
                })
                .collect(),
        ))
    }

    /// What a part says, in a few words, and why it cannot go on here.
    fn part_detail(&self, p: &Preset, id: &str) -> (String, String) {
        let fine = |s: String| (s, String::new());
        // A size of 0 is whichever there is.
        let font = |f: &fonts::Font| match f.size {
            0 => f.family.clone(),
            size => format!("{} {size}", f.family),
        };
        match id {
            "look" => {
                let of = |key: &str| p.options.get(key).map(Value::to_string);
                let mut said = Vec::new();
                for (key, what) in
                    [("decoration.rounding", "rounding"), ("general.border_size", "border")]
                {
                    if let Some(v) = of(key) {
                        said.push(format!("{what} {v}"));
                    }
                }
                if p.options.get("decoration.blur.enabled") == Some(&json!(false)) {
                    said.push("no blur".into());
                } else if let Some(v) = of("decoration.blur.size") {
                    said.push(format!("blur {v}"));
                }
                fine(said.join(", "))
            }
            "rules" => {
                let n = p.rules.as_ref().map_or(0, Vec::len);
                fine(match n {
                    0 => "None: takes the ones made here away".into(),
                    1 => "1 rule, in place of the ones made here".into(),
                    n => format!("{n} rules, in place of the ones made here"),
                })
            }
            "shaders" => {
                let files = p.shaders.as_ref().map_or(0, |s| s.files.len());
                fine(format!("{files} shader {}", if files == 1 { "file" } else { "files" }))
            }
            "style" => fine(
                p.style.as_ref().map_or(String::new(), |s| super::style::label(&s.style).into()),
            ),
            "colors" => fine(p.colors.as_ref().map_or(String::new(), |c| {
                let from = c.choices.as_ref().is_some_and(|c| c.source == "wallpaper");
                format!("{}{}", c.scheme.name, if from { ", from the wallpaper" } else { "" })
            })),
            "fonts" => p.fonts.as_ref().map_or_else(Default::default, |f| {
                let gone = |f: &fonts::Font| !fonts::installed(&f.family);
                let same = f.interface.family == f.mono.family;
                let (cannot, note) = match (gone(&f.interface), gone(&f.mono)) {
                    (true, true) if same => (missing_font(&f.interface.family), String::new()),
                    (true, true) => (
                        format!("{} and {} are not installed", f.interface.family, f.mono.family),
                        String::new(),
                    ),
                    (true, false) => {
                        (String::new(), format!(" ({} is not installed)", f.interface.family))
                    }
                    (false, true) => {
                        (String::new(), format!(" ({} is not installed)", f.mono.family))
                    }
                    (false, false) => (String::new(), String::new()),
                };
                let said = if f.interface == f.mono {
                    font(&f.interface)
                } else {
                    format!("{} and {}", font(&f.interface), font(&f.mono))
                };
                let follows = if f.by_style.is_empty() { "" } else { ", the style's" };
                (format!("{said}{follows}{note}"), cannot)
            }),
            "opacity" => fine(p.opacity.as_ref().map_or(String::new(), |o| {
                if o.sync {
                    let follows = if o.by_style { ", the style's" } else { "" };
                    format!("{:.0}% everywhere{follows}", o.value * 100.0)
                } else {
                    "Each part its own".into()
                }
            })),
            "bar" => {
                let of = |k: &str| p.bar.as_ref().and_then(|b| b.get(k));
                let said = format!(
                    "{}, {} px, {} things on it",
                    of("position").and_then(Value::as_str).unwrap_or("top"),
                    of("height").and_then(Value::as_u64).unwrap_or(0),
                    of("modules").and_then(Value::as_array).map_or(0, Vec::len),
                );
                let here = crate::bar::installed(&paths::apps_config_home());
                (said, if here { "" } else { "hyprcustard's bar is not set up" }.into())
            }
            "titlebars" => {
                let follow = p.titlebars.as_ref().is_some_and(|t| t.follow);
                let here = self.titlebars_here();
                (
                    if follow { "In the style" } else { "Their own colors and size" }.into(),
                    if here { "" } else { "CustardBars is not loaded" }.into(),
                )
            }
            "icons" => {
                let i = p.icons.clone().unwrap_or_default();
                let places = icons::Places::session();
                let missing = |known: bool, name: &Option<String>| {
                    name.as_ref().filter(|_| !known).map(|n| format!("{n} is not installed"))
                };
                let (has_icons, has_cursor) = self.have_icons(&places, &i);
                let gone: Vec<String> =
                    [missing(has_icons, &i.icons), missing(has_cursor, &i.cursor)]
                        .into_iter()
                        .flatten()
                        .collect();
                let wanted = [&i.icons, &i.cursor].into_iter().flatten().count();
                let said = [i.icons, i.cursor].into_iter().flatten().collect::<Vec<_>>().join(", ");
                if gone.len() == wanted {
                    (said, gone.join(", "))
                } else {
                    let note =
                        if gone.is_empty() { String::new() } else { format!(" ({})", gone[0]) };
                    fine(format!("{said}{note}"))
                }
            }
            "toolkits" => {
                let t = p.toolkits.clone().unwrap_or_default();
                let mut said = Vec::new();
                said.extend(t.gtk.map(|g| format!("GTK: {g}")));
                if t.custard {
                    said.push("Qt: Custard".into());
                } else {
                    said.extend(t.kvantum.map(|k| format!("Qt: {k}")));
                }
                fine(said.join(", "))
            }
            "wallpaper" => p.wallpaper.as_ref().map_or_else(Default::default, |w| {
                let path = paths::expand(&w.path);
                let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let cannot = if path.exists() { "" } else { "The file is not on this machine" };
                (name, cannot.into())
            }),
            _ => Default::default(),
        }
    }

    /// Whether the icon and the cursor theme are on this machine.
    fn have_icons(&self, places: &icons::Places, i: &ThemeIcons) -> (bool, bool) {
        let has_icons =
            i.icons.as_ref().is_some_and(|n| icons::icon_themes(places).iter().any(|t| t.id == *n));
        let has_cursor = i
            .cursor
            .as_ref()
            .is_some_and(|n| icons::cursor_themes(places).iter().any(|t| t.id == *n));
        (has_icons, has_cursor)
    }

    pub(super) fn titlebars_here(&self) -> bool {
        self.live.bars_loaded
            || self.look.bars_style_file.is_some()
            || self.look.values.keys().any(|k| look::page_of(k) == "titlebars")
    }

    // -----------------------------------------------------------------------
    // Saving
    // -----------------------------------------------------------------------

    /// Save what is on the desktop as a theme: a new one, or, given the
    /// `file` of one of the user's, over that one in place. `parts` picks
    /// what goes in; without it, everything does.
    pub(super) fn save_preset(&mut self, payload: &Value) -> Result<Option<String>> {
        let updating = payload
            .get("file")
            .and_then(Value::as_str)
            .filter(|f| !f.is_empty())
            .map(|_| self.preset_named(payload).cloned())
            .transpose()?;
        let given = |key: &str| payload.get(key).and_then(Value::as_str).map(str::to_string);
        let (name, description) = match &updating {
            Some(old) => (
                old.preset.name.clone(),
                given("description").unwrap_or_else(|| old.preset.description.clone()),
            ),
            None => (given("name").unwrap_or_default(), given("description").unwrap_or_default()),
        };
        if updating.as_ref().is_some_and(|e| e.path.is_none()) {
            return Err(Error::other("built-in themes cannot be changed; save a copy instead"));
        }
        if updating.is_none()
            && self.presets.iter().any(|e| e.path.is_none() && e.preset.name == name.trim())
        {
            return Err(Error::other(format!("{name} is a built-in theme's name")));
        }
        let mut p = self.worn(&name, &description);
        let mut left_out = Vec::new();
        if let Some(parts) = parts_of(payload)? {
            for (id, label) in preset::PARTS {
                if parts.iter().any(|x| x == id) && !p.has(id) {
                    left_out.push(label.to_lowercase());
                }
            }
            p.keep(&parts);
        }
        if !preset::PARTS.iter().any(|(id, _)| p.has(id)) {
            return Err(Error::other("a theme needs at least one part"));
        }
        let path = match updating.and_then(|e| e.path) {
            Some(path) => {
                let text = serde_json::to_string_pretty(&p)?;
                paths::write_atomic(&path, &format!("{text}\n"))?;
                path
            }
            None => {
                let replace = payload.get("replace").and_then(Value::as_bool).unwrap_or(false);
                preset::save_into(&preset::dir(), &p, replace)?
            }
        };
        self.rescan_presets();
        let mut msg = format!("Saved the theme {} to {}", p.name, paths::contract(&path));
        if !left_out.is_empty() {
            msg.push_str(&format!(". There was nothing to save for: {}", left_out.join(", ")));
        }
        Ok(Some(msg))
    }

    // -----------------------------------------------------------------------
    // Applying
    // -----------------------------------------------------------------------

    /// Put a theme on: the parts asked for, or all it has.
    pub(super) fn apply_preset(&mut self, payload: &Value) -> Result<Option<String>> {
        let entry = self.preset_named(payload)?.clone();
        let mut theme = entry.preset;
        if let Some(parts) = parts_of(payload)? {
            theme.keep(&parts);
        }
        let parts: Vec<String> =
            preset::PARTS.iter().map(|(id, _)| id.to_string()).filter(|id| theme.has(id)).collect();
        if parts.is_empty() {
            return Err(Error::other("nothing of the theme was picked"));
        }

        // Asked before anything is touched, so a refusal changes nothing.
        let on_conflict = match payload.get("onConflict").and_then(Value::as_str) {
            Some("replace") => preset::OnConflict::Replace,
            Some("keep_both") => preset::OnConflict::KeepBoth,
            _ => {
                let dir = paths::expand(&self.config.shader_dir);
                let conflicts = theme
                    .shaders
                    .as_ref()
                    .map_or_else(Vec::new, |s| preset::shader_conflicts(s, &dir));
                if !conflicts.is_empty() {
                    return Err(Error::other(format!(
                        "{} would change shaders you already have ({}) — say whether to \
                         replace them or keep both",
                        theme.name,
                        conflicts.join(", ")
                    )));
                }
                preset::OnConflict::Replace
            }
        };

        let mut was = self.worn(&theme.name, "");
        was.keep(&parts);
        // The page's own choices, even where the scheme came from others.
        if let Some(c) = was.colors.as_mut() {
            c.choices = Some(preset::ColorChoices::of(&self.settings.colors));
        }
        let before = Before {
            theme: theme.name.clone(),
            parts,
            preset: was,
            following: colors::follow::following().is_some(),
            exact: Some(Exact {
                look: self.look.clone(),
                rules: self.config.rules.clone(),
                layers: self.config.layers.clone(),
                borders: self.config.borders.clone(),
            }),
        };
        paths::write_atomic(&before_path(), &serde_json::to_string_pretty(&before)?)?;
        self.before_theme = Some(before);

        let (notes, problems) = self.put_on(&theme, on_conflict)?;
        let mut msg = format!("Applied {}", theme.name);
        if self.dirty() {
            msg.push_str(" — Save to keep its windows' part");
        }
        Ok(Some(with_notes(msg, &notes, &problems)))
    }

    /// Put back what the theme applied last replaced.
    pub(super) fn undo_preset(&mut self) -> Result<Option<String>> {
        let before = self
            .before_theme
            .clone()
            .ok_or_else(|| Error::other("there is nothing to put back"))?;
        let has = |id: &str| before.parts.iter().any(|p| p == id);
        let (notes, problems) = self.put_on(&before.preset, preset::OnConflict::Replace)?;
        if let Some(Exact { look, rules, layers, borders }) = &before.exact {
            // As it was, rather than as a theme says it.
            if has("look") || has("rules") || has("titlebars") {
                let mut back = self.look.clone();
                if has("look") {
                    back.curves = look.curves.clone();
                    back.animations = look.animations.clone();
                    back.keep_values = look.keep_values.clone();
                    back.keep_animations = look.keep_animations.clone();
                }
                if has("rules") {
                    back.rules = look.rules.clone();
                }
                if has("titlebars") {
                    back.bars_style_file = look.bars_style_file.clone();
                }
                let part = |k: &str| {
                    let bars = look::page_of(k) == "titlebars";
                    (bars && has("titlebars")) || (preset::themed(k) && has("look"))
                };
                back.values.retain(|k, _| !part(k));
                let own = look.values.iter().filter(|(k, _)| part(k));
                back.values.extend(own.map(|(k, v)| (k.clone(), v.clone())));
                self.look = back;
            }
            if has("shaders") {
                self.config.rules = rules.clone();
                self.config.layers = layers.clone();
                self.config.borders = borders.clone();
            }
            if self.look_is_live() {
                self.resync_look()?;
            }
        }
        let mut problems = problems;
        if has("colors") && before.following && colors::follow::following().is_none() {
            if let Err(e) = self.start_following() {
                problems.push(format!("following the wallpaper ({e})"));
            }
        }
        self.before_theme = None;
        let path = before_path();
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
        }
        let mut msg = format!("Put back what {} replaced", before.theme);
        if self.dirty() {
            msg.push_str(" — Save to keep it");
        }
        Ok(Some(with_notes(msg, &notes, &problems)))
    }

    /// Put each part `theme` has on the desktop. One that fails is said and
    /// does not stop the others.
    fn put_on(
        &mut self,
        theme: &Preset,
        on_conflict: preset::OnConflict,
    ) -> Result<(Vec<String>, Vec<String>)> {
        let mut notes = Vec::new();
        let mut problems = Vec::new();

        // The shaders first: they write files, and can fail, and a failure
        // should leave the look as it was too.
        if let Some(setup) = &theme.shaders {
            let dir = paths::expand(&self.config.shader_dir);
            let keep = self.settings.backups_to_keep;
            let put = preset::install_shaders(setup, &dir, &theme.name, on_conflict, keep)?;
            self.config.rules = put.rules;
            self.config.layers = put.layers;
            self.config.borders = put.borders;
            notes.extend(put.notes);
            self.rescan_shaders();
        }
        self.put_on_look(theme, &mut problems)?;

        // Whatever follows the style goes to the theme's; what keeps its own
        // is left in it.
        if let Some(s) = &theme.style {
            let mut settings = serde_json::to_value(&self.settings)?;
            settings["style"] = json!(s.style);
            settings["caret"] = json!(s.caret);
            if crate::settings::STYLES.contains(&s.style.as_str()) {
                let before = self.style_before("style.set");
                self.run_command("settings.update", &json!({ "settings": settings }))?;
                if let Some(before) = before {
                    problems.extend(self.style_after(before));
                }
            } else {
                problems.push(format!("its style, {}, which this version does not have", s.style));
            }
        }
        if let Some(c) = &theme.colors {
            if let Err(e) = self.apply_theme_colors(c) {
                problems.push(format!("its colors ({e})"));
            }
        }
        if let Some(f) = &theme.fonts {
            if let Err(e) = self.put_on_fonts(f, &mut problems) {
                problems.push(format!("its fonts ({e})"));
            }
        }
        if let Some(t) = &theme.toolkits {
            self.put_on_toolkits(t, &mut problems);
        }
        if let Some(o) = &theme.opacity {
            if let Err(e) = self.put_on_opacity(o) {
                problems.push(format!("its opacity ({e})"));
            }
        }
        if let Some(b) = &theme.bar {
            let mut known: Map<String, Value> = b
                .iter()
                .filter(|(k, _)| preset::BAR_KEYS.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            // A theme from 0.36 or before names its reading the old way.
            if let (false, Some(m)) = (known.contains_key("stat"), known.get("modules")) {
                let modules: Vec<String> = serde_json::from_value(m.clone()).unwrap_or_default();
                let was = b.get("system_stat").and_then(Value::as_str);
                let stat = crate::bar::old_stat(&modules, was).unwrap_or_else(|| "none".into());
                known.insert("stat".into(), json!(stat));
            }
            if !crate::bar::installed(&paths::apps_config_home()) {
                problems.push("the bar's layout: hyprcustard's bar is not set up".into());
            } else if let Err(e) = self.run_command("bar.set", &Value::Object(known)) {
                problems.push(format!("the bar's layout ({e})"));
            }
        }
        if let Some(i) = &theme.icons {
            self.put_on_icons(i, &mut problems);
        }
        if let Some(w) = &theme.wallpaper {
            let path = paths::expand(&w.path);
            if path.exists() {
                if !w.fit.is_empty() && w.fit != self.settings.wallpaper.fit {
                    self.settings.wallpaper.fit = w.fit.clone();
                    self.settings.save()?;
                }
                // The window puts it up, on a thread.
                self.theme_wallpaper = Some(json!({
                    "path": path.to_string_lossy(),
                    "keepColors": theme.colors.is_some(),
                }));
            } else {
                problems.push(format!("its wallpaper, {}, which is not on this machine", w.path));
            }
        }
        Ok((notes, problems))
    }

    /// Hyprland's parts: the windows, the rules and the title bars.
    fn put_on_look(&mut self, theme: &Preset, problems: &mut Vec<String>) -> Result<()> {
        if !(theme.has("look") || theme.has("rules") || theme.has("titlebars")) {
            return Ok(());
        }
        let mut next = self.look.clone();
        if theme.has("look") {
            let (look, bad) = preset::to_look(theme, &self.look, &self.live.motion);
            problems.extend(bad);
            // The desktop's font is the fonts' part.
            let font = self.look.values.get("misc.font_family").cloned();
            next = look;
            if let Some(font) = font {
                next.values.insert("misc.font_family".into(), font);
            }
            // Which of their own lines they keep is about their file, not
            // the theme, so it stays.
            next.keep_values = std::mem::take(&mut self.look.keep_values);
            next.keep_animations = std::mem::take(&mut self.look.keep_animations);
        } else if let Some(rules) = &theme.rules {
            // Checked, since a theme is a file anyone could have written.
            next.rules.clear();
            for r in rules {
                match crate::rules::checked(r) {
                    Ok(r) => next.rules.push(r),
                    Err(e) => problems.push(e.to_string()),
                }
            }
        }
        if theme.has("rules") {
            // A move not yet saved is called off, so its original stays
            // where it is.
            self.moves.clear();
        }
        if let Some(t) = &theme.titlebars {
            if self.titlebars_here() {
                next.values.retain(|k, _| look::page_of(k) != "titlebars");
                for (key, value) in &t.options {
                    match look::find(key).filter(|_| look::page_of(key) == "titlebars") {
                        Some(o) => match look::parse(o, value) {
                            Ok(v) => {
                                next.values.insert(key.clone(), v);
                            }
                            Err(e) => problems.push(e.to_string()),
                        },
                        None => problems.push(format!("{key} is not a title bar option")),
                    }
                }
                next.bars_style_file = t.follow.then(|| titlebars_page::style_file(&self.settings));
            } else {
                problems.push("title bars: CustardBars is not loaded".into());
            }
        }
        self.look = next;
        if self.look_is_live() {
            self.resync_look()?;
        }
        Ok(())
    }

    /// Put a theme's colors on the desktop, and its choices on the Colors
    /// page. Following the wallpaper goes on only if the theme's colors came
    /// from one; otherwise it stops, as it does when applying on the page.
    fn apply_theme_colors(&mut self, theme: &preset::ThemeColors) -> Result<()> {
        let choices = match &theme.choices {
            Some(c) => c.over(&self.settings.colors),
            None => self.settings.colors.clone(),
        };
        self.apply_scheme(&theme.scheme, &choices)?;
        if theme.choices.is_some() {
            colors::keep_choices(&theme.scheme, &choices)?;
        }
        if choices != self.settings.colors {
            self.settings.colors = choices;
            self.settings.save()?;
            self.colors_built = None;
        }
        if let Some(following) = colors::follow::following() {
            if self.settings.colors.source == "wallpaper" && theme.choices.is_some() {
                colors::follow::write_snapshot(&colors::ColorSettings {
                    start_with: following.start_with,
                    ..self.settings.colors.clone()
                })?;
            } else {
                self.stop_following()?;
            }
        }
        Ok(())
    }

    /// The theme's fonts, each where it is installed and what there was
    /// where not.
    fn put_on_fonts(&mut self, f: &ThemeFonts, problems: &mut Vec<String>) -> Result<()> {
        let now = fonts::read(&paths::apps_config_home());
        let own = crate::settings::style_defaults(&self.settings.style).font;
        let mut by_style = Vec::new();
        let mut missing: Vec<String> = Vec::new();
        let mut pick = |key: &str, want: &fonts::Font, have: Option<fonts::Font>| {
            let follows = f.by_style.iter().any(|k| k == key);
            let family = if follows { own } else { want.family.as_str() };
            if fonts::installed(family) {
                if follows {
                    by_style.push(key.to_string());
                }
                let size = match want.size {
                    0 => have.map_or(10, |h| h.size),
                    size => size,
                };
                return Some(fonts::Font { family: family.to_string(), size });
            }
            let said = missing_font(family);
            if !missing.contains(&said) {
                missing.push(said);
            }
            have
        };
        let ui = pick("interface", &f.interface, now.interface);
        let mono = pick("mono", &f.mono, now.mono);
        problems.extend(missing.into_iter().map(|m| format!("its font: {m}")));
        let (Some(ui), Some(mono)) = (ui, mono) else { return Ok(()) };
        self.run_command(
            "toolkits.fonts",
            &json!({
                "interface": ui, "mono": mono, "desktop": now.desktop, "byStyle": by_style,
            }),
        )?;
        Ok(())
    }

    fn put_on_toolkits(&mut self, t: &ThemeToolkits, problems: &mut Vec<String>) {
        let scan = self.read_toolkits();
        if let Some(gtk) = t.gtk.as_ref().filter(|g| **g != scan.gtk_now) {
            if !scan.gtk.iter().any(|x| x.id == *gtk) {
                problems.push(format!("the GTK theme {gtk}, which is not installed"));
            } else if let Err(e) = self.run_command("toolkits.useGtk", &json!({ "theme": gtk })) {
                problems.push(format!("the GTK theme {gtk} ({e})"));
            }
        }
        if t.custard {
            if !scan.qt_now.uses_custard() {
                if !super::toolkits_page::installed().custard {
                    problems.push("Qt apps' style: Custard is not installed".into());
                } else if let Err(e) = self.run_command("toolkits.useCustard", &json!({})) {
                    problems.push(format!("Qt apps' style ({e})"));
                }
            }
        } else if let Some(k) = &t.kvantum {
            let home = paths::apps_config_home();
            let desk = colors::toolkits::Desktop::read(&home);
            let known = tt::kvantum_themes(&home, &desk).iter().any(|x| x.id == *k);
            if !known {
                problems.push(format!("the Kvantum theme {k}, which is not installed"));
            } else if let Err(e) = self
                .run_command("toolkits.useKvantum", &json!({ "theme": k, "recolor": t.recolor }))
            {
                problems.push(format!("the Kvantum theme {k} ({e})"));
            }
        }
    }

    fn put_on_icons(&mut self, i: &ThemeIcons, problems: &mut Vec<String>) {
        let places = icons::Places::session();
        let set = icons::current(&places);
        let (has_icons, has_cursor) = self.have_icons(&places, i);
        if let Some(name) = &i.icons {
            if set.icons.first().is_some_and(|s| s.value == *name) {
                // Already worn.
            } else if !has_icons {
                problems.push(format!("the icon theme {name}, which is not installed"));
            } else if let Err(e) = self.run_command("icons.setIcons", &json!({ "theme": name })) {
                problems.push(format!("the icon theme {name} ({e})"));
            }
        }
        if let Some(name) = &i.cursor {
            let size = i.cursor_size.or(set.cursor_size).unwrap_or(24).clamp(8, 256);
            let same = set.cursors.first().is_some_and(|s| s.value == *name);
            if same && set.cursor_size == Some(size) {
                // Already worn.
            } else if !has_cursor {
                problems.push(format!("the cursor {name}, which is not installed"));
            } else if let Err(e) =
                self.run_command("icons.setCursor", &json!({ "theme": name, "size": size }))
            {
                problems.push(format!("the cursor {name} ({e})"));
            }
        }
    }

    /// What replaced what, for the page's way back.
    pub(super) fn before_theme_view(&self) -> Value {
        self.before_theme.as_ref().map_or(Value::Null, |b| json!({ "theme": b.theme }))
    }
}

/// The part ids in a payload, checked; `None` when it names none.
fn parts_of(payload: &Value) -> Result<Option<Vec<String>>> {
    let Some(list) = payload.get("parts").and_then(Value::as_array) else { return Ok(None) };
    let ids: Vec<String> = list.iter().filter_map(Value::as_str).map(str::to_string).collect();
    match ids.iter().find(|id| !preset::PARTS.iter().any(|(p, _)| p == id)) {
        Some(odd) => Err(Error::other(format!("a theme has no part called `{odd}`"))),
        None => Ok(Some(ids)),
    }
}

fn with_notes(mut msg: String, notes: &[String], problems: &[String]) -> String {
    if !notes.is_empty() {
        msg.push_str(&format!(" ({})", notes.join("; ")));
    }
    if !problems.is_empty() {
        msg.push_str(&format!(". Left out: {}", problems.join("; ")));
    }
    msg
}
