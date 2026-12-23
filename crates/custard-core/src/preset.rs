//! Themes: the whole desktop's look, saved under a name and put back with
//! one click: Hyprland's look and animations, the style everything is drawn
//! in, colors, fonts, opacity, the bar, title bars, icons, GTK and Qt
//! themes, shaders, rules and the wallpaper.
//!
//! A theme holds parts ([`PARTS`]), each whole: applying one makes that part
//! what the theme says, whatever was there, and a part it does not have is
//! left alone. The user picks which of them go in, and which are applied.
//!
//! What belongs to a machine or to habits stays out: monitors, commands and
//! the apps buttons open, keys, input, whether the bar serves notifications.
//! Title bar buttons are among them, since they run commands: a theme may
//! come from anyone, and nothing in one is ever run.
//!
//! Themes are JSON files in `~/.config/hyprcustard/hypr-themes/`, one per
//! theme, readable and shareable as they are. Values take the same shapes the
//! Look page uses, and colors may be written either `#aarrggbb` or
//! Hyprland's `rgba(rrggbbaa)`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::look::{self, Look, LookValue};
use crate::model::{Borders, Config, LayerEntry, ShaderRef, TagValue, WindowRule};
use crate::motion::{self, AnimSetting, LiveMotion, Points};
use crate::paths;

/// The format version written into each file.
pub const FORMAT: u32 = 2;

/// What a theme can hold, by id, with what the page calls it, in the order
/// they are shown and applied.
pub const PARTS: &[(&str, &str)] = &[
    ("look", "Windows: borders, gaps, blur, shadows and animations"),
    ("rules", "Window and layer rules"),
    ("shaders", "Shaders"),
    ("style", "Style"),
    ("colors", "Colors"),
    ("fonts", "Fonts"),
    ("opacity", "Opacity"),
    ("bar", "The bar's layout"),
    ("titlebars", "Title bars"),
    ("icons", "Icons and cursor"),
    ("toolkits", "GTK and Qt themes"),
    ("wallpaper", "Wallpaper"),
];

/// The bar's settings a theme holds: how it looks and what is on it. The
/// rest is the machine's (monitors, commands, the player) or its user's
/// habits (the clock's format, workspace labels, notifications).
pub const BAR_KEYS: &[&str] = &[
    "position",
    "height",
    "edge_margin",
    "side_margin",
    "window_gap",
    "font_size",
    "icons",
    "modules",
    "volume_tiger",
    "stat",
    "mode",
    "notify_position",
    "notify_width",
    "menu_position",
    "menu_margin",
    "launcher_width",
    "launcher_rows",
    "launcher_icons",
    "launcher_layout",
    "launcher_grid_rows",
    "launcher_icon_size",
    "power_layout",
    "power_icons",
];

/// The style side of a theme.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeStyle {
    /// One of [`crate::settings::STYLES`].
    pub style: String,
    /// Whether text fields' carets are drawn in it.
    #[serde(default)]
    pub caret: bool,
}

/// The fonts side of a theme.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeFonts {
    /// Window text.
    pub interface: crate::fonts::Font,
    /// Code and terminals.
    pub mono: crate::fonts::Font,
    /// Which of the two, `interface` and `mono`, are the style's and change
    /// with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub by_style: Vec<String>,
}

/// The opacity side of a theme.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeOpacity {
    /// Whether everything shares one.
    pub sync: bool,
    /// The shared one.
    pub value: f64,
    /// Whether that is the style's, and changes with it.
    #[serde(default)]
    pub by_style: bool,
    /// Those with their own, by id, as `session/opacity.rs` names them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub own: BTreeMap<String, f64>,
}

/// The icon side of a theme: names, left out on a machine without them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ThemeIcons {
    /// The icon theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icons: Option<String>,
    /// The cursor theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    /// The cursor's size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor_size: Option<u32>,
}

/// The toolkits side of a theme: names, left out where not installed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ThemeToolkits {
    /// The GTK 3 theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gtk: Option<String>,
    /// Qt apps are drawn by Custard, hyprcustard's own style.
    #[serde(default)]
    pub custard: bool,
    /// Or by this Kvantum theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kvantum: Option<String>,
    /// Recolored with the scheme.
    #[serde(default)]
    pub recolor: bool,
}

/// The title bars' side of a theme: not their buttons, which run commands.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ThemeTitlebars {
    /// Drawn in the style.
    #[serde(default)]
    pub follow: bool,
    /// Their options by key, as the look's are.
    #[serde(default)]
    pub options: BTreeMap<String, Value>,
}

/// One theme, as it is written to disk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    /// What it is called.
    pub name: String,
    /// A line about it, or empty.
    #[serde(default)]
    pub description: String,
    /// The file format's version.
    #[serde(default = "format")]
    pub format: u32,
    /// Look options by key, as plain JSON values in each option's shape.
    #[serde(default)]
    pub options: BTreeMap<String, Value>,
    /// Curves by name: x0, y0, x1, y1.
    #[serde(default)]
    pub curves: BTreeMap<String, Points>,
    /// Animation leaves the theme sets, by name. Leaves it leaves out inherit,
    /// within the theme, the way Hyprland resolves them.
    #[serde(default)]
    pub animations: BTreeMap<String, AnimSetting>,
    /// The HyprWindowShade setup that goes with the look, if the theme
    /// carries one. A theme without it leaves the shader setup alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shaders: Option<ShaderSetup>,
    /// Look rules for some windows, layers or workspaces, if the theme has
    /// a say in them: applying it sets the app's to exactly these. Rules in
    /// the user's own config are never touched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<Vec<crate::rules::Rule>>,
    /// The style everything is drawn in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<ThemeStyle>,
    /// The fonts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fonts: Option<ThemeFonts>,
    /// The opacities.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<ThemeOpacity>,
    /// The bar's look, by [`BAR_KEYS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar: Option<BTreeMap<String, Value>>,
    /// The title bars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub titlebars: Option<ThemeTitlebars>,
    /// Icon and cursor themes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icons: Option<ThemeIcons>,
    /// GTK and Qt themes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toolkits: Option<ThemeToolkits>,
    /// The desktop's colors, if the theme carries them. A theme without them
    /// leaves the colors alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colors: Option<ThemeColors>,
    /// The wallpaper, if the theme carries one. A theme without it leaves
    /// the wallpaper alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wallpaper: Option<ThemeWallpaper>,
}

impl Preset {
    /// A theme with nothing in it but its name.
    pub fn empty(name: &str, description: &str) -> Self {
        Self {
            name: name.trim().to_string(),
            description: description.trim().to_string(),
            format: FORMAT,
            options: BTreeMap::new(),
            curves: BTreeMap::new(),
            animations: BTreeMap::new(),
            shaders: None,
            rules: None,
            style: None,
            fonts: None,
            opacity: None,
            bar: None,
            titlebars: None,
            icons: None,
            toolkits: None,
            colors: None,
            wallpaper: None,
        }
    }

    /// Whether it has a part, by its id in [`PARTS`].
    pub fn has(&self, part: &str) -> bool {
        match part {
            "look" => !self.options.is_empty(),
            "rules" => self.rules.is_some(),
            "shaders" => self.shaders.is_some(),
            "style" => self.style.is_some(),
            "colors" => self.colors.is_some(),
            "fonts" => self.fonts.is_some(),
            "opacity" => self.opacity.is_some(),
            "bar" => self.bar.is_some(),
            "titlebars" => self.titlebars.is_some(),
            "icons" => self.icons.is_some(),
            "toolkits" => self.toolkits.is_some(),
            "wallpaper" => self.wallpaper.is_some(),
            _ => false,
        }
    }

    /// Keep only these parts.
    pub fn keep(&mut self, parts: &[String]) {
        let has = |p: &str| parts.iter().any(|x| x == p);
        if !has("look") {
            self.options.clear();
            self.curves.clear();
            self.animations.clear();
        }
        fn drop_unless<T>(keep: bool, part: &mut Option<T>) {
            if !keep {
                *part = None;
            }
        }
        drop_unless(has("rules"), &mut self.rules);
        drop_unless(has("shaders"), &mut self.shaders);
        drop_unless(has("style"), &mut self.style);
        drop_unless(has("colors"), &mut self.colors);
        drop_unless(has("fonts"), &mut self.fonts);
        drop_unless(has("opacity"), &mut self.opacity);
        drop_unless(has("bar"), &mut self.bar);
        drop_unless(has("titlebars"), &mut self.titlebars);
        drop_unless(has("icons"), &mut self.icons);
        drop_unless(has("toolkits"), &mut self.toolkits);
        drop_unless(has("wallpaper"), &mut self.wallpaper);
    }
}

/// The colors side of a theme.
///
/// The scheme itself is kept, not only the choices that made it, so the
/// theme puts back exactly the colors it was saved with — even when they
/// were read from a wallpaper this machine does not have.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeColors {
    /// The scheme the apps were given.
    pub scheme: crate::colors::Scheme,
    /// The Colors page's choices that made it, when they are known, so the
    /// page shows them again after applying.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub choices: Option<ColorChoices>,
}

/// The Colors page's choices that shape a scheme. Which apps are written,
/// the monitor and how the watcher runs belong to the machine, not to a
/// theme, so they are left out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColorChoices {
    /// `scheme:<id>`, `wallpaper`, or `color:#rrggbb`.
    pub source: String,
    /// How a seed becomes a scheme.
    pub style: String,
    /// Dark surfaces rather than light.
    pub dark: bool,
    /// Mid-tone surfaces in the primary's hue; themes from before it have
    /// none.
    #[serde(default)]
    pub mid: bool,
    /// A light background's tone; themes from before it have the default.
    #[serde(default = "light_tone")]
    pub light_tone: f64,
    /// A dark background's tone; themes from before it have the default.
    #[serde(default = "dark_tone")]
    pub dark_tone: f64,
    /// How muted a mid background is; themes from before it have the
    /// default.
    #[serde(default = "mid_muted")]
    pub mid_muted: f64,
    /// -1 (softer) to 1 (sharper).
    pub contrast: f64,
    /// Which of a wallpaper's colors to build on.
    pub pick: String,
    /// Read a whole wallpaper folder rather than what is showing.
    #[serde(default)]
    pub whole_folder: bool,
    /// Tint surfaces with the wallpaper's own cast, not the seed's hue.
    #[serde(default)]
    pub wallpaper_surfaces: bool,
    /// Degrees to turn the wallpaper seed's hue.
    #[serde(default)]
    pub hue_nudge: f64,
    /// Build base16's accents from the wallpaper's hues.
    #[serde(default = "yes")]
    pub wallpaper_accents: bool,
    /// How strongly surfaces are tinted; themes from before it have 1.
    #[serde(default = "one")]
    pub surface_tint: f64,
}

impl ColorChoices {
    /// The choices in `settings` that a theme keeps.
    pub fn of(settings: &crate::colors::ColorSettings) -> Self {
        Self {
            source: settings.source.clone(),
            style: settings.style.clone(),
            dark: settings.dark,
            mid: settings.mid,
            light_tone: settings.light_tone,
            dark_tone: settings.dark_tone,
            mid_muted: settings.mid_muted,
            contrast: settings.contrast,
            pick: settings.pick.clone(),
            whole_folder: settings.whole_folder,
            wallpaper_surfaces: settings.wallpaper_surfaces,
            hue_nudge: settings.hue_nudge,
            wallpaper_accents: settings.wallpaper_accents,
            surface_tint: settings.surface_tint,
        }
    }

    /// `settings` with these choices laid over it, and the machine's own
    /// left as they were.
    pub fn over(&self, settings: &crate::colors::ColorSettings) -> crate::colors::ColorSettings {
        crate::colors::ColorSettings {
            source: self.source.clone(),
            style: self.style.clone(),
            dark: self.dark,
            mid: self.mid,
            light_tone: self.light_tone,
            dark_tone: self.dark_tone,
            mid_muted: self.mid_muted,
            contrast: self.contrast,
            pick: self.pick.clone(),
            whole_folder: self.whole_folder,
            wallpaper_surfaces: self.wallpaper_surfaces,
            hue_nudge: self.hue_nudge,
            wallpaper_accents: self.wallpaper_accents,
            surface_tint: self.surface_tint,
            ..settings.clone()
        }
        .sanitized()
    }
}

/// The wallpaper side of a theme: one file or folder, put up on every
/// monitor. It is kept as a path, not copied in, since wallpapers can be
/// large videos; a theme taken to another machine leaves it out there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThemeWallpaper {
    /// The file or folder, `~` for the home folder.
    pub path: String,
    /// `fill`, `fit` or `stretch`, as on the Wallpaper page.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fit: String,
}

/// What a path to a shader inside a theme starts with: the shader folder,
/// wherever it is on the machine the theme is applied on.
pub const SHADER_PREFIX: &str = "$SHADERS/";

/// The shader side of a theme: the window rules and layer shaders, and the
/// shaders themselves.
///
/// Keybinds and startup actions are left out on purpose — like the cursor,
/// they are behavior rather than looks — and so is how the plugin is loaded.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ShaderSetup {
    /// Window rules, their shader paths written as `$SHADERS/<file>`.
    #[serde(default)]
    pub rules: Vec<WindowRule>,
    /// Layer shaders, written the same way.
    #[serde(default)]
    pub layers: Vec<LayerEntry>,
    /// Border shaders, written the same way.
    #[serde(default, skip_serializing_if = "Borders::is_empty")]
    pub borders: Borders,
    /// Every shader they use, by file name, as source text. Carried in the
    /// theme because a shader's tuned values live inside its file: without
    /// them a theme would look different on another machine, or on this one
    /// after the shader is edited.
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

/// Every shader reference in a set of rules, layers and borders.
fn for_each_ref(
    rules: &mut [WindowRule],
    layers: &mut [LayerEntry],
    borders: &mut Borders,
    mut f: impl FnMut(&mut ShaderRef),
) {
    for r in rules {
        for t in &mut r.tags {
            if let TagValue::Path(s) = &mut t.value {
                f(s);
            }
        }
    }
    for l in layers {
        for s in [&mut l.shader, &mut l.open_anim, &mut l.close_anim].into_iter().flatten() {
            f(s);
        }
    }
    let apps = borders.apps.iter_mut().filter_map(|a| a.shader.as_mut());
    for s in borders.focused.iter_mut().chain(borders.focused_inside.iter_mut()).chain(apps) {
        f(s);
    }
}

/// A theme's shaders once installed: its rules, layers and borders, their
/// paths pointing into the shader folder.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Installed {
    /// Window rules.
    pub rules: Vec<WindowRule>,
    /// Layer shaders.
    pub layers: Vec<LayerEntry>,
    /// Border shaders.
    pub borders: Borders,
    /// A note per file that needed handling.
    pub notes: Vec<String>,
}

/// The shader setup in `config`, with the files it uses read in, or `None`
/// when there is nothing to carry.
///
/// A reference that is not a readable file — a layer's `clear`, a shader
/// since deleted — is kept as it is written. Two different files with the
/// same name are told apart with a number.
pub fn capture_shaders(config: &Config) -> Option<ShaderSetup> {
    if config.rules.is_empty() && config.layers.is_empty() && config.borders.is_empty() {
        return None;
    }
    let mut rules = config.rules.clone();
    let mut layers = config.layers.clone();
    let mut borders = config.borders.clone();
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let mut named: BTreeMap<String, String> = BTreeMap::new();
    for_each_ref(&mut rules, &mut layers, &mut borders, |s| {
        if let Some(name) = named.get(&s.path) {
            s.path = format!("{SHADER_PREFIX}{name}");
            return;
        }
        let path = paths::expand(&s.path);
        let Ok(source) = std::fs::read_to_string(&path) else { return };
        let base = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut name = base.clone();
        let mut n = 2;
        while files.get(&name).is_some_and(|other| *other != source) {
            name = numbered(&base, n);
            n += 1;
        }
        files.insert(name.clone(), source);
        named.insert(s.path.clone(), name.clone());
        s.path = format!("{SHADER_PREFIX}{name}");
    });
    Some(ShaderSetup { rules, layers, borders, files })
}

/// `crt.glsl` as `crt-2.glsl`.
fn numbered(name: &str, n: usize) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem}-{n}.{ext}"),
        None => format!("{name}-{n}"),
    }
}

/// A shader file name a theme may write: no directories, nothing hidden.
fn safe_file_name(name: &str) -> Result<()> {
    let ok = !name.is_empty()
        && !name.starts_with('.')
        && !name.contains('/')
        && !name.contains('\\')
        && name != "..";
    if ok {
        Ok(())
    } else {
        Err(Error::other(format!("{name:?} cannot be a shader file name")))
    }
}

/// The shaders in `setup` that exist in `dir` with different contents: what
/// applying it would have to either replace or keep beside.
pub fn shader_conflicts(setup: &ShaderSetup, dir: &Path) -> Vec<String> {
    setup
        .files
        .iter()
        .filter(|(name, source)| {
            std::fs::read_to_string(dir.join(name)).is_ok_and(|have| have != **source)
        })
        .map(|(name, _)| name.clone())
        .collect()
}

/// What to do with a shader the user already has a different version of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnConflict {
    /// Back the user's up, then write the theme's over it.
    Replace,
    /// Write the theme's beside it under a new name, and use that.
    KeepBoth,
}

/// Write the theme's shaders into `dir` and return its rules, layers and
/// borders pointing at them, plus a note per file that needed handling.
pub fn install_shaders(
    setup: &ShaderSetup,
    dir: &Path,
    theme: &str,
    on_conflict: OnConflict,
    backups_to_keep: usize,
) -> Result<Installed> {
    let mut notes = Vec::new();
    let mut final_name: BTreeMap<&str, String> = BTreeMap::new();
    for (name, source) in &setup.files {
        safe_file_name(name)?;
        let target = dir.join(name);
        let chosen = match std::fs::read_to_string(&target) {
            Err(_) => {
                paths::write_atomic(&target, source)?;
                notes.push(format!("added {name}"));
                name.clone()
            }
            Ok(have) if have == *source => name.clone(),
            Ok(_) if on_conflict == OnConflict::Replace => {
                paths::backup(&target, backups_to_keep)?;
                paths::write_atomic(&target, source)?;
                notes.push(format!("replaced {name}"));
                name.clone()
            }
            Ok(_) => {
                let slug = file_name(theme);
                let slug = slug.trim_end_matches(".json");
                let (stem, ext) = name.rsplit_once('.').unwrap_or((name.as_str(), "glsl"));
                let mut candidate = format!("{stem}-{slug}.{ext}");
                let mut n = 2;
                loop {
                    match std::fs::read_to_string(dir.join(&candidate)) {
                        Err(_) => {
                            paths::write_atomic(&dir.join(&candidate), source)?;
                            break;
                        }
                        Ok(have) if have == *source => break,
                        Ok(_) => {
                            candidate = format!("{stem}-{slug}-{n}.{ext}");
                            n += 1;
                        }
                    }
                }
                notes.push(format!("kept your {name} and added the theme's as {candidate}"));
                candidate
            }
        };
        final_name.insert(name.as_str(), chosen);
    }
    Ok(Installed { notes, ..resolve(setup, dir, &final_name) })
}

/// Where [`install_shaders`] put each of the setup's files, read without
/// writing: under its own name, or the theme's name for it beside the
/// user's own (keep both) when that one holds the theme's shader.
fn installed_names<'a>(
    setup: &'a ShaderSetup,
    dir: &Path,
    theme: &str,
) -> BTreeMap<&'a str, String> {
    let slug = file_name(theme);
    let slug = slug.trim_end_matches(".json");
    let holds =
        |n: &str, source: &str| std::fs::read_to_string(dir.join(n)).is_ok_and(|h| h == source);
    let mut out = BTreeMap::new();
    for (name, source) in &setup.files {
        if holds(name, source) {
            continue;
        }
        let (stem, ext) = name.rsplit_once('.').unwrap_or((name.as_str(), "glsl"));
        let kept = std::iter::once(format!("{stem}-{slug}.{ext}"))
            .chain((2..100).map(|n| format!("{stem}-{slug}-{n}.{ext}")))
            .take_while(|c| dir.join(c).exists())
            .find(|c| holds(c, source));
        if let Some(kept) = kept {
            out.insert(name.as_str(), kept);
        }
    }
    out
}

/// The setup's rules, layers and borders with `$SHADERS/` paths pointing
/// into `dir`, under the names in `renamed` where a file was renamed.
fn resolve(setup: &ShaderSetup, dir: &Path, renamed: &BTreeMap<&str, String>) -> Installed {
    let mut rules = setup.rules.clone();
    let mut layers = setup.layers.clone();
    let mut borders = setup.borders.clone();
    for_each_ref(&mut rules, &mut layers, &mut borders, |s| {
        if let Some(name) = s.path.strip_prefix(SHADER_PREFIX) {
            let name = renamed.get(name).cloned().unwrap_or_else(|| name.to_string());
            s.path = dir.join(name).to_string_lossy().into_owned();
        }
    });
    Installed { rules, layers, borders, notes: Vec::new() }
}

fn one() -> f64 {
    1.0
}

fn light_tone() -> f64 {
    crate::colors::scheme::LIGHT_TONE
}

fn dark_tone() -> f64 {
    crate::colors::scheme::DARK_TONE
}

fn mid_muted() -> f64 {
    crate::colors::scheme::MID_MUTED
}

fn yes() -> bool {
    true
}

fn format() -> u32 {
    FORMAT
}

/// Whether an option belongs in a theme. The cursor options are behavior,
/// not looks: a theme should not decide when someone's cursor hides. Nor
/// should it decide anything on the Behavior page, such as the layout, or
/// on the Input page: a shared theme must never change someone's keyboard
/// or mouse, even with a key this version does not know.
pub fn themed(key: &str) -> bool {
    !key.starts_with("cursor.") && !key.starts_with("input.") && look::page_of(key) == "look"
}

/// Where themes are kept.
pub fn dir() -> PathBuf {
    paths::app_config_dir().join("hypr-themes")
}

// ---------------------------------------------------------------------------
// Making one from what is on screen
// ---------------------------------------------------------------------------

/// The look as it stands — unsaved edits included — as a theme.
///
/// Options are what the Look page shows for each, leaving out one that only
/// follows another and is unset. Animations are every leaf that is set,
/// here or in the user's config; inherited leaves stay inherited. Curves are
/// those animations' curves, from wherever their points can be found.
pub fn snapshot(
    name: &str,
    description: &str,
    current: &Look,
    live: &BTreeMap<String, LookValue>,
    motion_live: &LiveMotion,
    config_curves: &BTreeMap<String, Option<Points>>,
) -> Preset {
    let mut options = BTreeMap::new();
    for o in look::OPTIONS.iter().filter(|o| themed(o.key)) {
        let value = current.values.get(o.key).or_else(|| live.get(o.key)).cloned();
        let value = match value {
            Some(v) => v,
            // Unset and following another: let it keep following.
            None if !o.follows.is_empty() => continue,
            None => look::default_of(o),
        };
        options.insert(o.key.to_string(), value.to_json());
    }

    let mut animations = BTreeMap::new();
    for leaf in motion::TREE {
        let (setting, source) = motion::effective(leaf.name, &current.animations, motion_live);
        if matches!(source, motion::Source::Here | motion::Source::Config) {
            animations.insert(leaf.name.to_string(), setting);
        }
    }

    let mut curves = BTreeMap::new();
    for a in animations.values().filter(|a| a.enabled && a.bezier != "default") {
        let points = current
            .curves
            .get(&a.bezier)
            .or_else(|| motion_live.curves.get(&a.bezier))
            .copied()
            .or_else(|| config_curves.get(&a.bezier).copied().flatten());
        if let Some(p) = points {
            curves.insert(a.bezier.clone(), p);
        }
    }
    for (name, p) in &current.curves {
        curves.entry(name.clone()).or_insert(*p);
    }

    let mut out = Preset::empty(name, description);
    out.options = options;
    out.curves = curves;
    out.animations = animations;
    out.rules = Some(current.rules.clone());
    out
}

// ---------------------------------------------------------------------------
// Putting one back
// ---------------------------------------------------------------------------

/// The look block that applies `preset`, and anything in it that could not
/// be used.
///
/// Every option the theme holds is set. An animation leaf the user's config
/// sets but the theme does not is set too, to what it would inherit within the
/// theme — otherwise the config's setting would show through and the theme
/// would not look the way it was saved. Options outside themes (the cursor)
/// keep whatever the app had set for them.
pub fn to_look(preset: &Preset, current: &Look, motion_live: &LiveMotion) -> (Look, Vec<String>) {
    let mut problems = Vec::new();
    let mut out = Look::default();

    for (key, value) in &preset.options {
        match look::find(key) {
            Some(o) if themed(key) => match look::parse(o, value) {
                Ok(v) => {
                    out.values.insert(key.clone(), v);
                }
                Err(e) => problems.push(e.to_string()),
            },
            Some(_) => {}
            None => problems.push(format!("{key} is not an option this version knows")),
        }
    }
    for (key, v) in current.values.iter().filter(|(k, _)| !themed(k)) {
        out.values.insert(key.clone(), v.clone());
    }
    // A device's own settings are no part of a look.
    out.devices = current.devices.clone();

    for (name, points) in &preset.curves {
        match motion::check_curve_name(name)
            .and_then(|()| motion::parse_points(&json!(points.to_vec())))
        {
            Ok(p) => {
                out.curves.insert(name.clone(), p);
            }
            Err(e) => problems.push(e.to_string()),
        }
    }

    for (name, a) in &preset.animations {
        match motion::find(name) {
            Some(leaf) => {
                match motion::parse_setting(leaf, &serde_json::to_value(a).unwrap_or_default()) {
                    Ok(s) => {
                        out.animations.insert(name.clone(), s);
                    }
                    Err(e) => problems.push(e.to_string()),
                }
            }
            None => problems.push(format!("{name} is not an animation this version knows")),
        }
    }
    // Leaves the config sets and the theme does not: pin them to what the
    // theme would give them, so the config's own values do not show through.
    let theme_only = LiveMotion { set: BTreeMap::new(), curves: BTreeMap::new() };
    let mut pinned = BTreeMap::new();
    for name in motion_live.set.keys() {
        if !out.animations.contains_key(name) && motion::find(name).is_some() {
            let (setting, _) = motion::effective(name, &out.animations, &theme_only);
            pinned.insert(name.clone(), setting);
        }
    }
    out.animations.extend(pinned);

    // Checked, since a theme is a file anyone could have written. One
    // without rules leaves the app's own.
    out.rules = match &preset.rules {
        None => current.rules.clone(),
        Some(rules) => rules
            .iter()
            .filter_map(|r| match crate::rules::checked(r) {
                Ok(r) => Some(r),
                Err(e) => {
                    problems.push(e.to_string());
                    None
                }
            })
            .collect(),
    };

    // Title bars are a part of their own, and their buttons are in none.
    out.bar_buttons = current.bar_buttons.clone();
    out.hyprpm_reload = current.hyprpm_reload;
    out.bars_style_file = current.bars_style_file.clone();

    (out, problems)
}

/// Whether `current` is what applying `preset` would give, as far as the
/// theme itself goes — so the page can mark the theme in use.
pub fn matches(preset: &Preset, current: &Look, config: &Config) -> bool {
    let options_match = preset.options.iter().all(|(key, value)| {
        match (look::find(key), current.values.get(key)) {
            (Some(o), Some(have)) => look::parse(o, value).is_ok_and(|want| want.same_as(have)),
            _ => false,
        }
    });
    let animations_match =
        preset.animations.iter().all(|(name, a)| current.animations.get(name) == Some(a));
    let shaders_match = preset.shaders.as_ref().is_none_or(|setup| {
        let dir = paths::expand(&config.shader_dir);
        let i = resolve(setup, &dir, &installed_names(setup, &dir, &preset.name));
        i.rules == config.rules && i.layers == config.layers && i.borders == config.borders
    });
    let rules_match = preset.rules.as_ref().is_none_or(|r| *r == current.rules);
    options_match && animations_match && shaders_match && rules_match && !preset.options.is_empty()
}

// ---------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------

/// A theme's file name: its name, lower-cased, with anything awkward in a
/// path turned into `-`.
pub fn file_name(name: &str) -> String {
    let mut slug: String = name
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-');
    format!("{}.json", if slug.is_empty() { "theme" } else { slug })
}

/// Read one theme file.
pub fn load(path: &Path) -> Result<Preset> {
    let text = paths::read_to_string(path)?;
    let mut preset: Preset = serde_json::from_str(&text)
        .map_err(|e| Error::other(format!("{} is not a theme file: {e}", paths::contract(path))))?;
    if preset.format > FORMAT {
        return Err(Error::other(format!(
            "{} was written by a newer hyprcustard (theme format {})",
            paths::contract(path),
            preset.format
        )));
    }
    if preset.format < FORMAT {
        return Err(Error::other(format!(
            "{} is from before themes held the whole desktop, and is not used any more: save the \
             look again as a new theme. The file is left where it is",
            paths::contract(path)
        )));
    }
    if preset.name.trim().is_empty() {
        preset.name =
            path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    }
    // Saved when the title bars were hyprbars': their effects' new names.
    for rule in preset.rules.iter_mut().flatten() {
        rule.migrate();
    }
    Ok(preset)
}

/// Write a theme into `dir`, refusing to replace another unless asked.
pub fn save_into(dir: &Path, preset: &Preset, replace: bool) -> Result<PathBuf> {
    if preset.name.trim().is_empty() {
        return Err(Error::other("a theme needs a name"));
    }
    let path = dir.join(file_name(&preset.name));
    if path.exists() && !replace {
        return Err(Error::other(format!("there is already a theme called {}", preset.name)));
    }
    let text = serde_json::to_string_pretty(preset)?;
    paths::write_atomic(&path, &format!("{text}\n"))?;
    Ok(path)
}

/// One theme in the list.
#[derive(Debug, Clone)]
pub struct Entry {
    /// The theme.
    pub preset: Preset,
    /// Its file, or `None` for one built into the app.
    pub path: Option<PathBuf>,
}

/// Every theme: the built-in ones first, then the folder's, by name. Files
/// that cannot be read are reported rather than dropped silently.
pub fn list_in(dir: &Path) -> (Vec<Entry>, Vec<String>) {
    let mut entries: Vec<Entry> =
        builtin().into_iter().map(|preset| Entry { preset, path: None }).collect();
    let mut problems = Vec::new();
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).collect())
        .unwrap_or_default();
    files.retain(|p| p.extension().is_some_and(|x| x == "json"));
    files.sort();
    for path in files {
        match load(&path) {
            Ok(preset) => entries.push(Entry { preset, path: Some(path) }),
            Err(e) => problems.push(e.to_string()),
        }
    }
    (entries, problems)
}

// ---------------------------------------------------------------------------
// Built in
// ---------------------------------------------------------------------------

/// Themes that ship with the app: one for each style, with the windows to
/// match it, and a way back to a plain desktop.
///
/// They bring no colors, so the scheme in use stays, and the windows' borders
/// and shadows take theirs from it; and no rules, fonts or bar, which are the
/// user's own.
pub fn builtin() -> Vec<Preset> {
    let mut defaults =
        Preset::empty("Hyprland defaults", "Windows and animations as Hyprland ships them.");
    for o in look::OPTIONS.iter().filter(|o| themed(o.key) && o.follows.is_empty()) {
        defaults.options.insert(o.key.to_string(), look::default_of(o).to_json());
    }
    defaults.animations.insert("global".into(), AnimSetting::hyprland_default());
    // borderangle and its siblings are off unless asked for.
    for leaf in ["borderangle", "glowangle", "shadowangle"] {
        defaults
            .animations
            .insert(leaf.into(), AnimSetting { enabled: false, ..AnimSetting::hyprland_default() });
    }

    let styled = |name: &str, about: &str, style: &str, options: &[(&str, Value)]| {
        let mut p = Preset { options: defaults.options.clone(), ..Preset::empty(name, about) };
        p.animations = defaults.animations.clone();
        // The scheme's, and not a say in what the desktop's own font is.
        for key in crate::colors::targets::HYPRLAND_KEYS.iter().chain(&["misc.font_family"]) {
            p.options.remove(*key);
        }
        for (k, v) in options {
            p.options.insert(k.to_string(), v.clone());
        }
        p.style = Some(ThemeStyle { style: style.into(), caret: true });
        // The style's own opacity and font; a size of 0 is the one there is.
        let own = crate::settings::style_defaults(style);
        p.opacity = Some(ThemeOpacity {
            sync: true,
            value: own.opacity,
            by_style: true,
            own: BTreeMap::new(),
        });
        let font = crate::fonts::Font { family: own.font.into(), size: 0 };
        p.fonts = Some(ThemeFonts {
            interface: font.clone(),
            mono: font,
            by_style: crate::settings::STYLE_FONTS.iter().map(|f| f.to_string()).collect(),
        });
        p.titlebars = Some(ThemeTitlebars { follow: true, options: BTreeMap::new() });
        p
    };
    let moves = |p: &mut Preset, curve: &str, points: Points, leaves: &[(&str, f64, &str)]| {
        p.curves.insert(curve.into(), points);
        for (leaf, speed, style) in leaves {
            let set = AnimSetting {
                enabled: true,
                speed: *speed,
                bezier: curve.into(),
                style: style.to_string(),
            };
            p.animations.insert(leaf.to_string(), set);
        }
    };

    // Lit from the top left, as its shapes are: one soft shadow falling to
    // the bottom right, and no outline.
    let mut neu = styled(
        "Neumorphic",
        "Soft shapes raised off the desktop, with a wide shadow and no outline.",
        "neumorphic",
        &[
            ("general.gaps_in", json!([7, 7, 7, 7])),
            ("general.gaps_out", json!([14, 14, 14, 14])),
            ("general.border_size", json!(0)),
            ("decoration.rounding", json!(12)),
            ("decoration.rounding_power", json!(2.4)),
            ("decoration.shadow.range", json!(22)),
            ("decoration.shadow.render_power", json!(2)),
            ("decoration.shadow.offset", json!([6, 6])),
            ("decoration.blur.enabled", json!(false)),
        ],
    );
    moves(
        &mut neu,
        "settle",
        [0.22, 1.0, 0.36, 1.0],
        &[("global", 5.0, ""), ("windows", 4.5, "popin 92%"), ("workspaces", 4.5, "slidefade 15%")],
    );

    // Square, outlined, with a hard shadow: a solid copy of the window,
    // offset as far as the style's own cards' are, and as CustardBars draws
    // under the windows with a title bar in its place.
    let mut brutal = styled(
        "Neubrutalism",
        "Square windows with thick outlines and hard shadows, and quick, flat motion.",
        "neubrutalism",
        &[
            ("general.gaps_in", json!([8, 8, 8, 8])),
            ("general.gaps_out", json!([14, 18, 18, 14])),
            ("general.border_size", json!(3)),
            ("decoration.rounding", json!(0)),
            ("decoration.shadow.range", json!(0)),
            ("decoration.shadow.sharp", json!(true)),
            ("decoration.shadow.offset", json!([5, 5])),
            ("decoration.shadow.color", json!("rgba(000000ff)")),
            ("decoration.blur.enabled", json!(false)),
        ],
    );
    moves(
        &mut brutal,
        "snap",
        [0.2, 1.0, 0.3, 1.0],
        &[("global", 2.5, ""), ("windows", 2.2, "slide"), ("workspaces", 2.5, "slide")],
    );

    // Sheets of frost over a deep blur, lit from straight above.
    let mut acrylic = styled(
        "Frosted acrylic",
        "See-through sheets over a deep blur, floating on one soft shadow.",
        "acrylic",
        &[
            ("general.gaps_in", json!([6, 6, 6, 6])),
            ("general.gaps_out", json!([12, 12, 12, 12])),
            ("general.border_size", json!(1)),
            ("decoration.rounding", json!(14)),
            ("decoration.rounding_power", json!(2.6)),
            ("decoration.shadow.range", json!(26)),
            ("decoration.shadow.render_power", json!(3)),
            ("decoration.shadow.offset", json!([0, 6])),
            ("decoration.blur.enabled", json!(true)),
            ("decoration.blur.size", json!(8)),
            ("decoration.blur.passes", json!(3)),
            ("decoration.blur.vibrancy", json!(0.3)),
            ("decoration.blur.noise", json!(0.02)),
            ("decoration.blur.popups", json!(true)),
        ],
    );
    moves(
        &mut acrylic,
        "glide",
        [0.05, 0.9, 0.1, 1.05],
        &[("global", 6.0, ""), ("windows", 5.0, "popin 85%"), ("workspaces", 5.0, "slidefade 20%")],
    );

    vec![neu, brutal, acrylic, defaults]
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_theme_never_carries_input() {
        assert!(themed("decoration.rounding"));
        assert!(!themed("input.left_handed"));
        assert!(!themed("input.kb_layout"));
        assert!(!themed("input.some_future_option"));
        assert!(!themed("input.follow_mouse"));
    }

    #[test]
    fn a_theme_leaves_the_title_bars_alone() {
        let mut current = Look::default();
        current.values.insert("plugin.custardbars.bar_height".into(), LookValue::Int(24));
        current.bar_buttons = Some(crate::titlebars::starter());
        current.bars_style_file = Some("/c/hyprcustard-titlebars.lua".into());
        current.values.insert(crate::titlebars::FLOATING_ONLY.into(), LookValue::Bool(false));
        let p = builtin().into_iter().next().expect("a built-in theme");
        let (applied, _) = to_look(&p, &current, &LiveMotion::default());
        assert_eq!(applied.values.get("plugin.custardbars.bar_height"), Some(&LookValue::Int(24)));
        assert_eq!(applied.bar_buttons, current.bar_buttons);
        assert_eq!(applied.bars_style_file, current.bars_style_file);
        assert_eq!(
            applied.values.get(crate::titlebars::FLOATING_ONLY),
            Some(&LookValue::Bool(false))
        );
    }

    use super::*;

    fn live_with(set: &[(&str, AnimSetting)]) -> LiveMotion {
        LiveMotion {
            set: set.iter().map(|(n, s)| (n.to_string(), s.clone())).collect(),
            curves: BTreeMap::new(),
        }
    }

    fn anim(speed: f64, bezier: &str) -> AnimSetting {
        AnimSetting { enabled: true, speed, bezier: bezier.into(), style: String::new() }
    }

    #[test]
    fn every_builtin_applies_cleanly() {
        for p in builtin() {
            let (look, problems) = to_look(&p, &Look::default(), &LiveMotion::default());
            assert!(problems.is_empty(), "{}: {problems:?}", p.name);
            assert!(
                matches(&p, &look, &Config::default()),
                "{} does not match its own result",
                p.name
            );
        }
    }

    #[test]
    fn a_snapshot_round_trips_through_applying_it() {
        let mut current = Look::default();
        current.values.insert("decoration.rounding".into(), LookValue::Int(9));
        current.curves.insert("snappy".into(), [0.2, 1.0, 0.3, 1.0]);
        current.animations.insert("windows".into(), anim(3.0, "snappy"));
        current.values.insert("cursor.inactive_timeout".into(), LookValue::Float(3.0));
        let mut live = BTreeMap::new();
        live.insert("decoration.blur.size".to_string(), LookValue::Int(6));
        let motion_live = live_with(&[("fade", anim(3.0, "quick"))]);
        let mut config_curves = BTreeMap::new();
        config_curves.insert("quick".to_string(), Some([0.15, 0.0, 0.1, 1.0]));

        let p = snapshot("Mine", "", &current, &live, &motion_live, &config_curves);
        assert_eq!(p.options["decoration.rounding"], json!(9));
        assert_eq!(p.options["decoration.blur.size"], json!(6));
        assert!(!p.options.contains_key("cursor.inactive_timeout"), "the cursor is not a look");
        assert!(!p.options.contains_key("general.layout"), "nor is the Behavior page");
        // Unset followers keep following.
        assert!(!p.options.contains_key("decoration.shadow.color_inactive"));
        assert_eq!(p.animations.keys().collect::<Vec<_>>(), vec!["fade", "windows"]);
        assert_eq!(p.curves["quick"], [0.15, 0.0, 0.1, 1.0]);
        assert_eq!(p.curves["snappy"], [0.2, 1.0, 0.3, 1.0]);

        let (applied, problems) = to_look(&p, &current, &motion_live);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(matches(&p, &applied, &Config::default()));
        // The app's cursor setting survives applying a theme.
        assert_eq!(applied.values["cursor.inactive_timeout"], LookValue::Float(3.0));
    }

    #[test]
    fn a_leaf_the_config_sets_and_the_theme_does_not_is_pinned_to_the_theme() {
        let mut p = builtin().remove(3);
        p.animations.insert("windows".into(), anim(4.0, "default"));
        // The user's config sets windowsIn and fade; the theme sets neither.
        let motion_live =
            live_with(&[("windowsIn", anim(2.0, "overshoot")), ("fade", anim(3.0, "quick"))]);
        let (look, _) = to_look(&p, &Look::default(), &motion_live);
        assert_eq!(look.animations["windowsIn"], anim(4.0, "default"), "should follow windows");
        assert_eq!(
            look.animations["fade"],
            AnimSetting::hyprland_default(),
            "should follow global"
        );
    }

    #[test]
    fn bad_values_are_reported_and_the_rest_still_applies() {
        let mut p = builtin().remove(0);
        p.options.insert("decoration.rounding".into(), json!("round"));
        p.options.insert("decoration.wobble".into(), json!(1));
        p.animations.insert("nope".into(), anim(1.0, "default"));
        p.curves.insert("bad name".into(), [0.0, 0.0, 1.0, 1.0]);
        let (look, problems) = to_look(&p, &Look::default(), &LiveMotion::default());
        assert_eq!(problems.len(), 4, "{problems:?}");
        assert!(look.values.contains_key("decoration.blur.size"));
        assert!(!look.values.contains_key("decoration.rounding"));
    }

    #[test]
    fn files_are_named_after_the_theme_and_not_overwritten_by_accident() {
        assert_eq!(file_name("Soft glass"), "soft-glass.json");
        assert_eq!(file_name("  ../Ugly // name!! "), "ugly-name.json");
        assert_eq!(file_name("***"), "theme.json");

        let dir = tempfile::tempdir().unwrap();
        let p = builtin().remove(1);
        let path = save_into(dir.path(), &p, false).unwrap();
        assert!(save_into(dir.path(), &p, false).is_err());
        assert!(save_into(dir.path(), &p, true).is_ok());
        assert_eq!(load(&path).unwrap(), p);

        std::fs::write(dir.path().join("broken.json"), "{ nope").unwrap();
        let (entries, problems) = list_in(dir.path());
        assert_eq!(entries.len(), builtin().len() + 1);
        assert_eq!(problems.len(), 1);
    }

    fn shader_config(dir: &Path) -> Config {
        use crate::model::{Match, Tag, TagSlot};
        std::fs::write(dir.join("crt.glsl"), "// crt\n").unwrap();
        std::fs::write(dir.join("blur.glsl"), "// blur\n").unwrap();
        let mut config = Config::default();
        config.shader_dir = dir.to_string_lossy().into_owned();
        let mut rule = WindowRule::new("rule1");
        rule.match_ = Match { class: Some("kitty".into()), ..Default::default() };
        rule.tags.push(Tag {
            slot: TagSlot::Inactive,
            is_default: false,
            value: TagValue::Path(ShaderRef {
                path: dir.join("crt.glsl").to_string_lossy().into_owned(),
                duration: Some(0.4),
            }),
        });
        config.rules.push(rule);
        let mut layer = LayerEntry::new("layer1", "rofi");
        layer.shader = Some(ShaderRef::new(dir.join("blur.glsl").to_string_lossy()));
        layer.close_anim = Some(ShaderRef::new("clear"));
        config.layers.push(layer);
        config
    }

    #[test]
    fn a_shader_setup_travels_with_its_files() {
        let from = tempfile::tempdir().unwrap();
        let config = shader_config(from.path());
        let setup = capture_shaders(&config).unwrap();
        assert_eq!(setup.files.len(), 2);
        assert_eq!(setup.files["crt.glsl"], "// crt\n");
        let TagValue::Path(r) = &setup.rules[0].tags[0].value else { panic!() };
        assert_eq!(r.path, "$SHADERS/crt.glsl");
        assert_eq!(r.duration, Some(0.4));
        assert_eq!(setup.layers[0].close_anim.as_ref().unwrap().path, "clear");
        assert!(capture_shaders(&Config::default()).is_none());

        // On another machine, with an empty shader folder.
        let to = tempfile::tempdir().unwrap();
        assert!(shader_conflicts(&setup, to.path()).is_empty());
        let Installed { rules, layers, notes, .. } =
            install_shaders(&setup, to.path(), "Mine", OnConflict::Replace, 0).unwrap();
        assert_eq!(notes.len(), 2);
        assert_eq!(std::fs::read_to_string(to.path().join("crt.glsl")).unwrap(), "// crt\n");
        let TagValue::Path(r) = &rules[0].tags[0].value else { panic!() };
        assert_eq!(std::path::Path::new(&r.path), to.path().join("crt.glsl"));
        assert_eq!(layers[0].close_anim.as_ref().unwrap().path, "clear");

        // Applying it over the same folder again needs nothing.
        let notes =
            install_shaders(&setup, to.path(), "Mine", OnConflict::Replace, 0).unwrap().notes;
        assert!(notes.is_empty(), "{notes:?}");
    }

    #[test]
    fn a_themes_border_shaders_travel_with_their_files() {
        use crate::model::{AppBorder, Borders};
        let from = tempfile::tempdir().unwrap();
        std::fs::write(from.path().join("vine.glsl"), "vec4 border(vec2 uv) {}\n").unwrap();
        let vine = Some(ShaderRef::new(from.path().join("vine.glsl").to_string_lossy()));
        let mut config = Config::default();
        config.borders = Borders {
            focused: vine.clone(),
            focused_inside: None,
            apps: vec![AppBorder {
                id: "border1".into(),
                enabled: true,
                class: "kitty".into(),
                shader: vine,
            }],
        };
        let setup = capture_shaders(&config).expect("borders alone are a shader setup");
        assert_eq!(setup.files.len(), 1);
        assert_eq!(setup.borders.focused.as_ref().unwrap().path, "$SHADERS/vine.glsl");

        let to = tempfile::tempdir().unwrap();
        let put = install_shaders(&setup, to.path(), "Vines", OnConflict::Replace, 0).unwrap();
        let at = to.path().join("vine.glsl");
        assert_eq!(std::path::Path::new(&put.borders.focused.unwrap().path), at);
        assert_eq!(std::path::Path::new(&put.borders.apps[0].shader.as_ref().unwrap().path), at);
        assert!(at.is_file());
    }

    #[test]
    fn a_shader_the_user_changed_is_replaced_or_kept_beside() {
        let from = tempfile::tempdir().unwrap();
        let setup = capture_shaders(&shader_config(from.path())).unwrap();
        let to = tempfile::tempdir().unwrap();
        std::fs::write(to.path().join("crt.glsl"), "// my own crt\n").unwrap();
        assert_eq!(shader_conflicts(&setup, to.path()), vec!["crt.glsl"]);

        let Installed { rules, notes, .. } =
            install_shaders(&setup, to.path(), "Soft glass", OnConflict::KeepBoth, 0).unwrap();
        assert_eq!(std::fs::read_to_string(to.path().join("crt.glsl")).unwrap(), "// my own crt\n");
        let kept = to.path().join("crt-soft-glass.glsl");
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "// crt\n");
        let TagValue::Path(r) = &rules[0].tags[0].value else { panic!() };
        assert_eq!(std::path::Path::new(&r.path), kept);
        assert!(notes.iter().any(|n| n.contains("crt-soft-glass.glsl")), "{notes:?}");

        install_shaders(&setup, to.path(), "Soft glass", OnConflict::Replace, 0).unwrap();
        assert_eq!(std::fs::read_to_string(to.path().join("crt.glsl")).unwrap(), "// crt\n");
    }

    #[test]
    fn a_theme_put_beside_the_users_own_shader_is_in_use() {
        let from = tempfile::tempdir().unwrap();
        let config = shader_config(from.path());
        let mut p = builtin().remove(1);
        p.name = "Soft glass".into();
        p.shaders = capture_shaders(&config);
        let to = tempfile::tempdir().unwrap();
        std::fs::write(to.path().join("crt.glsl"), "// my own crt\n").unwrap();
        let put = install_shaders(
            p.shaders.as_ref().unwrap(),
            to.path(),
            &p.name,
            OnConflict::KeepBoth,
            0,
        )
        .unwrap();
        let applied = Config {
            rules: put.rules,
            layers: put.layers,
            borders: put.borders,
            shader_dir: to.path().to_string_lossy().into_owned(),
            ..config.clone()
        };
        let (look, _) = to_look(&p, &Look::default(), &LiveMotion::default());
        assert!(matches(&p, &look, &applied));
    }

    #[test]
    fn a_theme_cannot_write_outside_the_shader_folder() {
        let mut setup = ShaderSetup::default();
        setup.files.insert("../escape.glsl".into(), "x".into());
        let to = tempfile::tempdir().unwrap();
        assert!(install_shaders(&setup, to.path(), "Bad", OnConflict::Replace, 0).is_err());
        assert!(!to.path().parent().unwrap().join("escape.glsl").exists());
    }

    #[test]
    fn a_theme_with_shaders_is_in_use_only_with_those_rules() {
        let dir = tempfile::tempdir().unwrap();
        let config = shader_config(dir.path());
        let mut p = builtin().remove(1);
        p.shaders = capture_shaders(&config);
        let (look, _) = to_look(&p, &Look::default(), &LiveMotion::default());
        assert!(matches(&p, &look, &config));
        assert!(!matches(&p, &look, &Config { rules: Vec::new(), ..config.clone() }));
    }

    #[test]
    fn a_theme_from_before_custardbars_keeps_its_title_bar_rules() {
        let mut p = builtin().remove(0);
        let mut rule = crate::rules::Rule {
            id: "r1".into(),
            kind: crate::rules::RuleKind::Window,
            label: String::new(),
            enabled: true,
            matches: [("class".to_string(), LookValue::Text("kitty".into()))].into(),
            effects: [("custardbars_no_bar".to_string(), LookValue::Bool(true))].into(),
            extra: Vec::new(),
        };
        p.rules = Some(vec![rule.clone()]);
        let now = to_look(&p, &Look::default(), &LiveMotion::default()).0;
        assert_eq!(now.rules.len(), 1);

        rule.effects = [("hyprbars_no_bar".to_string(), LookValue::Bool(true))].into();
        p.rules = Some(vec![rule]);
        let dir = tempfile::tempdir().unwrap();
        let path = save_into(dir.path(), &p, false).unwrap();
        let p = load(&path).unwrap();
        let (look, problems) = to_look(&p, &Look::default(), &LiveMotion::default());
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(look.rules, now.rules);
        assert!(matches(&p, &look, &Config::default()), "marked as in use");
    }

    #[test]
    fn colors_may_be_written_either_way_round() {
        let mut p = builtin().remove(0);
        p.options.insert("decoration.shadow.color".into(), json!("rgba(1d1d1d66)"));
        let (look, problems) = to_look(&p, &Look::default(), &LiveMotion::default());
        assert!(problems.is_empty());
        assert_eq!(look.values["decoration.shadow.color"], LookValue::Color("#661d1d1d".into()));
    }

    /// A file anyone may have written holds names and numbers, never
    /// something that runs.
    #[test]
    fn a_theme_holds_nothing_that_runs() {
        for key in BAR_KEYS {
            assert!(!key.starts_with("power_") || ["power_layout", "power_icons"].contains(key));
            assert!(!["terminal", "mixer", "bluetooth", "player", "monitors"].contains(key));
        }
        let all = serde_json::to_value(crate::bar::BarSettings::default()).unwrap();
        for key in BAR_KEYS {
            assert!(all.get(*key).is_some(), "the bar has no {key}");
        }
        let text = r#"{ "name": "x", "format": 2,
            "titlebars": { "follow": true, "buttons": [{ "action": "evil" }] } }"#;
        let p: Preset = serde_json::from_str(text).unwrap();
        assert!(!serde_json::to_string(&p).unwrap().contains("evil"));
    }

    #[test]
    fn a_theme_from_the_old_format_is_said_not_to_be_used() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("old.json");
        std::fs::write(&path, r#"{ "name": "Old", "format": 1, "options": {} }"#).unwrap();
        let (entries, problems) = list_in(dir.path());
        assert_eq!(entries.len(), builtin().len());
        assert!(problems[0].contains("before themes held the whole desktop"), "{problems:?}");
        assert!(path.exists());
    }

    #[test]
    fn each_style_has_a_theme_that_leaves_the_scheme_and_the_rules_alone() {
        let themes = builtin();
        for style in crate::settings::STYLES {
            let p = themes
                .iter()
                .find(|p| p.style.as_ref().is_some_and(|s| s.style == *style))
                .unwrap_or_else(|| panic!("no theme for {style}"));
            assert!(p.rules.is_none() && p.colors.is_none());
            assert!(p.fonts.as_ref().is_some_and(|f| f.by_style.len() == 2), "{style}");
            assert!(!p.options.contains_key("general.col.active_border"), "{style}");
        }
    }
}
