//! One color scheme for the whole desktop.
//!
//! A scheme comes from one of three places — a named palette, the wallpaper,
//! or a color the user picks — and is written for each app the user turns
//! on (see [`targets`]). The wallpaper path reads whichever wallpaper program
//! is running ([`wallpaper`]), samples it with ffmpeg ([`extract`]) and
//! builds a Material scheme from it ([`scheme`]), the way matugen does,
//! without needing matugen.
//!
//! Building and applying are separate. Building only reads, so the page can
//! show a scheme before anything changes; applying writes the files and asks
//! each app to reload. The last scheme applied is kept in
//! `~/.config/hyprcustard/colors/current.json`, which the app's own window
//! can wear.

pub mod adopt;
pub mod claude;
pub mod extract;
pub mod follow;
pub mod gtk_theme;
pub mod hyprtoolkit;
pub mod named;
pub mod papirus;
pub mod pins;
pub mod qt_style;
pub mod scheme;
pub mod starship;
pub mod targets;
pub mod toolkits;
pub mod wallpaper;

use std::path::{Path, PathBuf};

use material_colors::color::Rgb;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
pub use named::Named;
pub use scheme::Scheme;

/// What the user chose on the Colors page. Stored in `settings.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorSettings {
    /// `scheme:<id>`, `wallpaper`, or `color:#rrggbb`.
    pub source: String,
    /// How a seed becomes a scheme: one of [`scheme::STYLES`].
    pub style: String,
    /// Dark surfaces rather than light, for a wallpaper or a picked color.
    /// A named palette is whichever it is.
    pub dark: bool,
    /// Mid-tone surfaces instead: the primary's hue, muted, between light
    /// and dark, with light text as in a dark scheme. Implies `dark`.
    pub mid: bool,
    /// A light scheme's background tone, 87 (light gray) to 98 (white).
    pub light_tone: f64,
    /// A dark scheme's background tone, 2 (black) to 20.
    pub dark_tone: f64,
    /// How muted a mid scheme's surfaces are, 0 (the most color) to 1
    /// (gray). In place of `surface_tint`, for mid.
    pub mid_muted: f64,
    /// -1 (softer) to 1 (sharper).
    pub contrast: f64,
    /// Which of a wallpaper's colors to build on: `prominent` or `colorful`.
    pub pick: String,
    /// The monitor whose wallpaper counts; empty for the first one.
    pub monitor: String,
    /// When the wallpaper plays from a folder, read the whole folder rather
    /// than only what is showing — one scheme that suits every clip.
    pub whole_folder: bool,
    /// For the wallpaper, tint the surfaces with the wallpaper's own cast —
    /// its shadows for a dark scheme, its highlights for a light one —
    /// rather than with the seed's hue, as Material and matugen do.
    pub wallpaper_surfaces: bool,
    /// For the wallpaper, turn the seed's hue by this many degrees before
    /// building, -180 to 180: a photo's grading can make a yellow read as
    /// orange.
    pub hue_nudge: f64,
    /// For the wallpaper, build secondary, tertiary and base16's accents —
    /// what terminals and prompts color with — from the wallpaper's three
    /// main hues, rather than from the style and base16's fixed eight.
    pub wallpaper_accents: bool,
    /// How strongly surfaces are tinted, for anything built from a seed: 1
    /// is Material's own, 0 gray, up to [`scheme::MAX_TINT`].
    pub surface_tint: f64,
    /// Opacity for bar and popup backgrounds, 0.3 to 1.
    pub opacity: f64,
    /// Opacity for terminal backgrounds (kitty, Ghostty), 0.3 to 1; none
    /// leaves it to the terminals' own configs.
    pub terminal_opacity: Option<f64>,
    /// Targets turned off. Everything else that is installed is written.
    pub off: Vec<String>,
    /// While following the wallpaper, the shortest time between two changes
    /// of colors, in minutes, so a fast slideshow does not make the desktop
    /// flicker. 0 to 240.
    pub min_minutes: u32,
    /// How the watcher is started at login: `hyprland` or `systemd`.
    pub start_with: String,
}

/// The colors come from the wallpaper, shaped the way the app's author runs
/// them. Everything is there to change on the Colors page.
impl Default for ColorSettings {
    fn default() -> Self {
        Self {
            source: "wallpaper".into(),
            style: "content".into(),
            dark: true,
            mid: false,
            light_tone: scheme::LIGHT_TONE,
            dark_tone: scheme::DARK_TONE,
            mid_muted: scheme::MID_MUTED,
            contrast: 0.5,
            pick: "colorful".into(),
            monitor: String::new(),
            whole_folder: false,
            wallpaper_surfaces: true,
            hue_nudge: 25.0,
            wallpaper_accents: true,
            surface_tint: 2.0,
            opacity: 1.0,
            terminal_opacity: None,
            off: Vec::new(),
            min_minutes: 5,
            start_with: "hyprland".into(),
        }
    }
}

impl ColorSettings {
    /// A scheme that needs no wallpaper, for drawing something before any
    /// colors have been applied.
    pub fn plain() -> Self {
        Self {
            source: "scheme:gruvbox-dark".into(),
            style: "tonal-spot".into(),
            contrast: 0.0,
            hue_nudge: 0.0,
            surface_tint: 1.0,
            ..Self::default()
        }
    }

    /// Bring anything out of range back into it.
    pub fn sanitized(mut self) -> Self {
        self.contrast =
            if self.contrast.is_finite() { self.contrast.clamp(-1.0, 1.0) } else { 0.0 };
        self.hue_nudge =
            if self.hue_nudge.is_finite() { self.hue_nudge.clamp(-180.0, 180.0) } else { 0.0 };
        self.surface_tint = if self.surface_tint.is_finite() {
            self.surface_tint.clamp(0.0, scheme::MAX_TINT)
        } else {
            1.0
        };
        self.opacity = if self.opacity.is_finite() { self.opacity.clamp(0.3, 1.0) } else { 1.0 };
        self.terminal_opacity =
            self.terminal_opacity.filter(|o| o.is_finite()).map(|o| o.clamp(0.3, 1.0));
        let level = |v: f64, (lo, hi): (f64, f64), or: f64| {
            if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                or
            }
        };
        self.light_tone = level(self.light_tone, scheme::LIGHT_TONES, scheme::LIGHT_TONE);
        self.dark_tone = level(self.dark_tone, scheme::DARK_TONES, scheme::DARK_TONE);
        self.mid_muted = level(self.mid_muted, (0.0, 1.0), scheme::MID_MUTED);
        if !scheme::STYLES.iter().any(|(id, ..)| *id == self.style) {
            self.style = "tonal-spot".into();
        }
        if !matches!(self.pick.as_str(), "prominent" | "colorful") {
            self.pick = "prominent".into();
        }
        self.min_minutes = self.min_minutes.min(240);
        // Mid is a dark scheme as apps see it: light text on its surfaces.
        if self.mid {
            self.dark = true;
        }
        if !matches!(self.start_with.as_str(), "hyprland" | "systemd") {
            self.start_with = "hyprland".into();
        }
        self
    }
}

/// A scheme built and ready to look at, with how it was arrived at.
#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    /// The scheme.
    pub scheme: Scheme,
    /// A wallpaper's best seed colors, best first; empty for other sources.
    pub candidates: Vec<String>,
    /// The wallpaper read, when the source is the wallpaper.
    pub wallpaper: Option<wallpaper::Wallpaper>,
    /// One line on where the colors came from, for the page.
    pub from: String,
    /// The monitors, when the wallpaper was looked for.
    pub monitors: Vec<String>,
}

/// Build the scheme the settings describe. Reads only.
///
/// For the wallpaper this runs ffmpeg, which takes a moment — call it off
/// the UI thread.
pub fn build(settings: &ColorSettings, palettes: &[Named]) -> Result<Built> {
    let s = settings.clone().sanitized();
    if let Some(id) = s.source.strip_prefix("scheme:") {
        let n = palettes
            .iter()
            .find(|n| n.id == id)
            .ok_or_else(|| Error::other(format!("there is no color scheme called `{id}`")))?;
        return Ok(Built {
            scheme: n.scheme(),
            candidates: Vec::new(),
            wallpaper: None,
            from: format!("The {} palette", n.name),
            monitors: Vec::new(),
        });
    }
    if let Some(hex) = s.source.strip_prefix("color:") {
        let seed =
            scheme::parse(hex).ok_or_else(|| Error::other(format!("{hex:?} is not a color")))?;
        return Ok(Built {
            scheme: scheme::from_seed_with(
                &scheme::hex(seed),
                seed,
                &s.style,
                s.dark,
                s.contrast,
                &scheme::Shaping {
                    tint: s.surface_tint,
                    mid: s.mid,
                    light_tone: s.light_tone,
                    dark_tone: s.dark_tone,
                    mid_muted: s.mid_muted,
                    ..Default::default()
                },
            ),
            candidates: Vec::new(),
            wallpaper: None,
            from: format!("Built from {}", scheme::hex(seed)),
            monitors: Vec::new(),
        });
    }
    if s.source != "wallpaper" {
        return Err(Error::other(format!("unknown color source `{}`", s.source)));
    }
    build_from(&s, &wallpaper::detect())
}

/// [`build`] from the wallpaper, with what is on screen already known.
pub fn build_from(settings: &ColorSettings, found: &wallpaper::Found) -> Result<Built> {
    let s = settings.clone().sanitized();
    let w = found.for_monitor(&s.monitor).cloned().ok_or_else(|| {
        let why = if found.unreadable.is_empty() {
            "No wallpaper program is running that hyprcustard can read — it reads \
             mpvpaper, swaybg, hyprpaper, swww, awww and wpaperd."
                .to_string()
        } else {
            format!(
                "Something is drawing the background ({}), but hyprcustard cannot tell \
                 which file it is showing. It reads mpvpaper, swaybg, hyprpaper, swww, \
                 awww and wpaperd.",
                found.unreadable.join(", ")
            )
        };
        Error::other(why)
    })?;
    let (pixels, what) = match (w.folder(), w.file()) {
        (Some(dir), _) if s.whole_folder => {
            (extract::sample_folder(dir)?, display(dir) + " (every file)")
        }
        (_, Some(file)) => (extract::sample(file)?, display(file)),
        (Some(dir), None) => (extract::sample_folder(dir)?, display(dir) + " (every file)"),
        (None, None) => {
            return Err(Error::other(format!(
                "{} is showing {}, which is not there any more",
                w.program,
                crate::paths::contract(&w.path)
            )))
        }
    };
    let ranked = extract::candidates(&pixels);
    let picked = extract::pick(&ranked, &s.pick);
    let seed = scheme::turn_hue(picked, s.hue_nudge);
    let shaping = scheme::Shaping {
        cast: s.wallpaper_surfaces.then(|| extract::cast(&pixels, s.dark)),
        tint: s.surface_tint,
        mid: s.mid,
        light_tone: s.light_tone,
        dark_tone: s.dark_tone,
        mid_muted: s.mid_muted,
        // Turned with the seed, so a nudge moves the whole picture's colors.
        hues: if s.wallpaper_accents {
            extract::hues(&pixels)
                .into_iter()
                .map(|h| scheme::Hue { hue: (h.hue + s.hue_nudge).rem_euclid(360.0), ..h })
                .collect()
        } else {
            Vec::new()
        },
    };
    let mut built = scheme::from_seed_with(&what, seed, &s.style, s.dark, s.contrast, &shaping);
    // The page marks the candidate the scheme came from, so the source stays
    // the one picked; `source_color` is the seed actually built on.
    built.source = scheme::hex(picked);
    let on = w.monitor.clone().map(|m| format!(" on {m}")).unwrap_or_default();
    Ok(Built {
        scheme: built,
        candidates: ranked.into_iter().map(scheme::hex).collect(),
        from: format!("{what}, shown by {}{on}", w.program),
        wallpaper: Some(w),
        monitors: found.monitors.clone(),
    })
}

fn display(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| crate::paths::contract(p))
}

/// Where the last applied scheme is kept.
pub fn current_path() -> PathBuf {
    crate::paths::app_config_dir().join("colors").join("current.json")
}

/// The last applied scheme, if there is one.
pub fn current() -> Option<Scheme> {
    let text = std::fs::read_to_string(current_path()).ok()?;
    serde_json::from_str(&text).ok()
}

/// The choices a scheme was built from, kept as it is applied: building it
/// again later may not give the same one, as the wallpaper changes and so do
/// the choices on the page.
#[derive(serde::Serialize, serde::Deserialize)]
struct MadeFrom {
    /// The scheme, whole: one applied without saying what made it leaves
    /// this behind, and it must not be taken for that one's.
    scheme: Scheme,
    choices: crate::preset::ColorChoices,
}

fn made_from_path() -> PathBuf {
    crate::paths::app_config_dir().join("colors").join("made-from.json")
}

/// Keep what `scheme`, now applied, was built from.
pub fn keep_choices(scheme: &Scheme, settings: &ColorSettings) -> Result<()> {
    let path = made_from_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    let made =
        MadeFrom { scheme: scheme.clone(), choices: crate::preset::ColorChoices::of(settings) };
    crate::paths::write_atomic(&path, &serde_json::to_string_pretty(&made)?)
}

/// The choices `scheme` was built from, if it was kept as it was applied.
pub fn choices_of(scheme: &Scheme) -> Option<crate::preset::ColorChoices> {
    let text = std::fs::read_to_string(made_from_path()).ok()?;
    let made: MadeFrom = serde_json::from_str(&text).ok()?;
    (made.scheme == *scheme).then_some(made.choices)
}

/// What applying did, target by target.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Applied {
    /// Targets whose file was written, with how the reload went, if there
    /// was one.
    pub written: Vec<(String, Option<String>)>,
    /// Written, but the app's config does not load the file yet.
    pub unwired: Vec<String>,
    /// Targets that could not be written, with why.
    pub failed: Vec<(String, String)>,
}

impl Applied {
    /// One line for a notification.
    pub fn summary(&self, scheme: &str) -> String {
        let names: Vec<&str> = self.written.iter().map(|(n, _)| n.as_str()).collect();
        let mut out = if names.is_empty() {
            format!("Saved {scheme} — no apps are turned on")
        } else {
            format!("Applied {scheme} to {}", names.join(", "))
        };
        if !self.unwired.is_empty() {
            out.push_str(&format!(
                ". {} not load the colors yet — see the Colors page",
                if self.unwired.len() == 1 {
                    format!("{} does", self.unwired[0])
                } else {
                    format!("{} do", self.unwired.join(", "))
                }
            ));
        }
        for (name, why) in &self.failed {
            out.push_str(&format!(". {name}: {why}"));
        }
        let trouble: Vec<String> = self
            .written
            .iter()
            .filter_map(|(n, r)| {
                r.as_ref().filter(|r| r.starts_with("could not")).map(|r| format!("{n} {r}"))
            })
            .collect();
        if !trouble.is_empty() {
            out.push_str(&format!(". {}", trouble.join("; ")));
        }
        out
    }
}

/// Write a scheme for every target turned on, reload the apps that load it,
/// and keep it as the current scheme.
pub fn apply(
    built: &Scheme,
    settings: &ColorSettings,
    list: &[targets::Target],
) -> Result<Applied> {
    let path = current_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    crate::paths::write_atomic(&path, &serde_json::to_string_pretty(built)?)?;

    let mut out = Applied::default();
    for t in list.iter().filter(|t| t.installed && !settings.off.iter().any(|o| o == t.id)) {
        if let Err(e) = targets::write(t, built, settings) {
            out.failed.push((t.name.to_string(), e.to_string()));
            continue;
        }
        if t.wired {
            out.written.push((t.name.to_string(), targets::reload(t, built)));
        } else {
            out.written.push((t.name.to_string(), None));
            out.unwired.push(t.name.to_string());
        }
    }
    // Custard for GTK wears the app's look, its colors included, once it
    // has been used: the watcher applies schemes with no app open. Not in
    // the unit tests, which share one theme folder and would race over it
    // with the session's own test of it.
    let dir = gtk_theme::dir();
    if !cfg!(test) && gtk_theme::ours(&dir) {
        let look = hyprtoolkit::Look::saved(built);
        let desk = toolkits::Desktop::read(&crate::paths::apps_config_home());
        if let Err(e) = gtk_theme::write(&dir, &look, &desk) {
            out.failed.push(("GTK (Custard)".to_string(), e.to_string()));
        }
    }
    let home = crate::paths::apps_config_home();
    if !cfg!(test) && gtk_theme::shapes_on(&home) {
        if let Err(e) = gtk_theme::write_shapes(&home, &hyprtoolkit::Look::saved(built)) {
            out.failed.push(("libadwaita (Custard)".to_string(), e.to_string()));
        }
    }
    Ok(out)
}

/// A seed color from text, for a picked color.
pub fn seed(text: &str) -> Option<Rgb> {
    scheme::parse(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_source_builds_without_touching_anything() {
        let b = build(&ColorSettings::plain(), &named::builtins()).unwrap();
        assert_eq!(b.scheme.name, "Gruvbox Dark");
        assert!(b.candidates.is_empty());
        assert!(b.wallpaper.is_none());
    }

    #[test]
    fn a_picked_color_builds_in_the_chosen_mode() {
        let s = ColorSettings { source: "color:#6750a4".into(), dark: false, ..Default::default() };
        let b = build(&s, &[]).unwrap();
        assert!(!b.scheme.dark);
        assert_eq!(b.scheme.source, "#6750a4");
    }

    #[test]
    fn bad_sources_are_explained() {
        let e = build(&ColorSettings { source: "scheme:nope".into(), ..Default::default() }, &[])
            .unwrap_err();
        assert!(e.to_string().contains("nope"));
        let e = build(&ColorSettings { source: "color:blue".into(), ..Default::default() }, &[])
            .unwrap_err();
        assert!(e.to_string().contains("blue"));
        assert!(build(&ColorSettings { source: "moon".into(), ..Default::default() }, &[]).is_err());
    }

    #[test]
    fn settings_are_kept_in_range() {
        let s = ColorSettings {
            contrast: 9.0,
            opacity: 0.0,
            style: "plaid".into(),
            pick: "loudest".into(),
            ..Default::default()
        }
        .sanitized();
        assert_eq!((s.contrast, s.opacity), (1.0, 0.3));
        assert_eq!(s.style, "tonal-spot");
        assert_eq!(s.pick, "prominent");
    }

    #[test]
    fn apply_writes_only_installed_targets_that_are_on() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("config");
        let mut list = targets::all(&home, &home.join("hypr").join("hyprland.lua"));
        for t in &mut list {
            // Pretend every app is installed and none is running or wired,
            // so nothing is signaled.
            t.installed = true;
            t.wired = false;
        }
        let settings = ColorSettings { off: vec!["kitty".into()], ..Default::default() };
        let scheme = named::builtins()[0].scheme();
        let done = apply(&scheme, &settings, &list).unwrap();
        assert!(done.written.iter().all(|(n, r)| n != "kitty" && r.is_none()));
        assert_eq!(done.written.len(), list.len() - 1);
        assert!(!list.iter().find(|t| t.id == "kitty").unwrap().file.exists());
        assert!(list.iter().find(|t| t.id == "waybar").unwrap().file.is_file());
        assert_eq!(current().unwrap(), scheme);
        assert!(done.summary("Gruvbox Dark").contains("not load the colors yet"));
    }

    #[test]
    fn the_summary_reads_naturally() {
        let a = Applied {
            written: vec![("Hyprland".into(), Some("reloaded".into())), ("Waybar".into(), None)],
            unwired: vec!["Waybar".into()],
            failed: vec![],
        };
        assert_eq!(
            a.summary("Nord"),
            "Applied Nord to Hyprland, Waybar. Waybar does not load the colors yet — see the Colors page"
        );
    }
}
