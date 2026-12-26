//! The app's own settings, which cannot live in the file the app edits.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::paths;

/// Settings stored in `~/.config/hyprcustard/settings.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The Hyprland Lua config to edit.
    pub config_path: String,
    /// How many timestamped backups to keep per edited file.
    pub backups_to_keep: usize,
    /// The notices closed, which are not shown again.
    pub dismissed_notices: Vec<String>,
    /// Run `hyprctl reload` after saving the config.
    pub reload_after_save: bool,
    /// Ask the plugin to drop its shader cache after editing a `.glsl`.
    ///
    /// Off by default: the plugin already reloads a shader when its mtime
    /// changes, so this is only useful when that does not take.
    pub reload_shaders_after_edit: bool,
    /// Write a shader edit as soon as a slider settles, rather than on Apply.
    pub live_shader_edits: bool,
    /// Show Look page edits on the desktop as they are made, before saving.
    pub live_look_edits: bool,
    /// The repository the plugin page installs from with `hyprpm add`.
    ///
    /// Configurable because a fork, or a local clone, is a perfectly ordinary
    /// thing to be running.
    pub plugin_repo_url: String,
    /// The plugin's name in hyprpm, which `enable` and `disable` take.
    pub plugin_name: String,
    /// The Colors page's choices.
    pub colors: crate::colors::ColorSettings,
    /// The Wallpaper page's choices.
    pub wallpaper: crate::walls::WallSettings,
    /// The font family the app is drawn in. Empty follows the system font:
    /// the one Qt is given by qt6ct or the desktop.
    pub font: String,
    /// The apps that follow the Themes page's fonts, by
    /// [`crate::fonts::FOLLOWERS`] id. None until the user turns one on.
    pub font_follow: Vec<String>,
    /// Which of the desktop's fonts, `interface` and `mono`, are the
    /// style's own ([`style_defaults`]) and change with it.
    pub font_by_style: Vec<String>,
    /// How the app's shapes are drawn: `neumorphic` (raised and pressed in,
    /// with soft shadows), `neubrutalism` (thick outlines and hard, offset
    /// shadows) or `acrylic` (frosted: see-through shapes over the blurred
    /// desktop, with soft shadows for height).
    pub style: String,
    /// What keeps a style of its own rather than following this one: `qt`
    /// and `fsc`. The bar and the title bars keep their own choice where
    /// their other settings are.
    pub style_own: Vec<String>,
    /// Floating windows at a usable size ([`crate::floats`]) have been
    /// turned on once by the app. After that it is the user's choice alone.
    pub floats_offered: bool,
    /// The `theme` value Claude Code's settings had before the app's, as
    /// written there and empty for none, to put back on the way out.
    pub claude_theme_was: Option<String>,
    /// How opaque the acrylic style's window is, 0.3 to 0.95: the rest is
    /// the desktop behind it, which Hyprland blurs when its blur is on.
    pub acrylic_opacity: f64,
    /// Draw the caret of text fields, the app's and the bar launcher's, in
    /// the style: a bright line in a blue-to-amber glow in acrylic, a block
    /// with a hard shadow in neubrutalism, a softly lit accent in neumorphic.
    /// Off by default.
    pub caret: bool,
    /// The Fishsticks & Custard page's start and key choices.
    pub fsc: crate::fsc::FscSettings,
    /// The Keys page's desktop keys.
    pub keys: crate::desktop_keys::KeySettings,
    /// The Bar page's choices.
    pub bar: crate::bar::BarSettings,
    /// One opacity for every background that has one, when it is on.
    pub opacity: OpacitySync,
    /// How the lock screen looks, where hyprlock uses the app's config.
    pub lock: crate::lock::LockSettings,
    /// What happens when nobody is at the desk, where hypridle uses it.
    pub idle: crate::idle::IdleSettings,
    /// The night light's schedule, on the Displays page.
    pub night: crate::night_light::NightSettings,
}

/// One opacity shared by the bar, popups, terminals, the app's cards and
/// the rest: while `sync` is on, changing any of them changes them all,
/// except those in `own`, which keep their own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpacitySync {
    /// Whether they are kept in step.
    pub sync: bool,
    /// The shared opacity, 0.3 to 1.
    pub value: f64,
    /// Members, by id, that keep their own opacity while the rest are in
    /// step.
    pub own: Vec<String>,
    /// Whether the shared opacity is the style's own ([`style_defaults`])
    /// and changes with it. Setting one by hand turns it off.
    pub by_style: bool,
}

impl Default for OpacitySync {
    fn default() -> Self {
        let value = style_defaults(STYLES[0]).opacity;
        OpacitySync { sync: true, value, own: Vec::new(), by_style: true }
    }
}

impl OpacitySync {
    /// The lowest and highest shared opacity.
    pub const RANGE: (f64, f64) = (0.3, 1.0);

    fn sanitized(mut self) -> Self {
        self.value = if self.value.is_finite() {
            self.value.clamp(Self::RANGE.0, Self::RANGE.1)
        } else {
            Self::default().value
        };
        self
    }

    /// Whether `member` moves with the rest.
    pub fn follows(&self, member: &str) -> bool {
        self.sync && !self.own.iter().any(|o| o == member)
    }
}

/// The app's styles, the default first.
pub const STYLES: &[&str] = &["neumorphic", "neubrutalism", "acrylic"];

/// What a style comes with besides its shapes, for those who let it say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StyleDefaults {
    /// The shared opacity.
    pub opacity: f64,
    /// The interface and the monospace font.
    pub font: &'static str,
    /// Arch's package with that font.
    pub font_package: &'static str,
}

/// The defaults of a style, by its name in [`STYLES`].
pub fn style_defaults(style: &str) -> StyleDefaults {
    let (font, font_package) = match style {
        "neubrutalism" => ("MonaspiceAr Nerd Font", "otf-monaspace-nerd"),
        _ => ("0xProto Nerd Font", "ttf-0xproto-nerd"),
    };
    let opacity = if style == "acrylic" { ACRYLIC_OPACITY } else { 1.0 };
    StyleDefaults { opacity, font, font_package }
}

/// The fonts that can be the style's.
pub const STYLE_FONTS: &[&str] = &["interface", "mono"];

/// The acrylic style's window opacity unless set.
pub const ACRYLIC_OPACITY: f64 = 0.65;
/// The range the acrylic style's window opacity can be set in. Under 0.3 a
/// busy wallpaper wins over the text.
pub const ACRYLIC_OPACITIES: (f64, f64) = (0.3, 0.95);

/// Where the plugin is installed from unless someone says otherwise.
pub const DEFAULT_PLUGIN_REPO: &str = "https://github.com/ManofJELLO/HyprWindowShade";

/// The plugin's name as hyprpm lists it.
pub const DEFAULT_PLUGIN_NAME: &str = "HyprWindowShade";

impl Default for Settings {
    fn default() -> Self {
        Self {
            config_path: paths::default_lua_config().to_string_lossy().into_owned(),
            backups_to_keep: 10,
            dismissed_notices: Vec::new(),
            reload_after_save: false,
            reload_shaders_after_edit: false,
            live_shader_edits: true,
            live_look_edits: true,
            plugin_repo_url: DEFAULT_PLUGIN_REPO.to_string(),
            plugin_name: DEFAULT_PLUGIN_NAME.to_string(),
            colors: crate::colors::ColorSettings::default(),
            wallpaper: crate::walls::WallSettings::default(),
            font: String::new(),
            font_follow: Vec::new(),
            font_by_style: Vec::new(),
            style: STYLES[0].to_string(),
            style_own: Vec::new(),
            floats_offered: false,
            claude_theme_was: None,
            acrylic_opacity: ACRYLIC_OPACITY,
            caret: false,
            fsc: crate::fsc::FscSettings::default(),
            keys: crate::desktop_keys::KeySettings::default(),
            bar: crate::bar::BarSettings::default(),
            opacity: OpacitySync::default(),
            lock: crate::lock::LockSettings::default(),
            idle: crate::idle::IdleSettings::default(),
            night: crate::night_light::NightSettings::default(),
        }
    }
}

impl Settings {
    /// Where the settings file lives.
    pub fn path() -> std::path::PathBuf {
        paths::app_config_dir().join("settings.toml")
    }

    /// Load settings, falling back to defaults when the file is absent.
    ///
    /// A malformed file is reported rather than silently replaced, so a typo
    /// does not quietly reset someone's config path.
    pub fn load() -> (Self, Option<String>) {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(text) => match Settings::parse(&text) {
                Ok(s) => (s, None),
                Err(e) => (
                    Settings::default(),
                    Some(format!(
                        "{} could not be read ({e}); using defaults and leaving the file alone",
                        paths::contract(&path)
                    )),
                ),
            },
            // Only a file that is not there yet means starting out: one that
            // cannot be read is reported, and left for the next save to keep.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Settings::default(), None),
            Err(e) => (
                Settings::default(),
                Some(format!(
                    "{} could not be read ({e}); using defaults and leaving the file alone",
                    paths::contract(&path)
                )),
            ),
        }
    }

    /// Settings as a file has them. One from before the shared opacity, or
    /// from before it could follow the style, keeps what it was set to: the
    /// defaults for those are for someone starting out.
    fn parse(text: &str) -> std::result::Result<Self, toml::de::Error> {
        let mut s = toml::from_str::<Settings>(text)?.sanitized();
        let raw: toml::Table = toml::from_str(text)?;
        match raw.get("opacity").and_then(toml::Value::as_table) {
            None => s.opacity.sync = false,
            Some(t) if !t.contains_key("by_style") && s.opacity.sync => {
                let styles = style_defaults(&s.style).opacity;
                s.opacity.by_style = (s.opacity.value - styles).abs() <= 0.005;
            }
            Some(_) => {}
        }
        Ok(s)
    }

    /// Write settings back out.
    pub fn save(&self) -> Result<()> {
        let path = Self::path();
        let text = toml::to_string_pretty(self)
            .map_err(|e| Error::other(format!("could not encode settings: {e}")))?;
        paths::write_atomic(&path, &text)
    }

    fn sanitized(mut self) -> Self {
        self.backups_to_keep = self.backups_to_keep.clamp(0, 200);
        if self.config_path.trim().is_empty() {
            self.config_path = Settings::default().config_path;
        }
        if self.plugin_repo_url.trim().is_empty() {
            self.plugin_repo_url = DEFAULT_PLUGIN_REPO.to_string();
        }
        if self.plugin_name.trim().is_empty() {
            self.plugin_name = DEFAULT_PLUGIN_NAME.to_string();
        }
        if !STYLES.contains(&self.style.as_str()) {
            self.style = STYLES[0].to_string();
        }
        self.acrylic_opacity = if self.acrylic_opacity.is_finite() {
            self.acrylic_opacity.clamp(ACRYLIC_OPACITIES.0, ACRYLIC_OPACITIES.1)
        } else {
            ACRYLIC_OPACITY
        };
        self.colors = self.colors.sanitized();
        self.wallpaper = self.wallpaper.sanitized();
        self.fsc = self.fsc.sanitized();
        self.keys = self.keys.sanitized();
        self.bar = self.bar.sanitized();
        self.opacity = self.opacity.sanitized();
        self.lock = self.lock.sanitized();
        self.idle = self.idle.sanitized();
        self.night = self.night.sanitized();
        self.font_by_style.retain(|f| STYLE_FONTS.contains(&f.as_str()));
        self
    }

    /// The config path with `~` expanded.
    pub fn resolved_config_path(&self) -> std::path::PathBuf {
        paths::expand(&self.config_path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_point_at_the_hyprland_lua_config() {
        let s = Settings::default();
        assert!(s.config_path.ends_with("hyprland.lua"));
        assert_eq!(s.backups_to_keep, 10);
    }

    #[test]
    fn a_partial_file_keeps_the_other_defaults() {
        let s: Settings = toml::from_str("backups_to_keep = 3\n").unwrap();
        assert_eq!(s.backups_to_keep, 3);
        assert!(s.live_shader_edits);
    }

    #[test]
    fn absurd_values_are_clamped() {
        let s: Settings = toml::from_str("backups_to_keep = 99999\n").unwrap();
        assert_eq!(s.sanitized().backups_to_keep, 200);
    }

    #[test]
    fn an_older_file_keeps_the_opacity_it_was_set_to() {
        let of = |text: &str| Settings::parse(text).unwrap().opacity;
        assert!(Settings::default().opacity.sync && Settings::default().opacity.by_style);
        assert!(!of("style = \"acrylic\"\n").sync, "never had one");
        let own = of("style = \"acrylic\"\n[opacity]\nsync = true\nvalue = 0.8\n");
        assert!(own.sync && !own.by_style && own.value == 0.8);
        assert!(of("style = \"acrylic\"\n[opacity]\nsync = true\nvalue = 0.65\n").by_style);
        assert!(!of("[opacity]\nsync = true\nvalue = 1.0\nby_style = false\n").by_style);
    }

    #[test]
    fn a_bar_with_readings_shows_the_first_beside_the_notification_mark() {
        let of = |text: &str| Settings::parse(text).unwrap().bar;
        let one = of("[bar]\nmodules = [\"clock\", \"gpu_temp\", \"power\"]\n");
        assert_eq!(one.modules, ["clock", "notifications"]);
        assert_eq!(one.stat, "gpu_temp");
        let two = of("[bar]\nmodules = [\"cpu\", \"memory\"]\n");
        assert_eq!((two.modules, two.stat), (vec!["notifications".to_string()], "cpu".into()));
        // As 0.36 wrote it, with the System module on the bar and off it.
        let on = of("[bar]\nmodules = [\"system\"]\nsystem_stat = \"memory\"\n");
        assert_eq!(on.stat, "memory");
        let off = of("[bar]\nmodules = [\"notifications\"]\nsystem_stat = \"memory\"\n");
        assert_eq!(off.stat, "none");
        // Once chosen, it is kept.
        let text = toml::to_string(&Settings { bar: on, ..Settings::default() }).unwrap();
        assert!(!text.contains("system_stat"));
        assert_eq!(Settings::parse(&text).unwrap().bar.stat, "memory");
    }

    #[test]
    fn acrylic_opacity_defaults_and_stays_in_range() {
        let s: Settings = toml::from_str("").unwrap();
        assert_eq!(s.sanitized().acrylic_opacity, ACRYLIC_OPACITY);
        let s: Settings = toml::from_str("acrylic_opacity = 0.05\n").unwrap();
        assert_eq!(s.sanitized().acrylic_opacity, ACRYLIC_OPACITIES.0);
        let s: Settings = toml::from_str("acrylic_opacity = 4.0\n").unwrap();
        assert_eq!(s.sanitized().acrylic_opacity, ACRYLIC_OPACITIES.1);
    }

    #[test]
    fn an_unknown_style_falls_back_to_neumorphic() {
        let s: Settings = toml::from_str("style = \"bauhaus\"\n").unwrap();
        assert_eq!(s.sanitized().style, "neumorphic");
        let s: Settings = toml::from_str("style = \"neubrutalism\"\n").unwrap();
        assert_eq!(s.sanitized().style, "neubrutalism");
        let s: Settings = toml::from_str("style = \"acrylic\"\n").unwrap();
        assert_eq!(s.sanitized().style, "acrylic");
    }

    #[test]
    fn settings_round_trip_through_toml() {
        let mut s = Settings::default();
        s.reload_after_save = true;
        let text = toml::to_string_pretty(&s).unwrap();
        assert_eq!(toml::from_str::<Settings>(&text).unwrap(), s);
    }
}
