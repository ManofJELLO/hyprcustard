//! The desktop's fonts: the interface font and the monospace one, for Qt
//! and GTK apps, set from the Themes page (Your look).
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
//! - **Apps that follow** (opt in, each on its own, as the Colors page's
//!   targets): Hyprland takes the interface font as `misc.font_family`, a
//!   Look option written into the block on Save; kitty and Ghostty take the
//!   monospace one from a file of hyprcustard's that their config loads
//!   last, so it wins over a font the config names itself.
//!
//! As the rest of the app, only a file that is there is edited, except
//! `fonts.conf`, made for the block when it is turned on, and a following
//! terminal's own file.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::colors::toolkits::{gsettings_get, gsettings_set, ini_get, ini_set, Interface};
use crate::error::{Error, Result};
use crate::paths;

/// A font family at a size in points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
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

// Found by its exact text in files already written, so it keeps naming the
// page the fonts were on first. That page still leads to them.
const BEGIN: &str =
    "<!-- hyprcustard: fonts. Written by hyprcustard's GTK and Qt page; turn it off there. -->";
const END: &str = "<!-- hyprcustard: end of fonts -->";

/// Whether a family is on this machine, as fontconfig lists them. Where
/// there is no `fc-list` to ask, it is taken to be.
pub fn installed(family: &str) -> bool {
    if cfg!(test) {
        return !family.starts_with("Missing");
    }
    let Ok(out) = std::process::Command::new("fc-list").args([":", "family"]).output() else {
        return true;
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .flat_map(|l| l.split(','))
        .any(|f| f.trim().replace('\\', "").eq_ignore_ascii_case(family.trim()))
        || matches!(family, "monospace" | "sans-serif" | "serif")
}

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
    read_with(config_home, &Interface::default())
}

/// [`read`], sharing gsettings' answers with another reader.
pub fn read_with(config_home: &Path, gsettings: &Interface) -> SystemFonts {
    let ct = std::fs::read_to_string(qt_conf(config_home, "qt6ct")).unwrap_or_default();
    let gtk = std::fs::read_to_string(gtk_ini(config_home, "gtk-3.0")).unwrap_or_default();
    let interface = ini_get(&ct, "Fonts", "general")
        .and_then(|v| parse_qfont(&v))
        .or_else(|| gsettings.get("font-name").and_then(|v| parse_pango(&v)))
        .or_else(|| ini_get(&gtk, "Settings", "gtk-font-name").and_then(|v| parse_pango(&v)));
    let mono = ini_get(&ct, "Fonts", "fixed")
        .and_then(|v| parse_qfont(&v))
        .or_else(|| gsettings.get("monospace-font-name").and_then(|v| parse_pango(&v)));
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

/// `text`, a fontconfig file, without hyprcustard's block.
pub fn without_block(text: &str) -> String {
    with_block(text, None)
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

/// The apps that can follow the Fonts card, and what each takes.
pub const FOLLOWERS: [(&str, &str); 3] =
    [("hyprland", "Hyprland"), ("kitty", "kitty"), ("ghostty", "Ghostty")];

/// A terminal's font file, and the config that has to load it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalFile {
    /// `kitty` or `ghostty`.
    pub id: &'static str,
    /// Its config.
    pub config: PathBuf,
    /// hyprcustard's file with the font in it.
    pub file: PathBuf,
    /// The line that loads it, at the end of the config.
    pub line: &'static str,
}

/// Where a following terminal's font goes.
pub fn terminal_file(config_home: &Path, id: &str) -> Option<TerminalFile> {
    match id {
        "kitty" => Some(TerminalFile {
            id: "kitty",
            config: config_home.join("kitty/kitty.conf"),
            file: config_home.join("kitty/hyprcustard-fonts.conf"),
            line: "include hyprcustard-fonts.conf",
        }),
        "ghostty" => {
            let dir = config_home.join("ghostty");
            let config = ["config.ghostty", "config"]
                .iter()
                .map(|n| dir.join(n))
                .find(|p| p.is_file())
                .unwrap_or_else(|| dir.join("config.ghostty"));
            Some(TerminalFile {
                id: "ghostty",
                config,
                file: dir.join("hyprcustard-fonts"),
                // `?`: no complaint while the file is missing.
                line: "config-file = ?hyprcustard-fonts",
            })
        }
        _ => None,
    }
}

/// A terminal's font file: the font, or, with none, nothing set, so the
/// config's own font is used again.
fn terminal_text(id: &str, mono: Option<&Font>) -> String {
    let head = "# Written by hyprcustard's Themes page (Your look, Fonts). Turn it off there.\n";
    match (id, mono) {
        (_, None) => format!("{head}# Not following: the config's own font is used.\n"),
        ("kitty", Some(f)) => format!("{head}font_family {}\nfont_size {}\n", f.family, f.size),
        // A font-family adds a fallback to the ones the config names; an
        // empty one clears them first.
        (_, Some(f)) => {
            format!(
                "{head}font-family = \"\"\nfont-family = \"{}\"\nfont-size = {}\n",
                f.family, f.size
            )
        }
    }
}

/// Whether `config` loads `file` on a line that is not commented out.
fn loads(config: &Path, file: &Path) -> bool {
    let Some(name) = file.file_name().and_then(|n| n.to_str()) else { return false };
    let Ok(text) = std::fs::read_to_string(config) else { return false };
    text.lines().any(|l| {
        let t = l.trim_start();
        !t.starts_with('#') && t.contains(name)
    })
}

/// Write a terminal's font file (`None` when it stops following) and, when
/// it follows, make its config load the file last. Whether anything
/// changed.
pub fn set_terminal(
    config_home: &Path,
    id: &str,
    mono: Option<&Font>,
    keep: usize,
) -> Result<bool> {
    let t = terminal_file(config_home, id).ok_or_else(|| {
        Error::other(format!("{id} is not a terminal hyprcustard sets fonts for"))
    })?;
    let mono = mono.map(checked).transpose()?;
    let mut changed = false;
    let text = terminal_text(t.id, mono.as_ref());
    if std::fs::read_to_string(&t.file).ok().as_deref() != Some(text.as_str()) {
        if mono.is_none() && !t.file.exists() {
            return Ok(false);
        }
        if let Some(dir) = t.file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        paths::write_atomic(&t.file, &text)?;
        changed = true;
    }
    if mono.is_some() && !loads(&t.config, &t.file) {
        let config = std::fs::read_to_string(&t.config).unwrap_or_default();
        if t.config.exists() {
            paths::backup(&t.config, keep)?;
        }
        let sep = if config.is_empty() || config.ends_with('\n') { "" } else { "\n" };
        paths::write_atomic(&t.config, &format!("{config}{sep}\n{}\n", t.line))?;
        changed = true;
    }
    Ok(changed)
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
    fn a_following_terminal_loads_the_font_last_and_lets_go_cleanly() {
        let home = scratch("term");
        let t = terminal_file(&home, "kitty").unwrap();
        std::fs::create_dir_all(t.config.parent().unwrap()).unwrap();
        std::fs::write(&t.config, "font_family family=\"0xProto Nerd Font\"\nfont_size 9\n")
            .unwrap();
        let mono = Font { family: "MonaspiceNe Nerd Font".into(), size: 10 };

        assert!(set_terminal(&home, "kitty", Some(&mono), 0).unwrap());
        let config = std::fs::read_to_string(&t.config).unwrap();
        assert!(config.trim_end().ends_with("include hyprcustard-fonts.conf"), "last: {config}");
        assert!(config.contains("0xProto"), "their own line stays");
        let file = std::fs::read_to_string(&t.file).unwrap();
        assert!(file.contains("font_family MonaspiceNe Nerd Font\nfont_size 10\n"), "{file}");
        assert!(!set_terminal(&home, "kitty", Some(&mono), 0).unwrap(), "already so");

        assert!(set_terminal(&home, "kitty", None, 0).unwrap());
        assert!(!std::fs::read_to_string(&t.file).unwrap().contains("font_family"));
        assert_eq!(
            std::fs::read_to_string(&t.config).unwrap().matches("hyprcustard-fonts").count(),
            1
        );

        let g = terminal_file(&home, "ghostty").unwrap();
        assert!(set_terminal(&home, "ghostty", Some(&mono), 0).unwrap());
        let file = std::fs::read_to_string(&g.file).unwrap();
        assert!(
            file.contains("font-family = \"\"\nfont-family = \"MonaspiceNe Nerd Font\""),
            "{file}"
        );
        assert!(std::fs::read_to_string(&g.config)
            .unwrap()
            .contains("config-file = ?hyprcustard-fonts"));
        assert!(!set_terminal(&home, "alacritty", Some(&mono), 0).is_ok());
    }

    #[test]
    fn a_missing_fonts_conf_is_made_for_the_block() {
        let home = scratch("new");
        assert!(set_desktop(&home, Some(("Noto Sans", "Hack")), 0).unwrap());
        let text = std::fs::read_to_string(fonts_conf(&home)).unwrap();
        assert!(text.starts_with("<?xml") && text.contains("<family>Hack</family>"), "{text}");
    }
}
