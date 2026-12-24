//! The GTK and Qt page's half of the session: GTK 3 and Kvantum themes,
//! and Custard, hyprcustard's own Qt style.
//!
//! Finding the themes reads every theme folder, so it happens when the page
//! asks. Setting one writes at once. Previews are drawn by the GUI on a
//! thread, from a [`PreviewJob`] made here.

use serde_json::{json, Value};

use super::Session;
use crate::colors::targets;
use crate::colors::{self, gtk_theme, pins, toolkits};
use crate::error::{Error, Result};
use crate::fonts;
use crate::look;
use crate::paths;
use crate::settings::{style_defaults, STYLES};
use crate::toolkit_themes::{self as tt, PreviewJob};

/// What the page last found.
#[derive(Debug, Clone, Default)]
pub(super) struct ToolkitScan {
    pub gtk: Vec<tt::GtkTheme>,
    pub kvantum: Vec<tt::KvantumTheme>,
    /// Lines in the Hyprland config that set the GTK theme each time it runs.
    pub gtk_pins: Vec<pins::Pin>,
    /// The GTK theme in use.
    pub gtk_now: String,
    /// Whether GTK is told to prefer dark versions.
    pub prefer_dark: bool,
    /// What Qt draws with.
    pub qt_now: tt::QtNow,
    /// The palette Custard draws in.
    pub custard_palette: Option<std::path::PathBuf>,
    /// The desktop's fonts.
    pub fonts: Option<fonts::SystemFonts>,
    /// Whether adw-gtk3, which Custard for GTK is built on, is installed.
    pub custard_gtk_base: bool,
    /// Whether libadwaita apps wear the app's look.
    pub adwaita_on: bool,
}

/// What the page has cards for, as installed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Found {
    pub gtk: bool,
    pub adwaita: bool,
    pub kvantum: bool,
    pub custard: bool,
}

/// What is installed. Read with the rest of the desk's facts, not on every
/// state.
pub(super) fn installed() -> Found {
    Found {
        gtk: tt::gtk_installed(),
        adwaita: tt::adwaita_installed(),
        kvantum: tt::kvantum_installed(),
        custard: tt::custard_installed(),
    }
}

/// The page's entry in the state's `toolkitsFound`.
pub(super) fn found_view(f: Found) -> Value {
    json!({
        "gtk": f.gtk,
        "adwaita": f.adwaita,
        "kvantum": f.kvantum,
        "custard": f.custard,
        "any": f.gtk || f.adwaita || f.kvantum || f.custard,
    })
}

/// Why a style's font cannot be used, and what has it.
pub(super) fn not_installed(style: &crate::settings::StyleDefaults) -> String {
    format!("{} is not installed. On Arch it is in {}", style.font, style.font_package)
}

impl Session {
    pub(super) fn toolkits_command(
        &mut self,
        name: &str,
        payload: &Value,
    ) -> Result<Option<String>> {
        // A theme sets GTK's too, with the page perhaps never opened.
        // `refresh` scans below.
        if name != "toolkits.refresh" && self.desk.toolkit_scan.is_none() {
            self.scan_toolkits();
        }
        let home = paths::apps_config_home();
        let keep = self.settings.backups_to_keep;
        let theme = || {
            payload
                .get("theme")
                .and_then(Value::as_str)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .ok_or_else(|| Error::other(format!("{name} needs a theme")))
        };
        let result = match name {
            "toolkits.refresh" => Ok(None),
            "toolkits.useGtk" => {
                let theme = theme()?;
                let found = self.gtk_theme(&theme);
                tt::use_gtk(&home, &theme, keep)?;
                let mut msg = format!(
                    "GTK 3 apps now use {theme}, set in gsettings and GTK's settings.ini. Most \
                     open ones switch at once; the rest when they next start"
                );
                if let Some(t) = found.filter(|t| !t.follows) {
                    if colors::current().is_some() && !self.color_target_off("gtk3") {
                        msg.push_str(&format!(
                            ". {} has colors of its own, so GTK 3 apps no longer follow your \
                             color scheme; libadwaita apps still do",
                            t.name
                        ));
                    }
                }
                msg.push_str(&self.gtk_pins_note());
                Ok(Some(msg))
            }
            "toolkits.useCustardGtk" => {
                let desk = toolkits::Desktop::read(&home);
                gtk_theme::write(&gtk_theme::dir(), &self.app_look(), &desk)?;
                tt::use_gtk(&home, gtk_theme::NAME, keep)?;
                let mut msg = format!(
                    "GTK apps now use Custard, in this app's {} look, set in gsettings and GTK's \
                     settings.ini. It follows this app's theme, style and colors from now on. \
                     Most open GTK 3 apps switch at once; the rest when they next start",
                    super::style::label(&self.settings.style)
                );
                if tt::adwaita_installed() && !gtk_theme::shapes_on(&home) {
                    msg.push_str(". Apps built on libadwaita have a switch of their own below");
                }
                msg.push_str(&self.gtk_pins_note());
                Ok(Some(msg))
            }
            "toolkits.adwaita" => {
                let on = payload.get("on").and_then(Value::as_bool).unwrap_or(false);
                if on {
                    let aside = gtk_theme::use_shapes(&home, &self.app_look(), keep)?;
                    let mut msg = format!(
                        "libadwaita apps now wear this app's {} look, loaded in \
                         gtk-4.0/gtk.css. It follows this app's theme, style and colors from now \
                         on. Open apps change when they next start",
                        super::style::label(&self.settings.style)
                    );
                    if let Some(backup) = aside {
                        msg.push_str(&format!(
                            ". Your gtk.css was a whole theme, so it was set aside, in {}",
                            paths::contract(&backup)
                        ));
                    }
                    Ok(Some(msg))
                } else {
                    gtk_theme::drop_shapes(&home, keep)?;
                    Ok(Some(
                        "libadwaita apps have their own shapes again as they next start".into(),
                    ))
                }
            }
            "toolkits.useKvantum" => {
                let theme = theme()?;
                let desk = toolkits::Desktop::read(&home);
                let base = toolkits::kvantum_named(&home, &desk, &theme).ok_or_else(|| {
                    Error::other(format!("there is no Kvantum theme called {theme}"))
                })?;
                let recolor = payload.get("recolor").and_then(Value::as_bool).unwrap_or(false);
                let (changed, mut msg) = if recolor {
                    let scheme = self.kvantum_scheme().ok_or_else(|| {
                        Error::other("there is no color scheme to recolor it with: apply one on the Colors page first")
                    })?;
                    let changed = tt::use_kvantum_recolored(&home, &base, &scheme, keep)?;
                    (changed, format!("Qt apps now use {theme}, recolored with {}", scheme.name))
                } else {
                    (tt::use_kvantum(&home, &theme, keep)?, format!("Qt apps now use {theme}"))
                };
                msg.push_str(", from the next time each one starts");
                if !changed.is_empty() {
                    msg.push_str(&format!(
                        ". Kvantum is now the style in {}",
                        changed.join(" and ")
                    ));
                }
                let now = tt::qt_now(&home, &desk);
                if let Some(o) = now.style_override.as_deref().filter(|o| *o != "kvantum") {
                    msg.push_str(&format!(
                        ". But QT_STYLE_OVERRIDE is set to {o}, which Qt follows over qt6ct: the \
                         Colors page can take it out"
                    ));
                } else if !now.uses_kvantum() {
                    msg.push_str(&format!(
                        ". But Qt apps are not reading qt6ct's settings (QT_QPA_PLATFORMTHEME is \
                         {}), so they will not draw with Kvantum until it is set to qt6ct",
                        now.platform.as_deref().map_or("not set".into(), |p| format!("{p:?}"))
                    ));
                }
                Ok(Some(msg))
            }
            "toolkits.useCustard" => {
                let desk = toolkits::Desktop::read(&home);
                let changed = tt::use_custard(&home, keep)?;
                let now = tt::qt_now(&home, &desk);
                let mut msg =
                    String::from("Qt apps now use Custard, from the next time each one starts");
                if !changed.is_empty() {
                    msg.push_str(&format!(". It is now the style in {}", changed.join(" and ")));
                }
                if let Some(o) =
                    now.style_override.as_deref().filter(|o| !o.eq_ignore_ascii_case(tt::CUSTARD))
                {
                    msg.push_str(&format!(
                        ". But QT_STYLE_OVERRIDE is set to {o}, which Qt follows over qt6ct: the \
                         Colors page can take it out"
                    ));
                } else if !now.uses_custard() {
                    if !now.styles.iter().any(|(ct, _)| ct == "qt6ct") {
                        msg = "qt6ct is not set up, so there is nowhere to make Custard the \
                               style: run qt6ct once, or set QT_STYLE_OVERRIDE=Custard in your \
                               Hyprland environment"
                            .into();
                    } else {
                        msg.push_str(&format!(
                            ". But Qt apps are not reading qt6ct's settings (QT_QPA_PLATFORMTHEME \
                             is {}), so they will not draw with Custard until it is set to qt6ct",
                            now.platform.as_deref().map_or("not set".into(), |p| format!("{p:?}"))
                        ));
                    }
                }
                if tt::custard_palette(&home).is_none() {
                    msg.push_str(
                        ". It draws in your color scheme once one is applied on the Colors page",
                    );
                }
                Ok(Some(msg))
            }
            "toolkits.custardPopups" => {
                let percent = payload
                    .get("opacity")
                    .and_then(Value::as_f64)
                    .ok_or_else(|| Error::other(format!("{name} needs an opacity")))?;
                tt::set_custard_popup_opacity(
                    &home,
                    percent.round().clamp(0.0, 100.0) as u8,
                    keep,
                )?;
                Ok(Some(
                    "Saved. Qt apps using Custard draw their next menu or tooltip with it".into(),
                ))
            }
            "toolkits.custardLook" => {
                let mut look = tt::custard_look(&home);
                if let Some(v) = payload.get("look").and_then(Value::as_str) {
                    look.look = v.to_string();
                }
                if let Some(v) = payload.get("opacity").and_then(Value::as_f64) {
                    look.opacity = v.round().clamp(0.0, 100.0) as u8;
                }
                if let Some(v) = payload.get("skip").and_then(Value::as_str) {
                    look.skip = tt::app_names(v);
                }
                tt::set_custard_look(&home, &look, keep)?;
                Ok(Some("Saved. Qt apps using Custard take it when they next start".into()))
            }
            "toolkits.fonts" => {
                let font = |key: &str| -> Result<fonts::Font> {
                    let f = payload.get(key);
                    let family = f.and_then(|f| f.get("family")).and_then(Value::as_str);
                    let size = f.and_then(|f| f.get("size")).and_then(Value::as_u64);
                    match (family, size) {
                        (Some(family), Some(size)) => {
                            Ok(fonts::Font { family: family.to_string(), size: size as u32 })
                        }
                        _ => Err(Error::other(format!("{name} needs {key}'s family and size"))),
                    }
                };
                let desktop = payload.get("desktop").and_then(Value::as_bool).unwrap_or(false);
                let (mut ui, mut mono) = (font("interface")?, font("mono")?);
                let by_style: Vec<String> = payload
                    .get("byStyle")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter(|f| crate::settings::STYLE_FONTS.contains(f))
                    .map(str::to_string)
                    .collect();
                if !by_style.is_empty() {
                    let own = style_defaults(&self.settings.style);
                    let here = fonts::installed(own.font);
                    // One that followed already goes on as it is until the
                    // font is there.
                    if !here && by_style.iter().any(|f| !self.settings.font_by_style.contains(f)) {
                        return Err(Error::other(not_installed(&own)));
                    }
                    for (key, f) in [("interface", &mut ui), ("mono", &mut mono)] {
                        if here && by_style.iter().any(|k| k == key) {
                            f.family = own.font.to_string();
                        }
                    }
                }
                if by_style != self.settings.font_by_style {
                    self.settings.font_by_style = by_style;
                    self.settings.save()?;
                }
                let mut changed = fonts::set(&home, &ui, &mono, desktop, keep)?;
                changed.extend(self.fonts_to_followers(&ui, &mono, None)?);
                if self.settings.font_by_style.iter().any(|f| f == "interface")
                    && self.style_font_to_fsc()?
                {
                    changed.push("Fishsticks & Custard's popup".into());
                }
                if changed.is_empty() {
                    return Ok(Some("Nothing needed changing".into()));
                }
                // Qt apps on qt6ct re-read their settings when its folder
                // changes; they take a new font that way, or when they
                // next start.
                toolkits::nudge_ct(&home.join("qt6ct"));
                Ok(Some(format!(
                    "Set in {}. GTK apps follow at once; Qt apps and terminals when they next start",
                    changed.join(", ")
                )))
            }
            "toolkits.fontFollow" => {
                let id = payload.get("id").and_then(Value::as_str).unwrap_or_default();
                let on = payload.get("on").and_then(Value::as_bool).unwrap_or(false);
                if matches!(id, "app" | "bar") {
                    return self.own_font(id == "bar", on);
                }
                let Some(&(id, label)) = fonts::FOLLOWERS.iter().find(|(f, _)| *f == id) else {
                    return Err(Error::other(format!("{id} cannot follow the fonts")));
                };
                self.settings.font_follow.retain(|f| f != id);
                if on {
                    self.settings.font_follow.push(id.to_string());
                }
                self.settings.save()?;
                let now = fonts::read(&home);
                let msg = if on {
                    let (Some(ui), Some(mono)) = (now.interface, now.mono) else {
                        return Ok(Some(format!(
                            "{label} will follow once the fonts above are set"
                        )));
                    };
                    self.fonts_to_followers(&ui, &mono, Some(id))?;
                    match id {
                        "hyprland" => format!(
                            "Hyprland's font is now {}: shown now, written to your config on Save",
                            ui.family
                        ),
                        _ => format!(
                            "{label} now loads {} from hyprcustard's file; new windows use it",
                            mono.family
                        ),
                    }
                } else if id == "hyprland" {
                    if self.look.values.remove("misc.font_family").is_some() && self.look_is_live()
                    {
                        self.resync_look()?;
                    }
                    "Hyprland no longer follows: its font goes back to your config's on Save".into()
                } else {
                    fonts::set_terminal(&home, id, None, keep)?;
                    targets::reload_terminal(id);
                    format!("{label} no longer follows: it uses its own config's font again")
                };
                Ok(Some(msg))
            }
            "toolkits.takePins" => {
                let files = self.take_out_pins(&["gtk-theme"])?;
                if files.is_empty() {
                    return Ok(Some("There was nothing to change".into()));
                }
                let mut msg = format!(
                    "Took the line that sets the GTK theme out of {}; it is commented out, \
                     marked as hyprcustard's",
                    files.join(", ")
                );
                // gsettings keeps what such a line last set.
                if let Ok(theme) = theme() {
                    tt::use_gtk(&home, &theme, keep)?;
                    msg.push_str(&format!(", and set {theme} again"));
                }
                Ok(Some(msg))
            }
            other => Err(Error::other(format!("unknown command `{other}`"))),
        };
        self.scan_toolkits();
        result
    }

    /// This window's font, or the bar's: the interface font, or kept as the
    /// family it is in now.
    fn own_font(&mut self, bar: bool, follow: bool) -> Result<Option<String>> {
        let family = if follow {
            String::new()
        } else {
            let now = fonts::read(&paths::apps_config_home()).interface;
            now.ok_or_else(|| Error::other("no interface font is set yet to keep"))?.family
        };
        if bar {
            self.run_command("bar.set", &json!({ "font": family }))?;
        } else {
            self.settings.font = family;
            self.settings.save()?;
        }
        self.scan_toolkits();
        let what = if bar { "The bar" } else { "hyprcustard" };
        Ok(Some(if follow {
            format!("{what} takes the interface font when it next starts")
        } else {
            format!("{what} keeps the font it has")
        }))
    }

    /// After a change of style: its font, for each of the desktop's that is
    /// the style's. Returns what could not be done.
    pub(super) fn fonts_to_style(&mut self) -> Vec<String> {
        let by_style = self.settings.font_by_style.clone();
        if by_style.is_empty() {
            return Vec::new();
        }
        let own = style_defaults(&self.settings.style);
        if !fonts::installed(own.font) {
            return vec![format!("the font: {}", not_installed(&own))];
        }
        let now = fonts::read(&paths::apps_config_home());
        let (Some(ui), Some(mono)) = (now.interface, now.mono) else {
            return vec!["the fonts, as none is set yet".into()];
        };
        let set = json!({
            "interface": ui, "mono": mono, "desktop": now.desktop, "byStyle": by_style,
        });
        match self.run_command("toolkits.fonts", &set) {
            Ok(_) => Vec::new(),
            Err(e) => vec![format!("the fonts ({e})")],
        }
    }

    /// The style's font for FSC's popup, where it is in the style and in no
    /// font of the user's own. Whether it changed.
    fn style_font_to_fsc(&mut self) -> Result<bool> {
        let path = crate::fsc::config_path();
        if !path.is_file() || !self.style_follows("fsc") {
            return Ok(false);
        }
        let font = style_defaults(&self.settings.style).font;
        let now = self.desk.fsc_values.get("ui.font").and_then(Value::as_str);
        let one_of_ours = |f: &str| STYLES.iter().any(|s| style_defaults(s).font == f);
        if !fonts::installed(font) || now.is_some_and(|f| f == font || !one_of_ours(f)) {
            return Ok(false);
        }
        self.write_fsc("ui.font", json!(font))
    }

    /// Give the apps that follow the Fonts card its fonts: all of them, or
    /// only `only`. Returns what changed, by name.
    pub(super) fn fonts_to_followers(
        &mut self,
        ui: &fonts::Font,
        mono: &fonts::Font,
        only: Option<&str>,
    ) -> Result<Vec<String>> {
        let home = paths::apps_config_home();
        let keep = self.settings.backups_to_keep;
        let mut changed = Vec::new();
        let follow = self.settings.font_follow.clone();
        for (id, label) in fonts::FOLLOWERS {
            if !follow.iter().any(|f| f == id) || only.is_some_and(|o| o != id) {
                continue;
            }
            if id == "hyprland" {
                let key = "misc.font_family";
                let value = look::parse(look::require(key)?, &Value::String(ui.family.clone()))?;
                if self.look.values.get(key) == Some(&value) {
                    continue;
                }
                if self.look_is_live() {
                    look::apply_live(&[(key, &value)])?;
                    self.live.look.insert(key.to_string(), value.clone());
                }
                self.look.values.insert(key.to_string(), value);
                changed.push("Hyprland (on Save)".into());
            } else if fonts::set_terminal(&home, id, Some(mono), keep)? {
                targets::reload_terminal(id);
                changed.push(label.to_string());
            }
        }
        Ok(changed)
    }

    pub(super) fn scan_toolkits(&mut self) {
        self.desk.toolkits_found = installed();
        let scan = self.read_toolkits();
        self.desk.qt_custard = scan.qt_now.uses_custard();
        self.desk.toolkit_scan = Some(scan);
    }

    /// What GTK and Qt are set to now, and what is installed for them.
    pub(super) fn read_toolkits(&self) -> ToolkitScan {
        let home = paths::apps_config_home();
        let desk = toolkits::Desktop::read(&home);
        let sources = colors::qt_style::hypr_sources(&self.settings.resolved_config_path());
        let prefer_dark = tt::gtk_prefers_dark(&home);
        // Custard for GTK has a card of its own.
        let ours = |t: &tt::GtkTheme| {
            t.id == gtk_theme::NAME
                && desk.find_theme(gtk_theme::NAME).is_some_and(|d| gtk_theme::ours(&d))
        };
        ToolkitScan {
            gtk: tt::gtk_themes(&desk, prefer_dark).into_iter().filter(|t| !ours(t)).collect(),
            custard_gtk_base: gtk_theme::base(&desk, true).is_some(),
            adwaita_on: gtk_theme::shapes_on(&home),
            kvantum: tt::kvantum_themes(&home, &desk),
            gtk_pins: pins::find(&sources).into_iter().filter(|p| p.key == "gtk-theme").collect(),
            qt_now: tt::qt_now(&home, &desk),
            custard_palette: tt::custard_palette(&home),
            fonts: Some(fonts::read(&home)),
            gtk_now: desk.gtk_theme,
            prefer_dark,
        }
    }

    fn gtk_theme(&self, id: &str) -> Option<tt::GtkTheme> {
        self.desk.toolkit_scan.as_ref()?.gtk.iter().find(|t| t.id == id).cloned()
    }

    fn color_target_off(&self, id: &str) -> bool {
        self.settings.colors.off.iter().any(|o| o == id)
    }

    /// The scheme a Kvantum theme is recolored with: the one applied last,
    /// unless the Colors page has Kvantum turned off.
    fn kvantum_scheme(&self) -> Option<colors::Scheme> {
        if self.color_target_off("kvantum") {
            return None;
        }
        self.colors_applied.clone()
    }

    fn gtk_pins_note(&self) -> String {
        let Some(scan) = &self.desk.toolkit_scan else { return String::new() };
        let live = pins::live(&scan.gtk_pins, "gtk-theme");
        let Some(first) = live.first() else { return String::new() };
        format!(
            ". But {} sets it back to {} each time Hyprland starts or reloads: take that out \
             on this page to keep this one",
            pins::places(&live),
            first.value
        )
    }

    /// The preview a payload of `{kind: "gtk"|"qt", theme, recolor}` asks
    /// for. Drawing it is slow: see [`PreviewJob::run`].
    pub fn toolkit_preview_job(&self, payload: &Value) -> Result<PreviewJob> {
        let home = paths::apps_config_home();
        match payload.get("kind").and_then(Value::as_str) {
            Some("custard") => return Ok(PreviewJob::custard(&home)),
            Some("custardGtk") => {
                let desk = toolkits::Desktop::read(&home);
                return PreviewJob::custard_gtk(&home, &self.look_shown(), &desk);
            }
            _ => {}
        }
        let theme = payload
            .get("theme")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| Error::other("a preview needs a theme"))?;
        let desk = toolkits::Desktop::read(&home);
        match payload.get("kind").and_then(Value::as_str) {
            Some("gtk") => {
                let dir = desk
                    .theme_dirs
                    .iter()
                    .map(|d| d.join(theme))
                    .find(|d| d.join("gtk-3.0/gtk.css").is_file());
                let has_dark = dir
                    .as_ref()
                    .map_or(theme == "Adwaita", |d| d.join("gtk-3.0/gtk-dark.css").is_file());
                let dark = has_dark && tt::gtk_prefers_dark(&home);
                Ok(PreviewJob::gtk(&home, theme, dir.as_deref(), dark))
            }
            Some("qt") => {
                let base = toolkits::kvantum_named(&home, &desk, theme).ok_or_else(|| {
                    Error::other(format!("there is no Kvantum theme called {theme}"))
                })?;
                let recolor = payload.get("recolor").and_then(Value::as_bool).unwrap_or(false);
                Ok(PreviewJob::qt(&home, base, if recolor { self.kvantum_scheme() } else { None }))
            }
            _ => Err(Error::other("a preview is of gtk or qt")),
        }
    }

    /// The page's state: only what the last scan found, so a state sent
    /// for any other page reads no files and starts no processes.
    pub(super) fn toolkits_view(&self) -> Value {
        let Some(scan) = self.desk.toolkit_scan.as_ref() else {
            return json!({ "scanned": false });
        };
        let qt = &scan.qt_now;
        let pins: Vec<Value> = pins::live(&scan.gtk_pins, "gtk-theme")
            .into_iter()
            .map(|p| {
                json!({
                    "place": format!("{}:{}", paths::contract(&p.path), p.line),
                    "value": p.value,
                })
            })
            .collect();
        json!({
            "scanned": true,
            "gtk": {
                "themes": scan.gtk,
                "now": scan.gtk_now,
                "preferDark": scan.prefer_dark,
                "pins": pins,
                "colorsOn": !self.color_target_off("gtk3"),
            },
            "qt": {
                "themes": scan.kvantum,
                "now": qt.theme,
                "base": qt.base,
                "recolored": qt.theme == toolkits::KVANTUM_THEME,
                "usesKvantum": qt.uses_kvantum(),
                "platform": qt.platform,
                "styleOverride": qt.style_override,
                "styles": qt.styles.iter().map(|(ct, s)| json!({ "ct": ct, "style": s })).collect::<Vec<_>>(),
                "scheme": self.kvantum_scheme().map(|s| s.name),
            },
            "custardGtk": {
                "inUse": scan.gtk_now == gtk_theme::NAME,
                "base": scan.custard_gtk_base,
                "style": super::style::label(&self.settings.style),
                "theme": self.theme.name,
            },
            "adwaita": { "on": scan.adwaita_on },
            "custard": {
                "inUse": qt.uses_custard(),
                "palette": scan.custard_palette.as_deref().map(paths::contract),
                // Whether that palette is the one the Colors page writes.
                "ours": scan.custard_palette.as_deref()
                    == Some(toolkits::qt_palette_file(&paths::apps_config_home()).as_path()),
                "swatches": scan.custard_palette.as_deref().map(tt::palette_swatches).unwrap_or_default(),
                "popupOpacity": tt::custard_popup_opacity(&paths::apps_config_home()),
                "look": tt::custard_look(&paths::apps_config_home()),
            },
            "fonts": scan.fonts,
            // What the style would have, and which of the two are its.
            "styleFont": style_defaults(&self.settings.style).font,
            "stylePackage": style_defaults(&self.settings.style).font_package,
            "fontByStyle": self.settings.font_by_style,
            "fontFollowers": fonts::FOLLOWERS.iter().map(|(id, name)| json!({
                "id": id,
                "name": name,
                "installed": match *id {
                    "hyprland" => paths::which("hyprctl").is_some() || paths::which("Hyprland").is_some(),
                    other => paths::which(other).is_some(),
                },
                "on": self.settings.font_follow.iter().any(|f| f == id),
            })).collect::<Vec<_>>(),
            // These follow unless they were given a font of their own.
            "fontOwn": [
                { "id": "app", "name": "This window", "font": self.settings.font,
                  "installed": true },
                { "id": "bar", "name": "The bar", "font": self.settings.bar.font,
                  "installed": crate::bar::installed(&paths::apps_config_home()) },
            ],
            "fontSizes": [fonts::SIZES.0, fonts::SIZES.1],
        })
    }
}
