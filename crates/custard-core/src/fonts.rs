//! The desktop's fonts: the interface font and the monospace one, for Qt
//! and GTK apps, set from the GTK and Qt page.
//!
//! - **Qt**: qt6ct's and qt5ct's `[Fonts] general` and `fixed`, in QFont's
//!   string form (Qt 6's and Qt 5's differ).
//! - **GTK**: `gtk-font-name` in GTK 3's and GTK 4's `settings.ini`, and
//!   gsettings' `font-name` and `monospace-font-name`, which GTK 4 apps
//!   and portals read.
//! - **The desktop's defaults** (opt in): fontconfig's `sans-serif` and
//!   `monospace`, which terminals and everything else fall back on. Kept as
//!   a marked block at the end of `~/.config/fontconfig/fonts.conf`: rules
//!   later in fontconfig's order win, and that file is read after its
//!   `conf.d` folder, so a block there is not undone by the user's own
//!   rules above it.
//!
//! As the rest of the app, only a file that is there is edited, except
//! `fonts.conf`, made for the block when it is turned on.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::colors::toolkits::{gsettings_get, gsettings_set, ini_get, ini_set};
use crate::error::{Error, Result};
use crate::paths;

/// A font family at a size in points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Font {
    /// The family's name, as fontconfig lists it.
    pub family: String,
    /// Points.
    pub size: u32,
}

/// The fonts the desktop has now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SystemFonts {
    /// What windows' text is drawn in; `None` where nothing sets one.
    pub interface: Option<Font>,
    /// What code and terminals are drawn in.
    pub mono: Option<Font>,
    /// Whether hyprcustard's block sets fontconfig's defaults.
    pub desktop: bool,
}

/// The least and most a font can be set to, in points.
pub const SIZES: (u32, u32) = (6, 32);

const BEGIN: &str =
    "<!-- hyprcustard: fonts. Written by hyprcustard's GTK and Qt page; turn it off there. -->";
const END: &str = "<!-- hyprcustard: end of fonts -->";

fn qt_conf(config_home: &Path, ct: &str) -> PathBuf {
    config_home.join(ct).join(format!("{ct}.conf"))
}

fn gtk_ini(config_home: &Path, v: &str) -> PathBuf {
    config_home.join(v).join("settings.ini")
}

/// fontconfig's per-user file.
pub fn fonts_conf(config_home: &Path) -> PathBuf {
    config_home.join("fontconfig/fonts.conf")
}

/// A QFont string's family and size: `"Noto Sans,10,-1,5,…"`.
fn parse_qfont(s: &str) -> Option<Font> {
    let s = s.trim().trim_matches('"');
    let mut parts = s.split(',');
    let family = parts.next()?.trim().to_string();
    let size = parts.next()?.trim().parse::<f64>().ok()?;
    (!family.is_empty() && size > 0.0).then(|| Font { family, size: size.round() as u32 })
}

/// GTK's and gsettings' form: `"Noto Sans 10"`, the size last. A style
/// before it (`"Noto Sans Bold 10"`) is read as part of the family.
fn parse_pango(s: &str) -> Option<Font> {
    let s = s.trim().trim_matches(['"', '\'']);
    let (family, size) = s.rsplit_once(' ')?;
    let size = size.parse::<f64>().ok()?;
    let family = family.trim_end_matches(',').trim().to_string();
    (!family.is_empty() && size > 0.0).then(|| Font { family, size: size.round() as u32 })
}

fn qfont6(f: &Font) -> String {
    format!("\"{},{},-1,5,400,0,0,0,0,0,0,0,0,0,0,1\"", f.family, f.size)
}

fn qfont5(f: &Font) -> String {
    format!("\"{},{},-1,5,50,0,0,0,0,0\"", f.family, f.size)
}

fn pango(f: &Font) -> String {
    format!("{} {}", f.family, f.size)
}

/// Read what the desktop has: qt6ct first, then gsettings, then GTK 3.
pub fn read(config_home: &Path) -> SystemFonts {
    let ct = std::fs::read_to_string(qt_conf(config_home, "qt6ct")).unwrap_or_default();
    let gtk = std::fs::read_to_string(gtk_ini(config_home, "gtk-3.0")).unwrap_or_default();
    let interface = ini_get(&ct, "Fonts", "general")
        .and_then(|v| parse_qfont(&v))
        .or_else(|| gsettings_get("font-name").and_then(|v| parse_pango(&v)))
        .or_else(|| ini_get(&gtk, "Settings", "gtk-font-name").and_then(|v| parse_pango(&v)));
    let mono = ini_get(&ct, "Fonts", "fixed")
        .and_then(|v| parse_qfont(&v))
        .or_else(|| gsettings_get("monospace-font-name").and_then(|v| parse_pango(&v)));
    let conf = std::fs::read_to_string(fonts_conf(config_home)).unwrap_or_default();
    SystemFonts { interface, mono, desktop: conf.contains(BEGIN) }
}

/// A family that is safe to write into every one of these files.
fn checked(f: &Font) -> Result<Font> {
    let family = f.family.trim();
    if family.is_empty() || family.contains([',', '"', '\'', '\\', '<', '>', '&', '\n', '\r']) {
        return Err(Error::other(format!("`{}` is not a font family to set", f.family)));
    }
    let (lo, hi) = SIZES;
    if !(lo..=hi).contains(&f.size) {
        return Err(Error::other(format!("{} points is not a size to set", f.size)));
    }
    Ok(Font { family: family.to_string(), size: f.size })
}

/// Edit one existing ini file. Whether it changed.
fn ini_write(path: &Path, section: &str, pairs: &[(&str, &str)], keep: usize) -> Result<bool> {
    let Ok(text) = std::fs::read_to_string(path) else { return Ok(false) };
    let next = ini_set(&text, section, pairs);
    if next == text {
        return Ok(false);
    }
    paths::backup(path, keep)?;
    paths::write_atomic(path, &next)?;
    Ok(true)
}

/// Set the interface and monospace fonts for Qt and GTK, and fontconfig's
/// defaults when `desktop` is set (and take hyprcustard's block out of
/// `fonts.conf` when it is not). Returns what changed.
pub fn set(
    config_home: &Path,
    interface: &Font,
    mono: &Font,
    desktop: bool,
    keep: usize,
) -> Result<Vec<String>> {
    let ui = checked(interface)?;
    let mono = checked(mono)?;
    let mut changed = Vec::new();
    for (ct, general, fixed) in
        [("qt6ct", qfont6(&ui), qfont6(&mono)), ("qt5ct", qfont5(&ui), qfont5(&mono))]
    {
        let pairs = [("general", general.as_str()), ("fixed", fixed.as_str())];
        if ini_write(&qt_conf(config_home, ct), "Fonts", &pairs, keep)? {
            changed.push(ct.to_string());
        }
    }
    for (v, label) in [("gtk-3.0", "GTK 3"), ("gtk-4.0", "GTK 4")] {
        let name = pango(&ui);
        if ini_write(&gtk_ini(config_home, v), "Settings", &[("gtk-font-name", &name)], keep)? {
            changed.push(label.into());
        }
    }
    if paths::which("gsettings").is_some() || cfg!(test) {
        let (now_ui, now_mono) = (gsettings_get("font-name"), gsettings_get("monospace-font-name"));
        if now_ui.as_deref() != Some(pango(&ui).as_str())
            || now_mono.as_deref() != Some(pango(&mono).as_str())
        {
            gsettings_set("font-name", &pango(&ui));
            gsettings_set("monospace-font-name", &pango(&mono));
            changed.push("gsettings".into());
        }
    }
    if set_desktop(config_home, desktop.then_some((&ui.family, &mono.family)), keep)? {
        changed.push("fontconfig".into());
    }
    Ok(changed)
}

/// Write hyprcustard's block in `fonts.conf`, or take it out with `None`.
/// Whether the file changed.
fn set_desktop(config_home: &Path, families: Option<(&str, &str)>, keep: usize) -> Result<bool> {
    let path = fonts_conf(config_home);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let next = with_block(&text, families);
    if next == text {
        return Ok(false);
    }
    if path.exists() {
        paths::backup(&path, keep)?;
    } else if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    paths::write_atomic(&path, &next)?;
    Ok(true)
}

/// `text` with the block set to `families` (sans-serif, monospace), or
/// without it.
fn with_block(text: &str, families: Option<(&str, &str)>) -> String {
    // Out first, wherever it was.
    let mut base = text.to_string();
    if let (Some(a), Some(b)) = (base.find(BEGIN), base.find(END)) {
        if b > a {
            let mut end = b + END.len();
            if base[end..].starts_with('\n') {
                end += 1;
            }
            // The indent before it too.
            let start = base[..a].rfind('\n').map_or(0, |i| i + 1);
            base.replace_range(start..end, "");
        }
    }
    let Some((sans, mono)) = families else { return base };
    let alias = |generic: &str, family: &str| {
        format!(
            "  <alias>\n    <family>{generic}</family>\n    <prefer>\n      <family>{family}</family>\n    </prefer>\n  </alias>\n"
        )
    };
    let block =
        format!("  {BEGIN}\n{}{}  {END}\n", alias("sans-serif", sans), alias("monospace", mono));
    if base.trim().is_empty() {
        return format!(
            "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n<fontconfig>\n{block}</fontconfig>\n"
        );
    }
    match base.rfind("</fontconfig>") {
        Some(i) => {
            let mut out = base.clone();
            out.insert_str(i, &block);
            out
        }
        // Not a file fontconfig reads as it is; left alone.
        None => base,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("custard-fonts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn fonts_are_read_in_each_form() {
        assert_eq!(
            parse_qfont("\"0xProto Nerd Font,9,-1,5,400,0,0,0,0,0,0,0,0,0,0,1,Regular\""),
            Some(Font { family: "0xProto Nerd Font".into(), size: 9 })
        );
        assert_eq!(
            parse_pango("'Noto Sans 10.5'"),
            Some(Font { family: "Noto Sans".into(), size: 11 })
        );
        assert_eq!(parse_pango("Noto Sans"), None, "no size");
        assert_eq!(parse_qfont("@Variant(\\0\\0)"), None);
    }

    #[test]
    fn qt_and_gtk_take_the_fonts_where_their_files_are() {
        let home = scratch("set");
        let ct = qt_conf(&home, "qt6ct");
        std::fs::create_dir_all(ct.parent().unwrap()).unwrap();
        std::fs::write(
            &ct,
            "[Appearance]\nstyle=Custard\n\n[Fonts]\nfixed=\"Old,9\"\ngeneral=\"Old,9\"\n",
        )
        .unwrap();
        let gtk = gtk_ini(&home, "gtk-3.0");
        std::fs::create_dir_all(gtk.parent().unwrap()).unwrap();
        std::fs::write(&gtk, "[Settings]\ngtk-theme-name=adw-gtk3\n").unwrap();

        let ui = Font { family: "Noto Sans".into(), size: 10 };
        let mono = Font { family: "MonaspiceNe Nerd Font".into(), size: 10 };
        let changed = set(&home, &ui, &mono, false, 0).unwrap();
        assert!(
            changed.contains(&"qt6ct".to_string()) && changed.contains(&"GTK 3".to_string()),
            "{changed:?}"
        );
        assert!(!changed.iter().any(|c| c == "qt5ct" || c == "GTK 4"), "no file is made for them");
        assert!(!fonts_conf(&home).exists(), "fontconfig is left alone unless asked");

        let text = std::fs::read_to_string(&ct).unwrap();
        assert!(text.contains("style=Custard"), "the rest is kept: {text}");
        let back = read(&home);
        assert_eq!(back.interface, Some(ui.clone()));
        assert_eq!(back.mono, Some(mono.clone()));
        assert!(std::fs::read_to_string(&gtk).unwrap().contains("gtk-font-name=Noto Sans 10"));

        assert!(set(&home, &Font { family: "a\"b".into(), size: 10 }, &mono, false, 0).is_err());
        assert!(set(&home, &ui, &Font { size: 200, ..mono }, false, 0).is_err());
    }

    #[test]
    fn the_desktop_block_goes_last_and_comes_out_cleanly() {
        let home = scratch("block");
        let conf = fonts_conf(&home);
        std::fs::create_dir_all(conf.parent().unwrap()).unwrap();
        let theirs = "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n<fontconfig>\n  <alias>\n    <family>monospace</family>\n    <prefer>\n      <family>0xProto Nerd Font</family>\n    </prefer>\n  </alias>\n</fontconfig>\n";
        std::fs::write(&conf, theirs).unwrap();

        assert!(set_desktop(&home, Some(("Noto Sans", "MonaspiceNe Nerd Font")), 0).unwrap());
        let text = std::fs::read_to_string(&conf).unwrap();
        let ours = text.find("MonaspiceNe").unwrap();
        assert!(ours > text.find("0xProto").unwrap(), "after theirs, so it wins: {text}");
        assert!(text.trim_end().ends_with("</fontconfig>"));
        assert!(read(&home).desktop);

        assert!(set_desktop(&home, Some(("Inter", "MonaspiceNe Nerd Font")), 0).unwrap());
        let text = std::fs::read_to_string(&conf).unwrap();
        assert_eq!(text.matches(BEGIN).count(), 1, "replaced, not added: {text}");
        assert!(text.contains("Inter") && !text.contains("Noto Sans"));

        assert!(set_desktop(&home, None, 0).unwrap());
        assert_eq!(std::fs::read_to_string(&conf).unwrap(), theirs, "taken out to the byte");
        assert!(!set_desktop(&home, None, 0).unwrap(), "nothing to take out");
    }

    #[test]
    fn a_missing_fonts_conf_is_made_for_the_block() {
        let home = scratch("new");
        assert!(set_desktop(&home, Some(("Noto Sans", "Hack")), 0).unwrap());
        let text = std::fs::read_to_string(fonts_conf(&home)).unwrap();
        assert!(text.starts_with("<?xml") && text.contains("<family>Hack</family>"), "{text}");
    }
}
