//! Papirus's folders in the scheme's accent.
//!
//! Papirus draws every folder in one of its own colors, blue unless changed,
//! and changing it means relinking files under `/usr/share`. Instead this
//! writes a small theme of the user's own, [`THEME`], beside their other
//! icon themes: the blue folders recolored to the scheme's accent, and
//! everything else inherited from the Papirus variant in use. Applying a
//! scheme writes it again; choosing it as the icon theme is the "wiring".
//!
//! A blue folder has three colors: its front, its back, and the symbol on
//! it. Each becomes the accent's hue and chroma at that color's own tone,
//! so the folders keep Papirus's lightness whatever the scheme's accent is.

use std::path::{Path, PathBuf};

use super::scheme::{self, Scheme};
use super::toolkits::ini_get;
use crate::error::{Error, Result};
use crate::icons::Places;

/// The theme's folder name, which is what an icon theme setting takes.
pub const THEME: &str = "Papirus-hyprcustard";

/// Papirus's variants, with folders of their own, in the order one is
/// preferred when the icon theme in use is not one of them.
const VARIANTS: [&str; 5] =
    ["Papirus-Dark", "Papirus", "Papirus-Light", "ePapirus-Dark", "ePapirus"];

/// The blue folder's front, back and symbol colors.
const BLUES: [&str; 3] = ["#5294e2", "#4877b1", "#1d344f"];

/// The Papirus variants installed, by name, with their folders.
pub fn installed(p: &Places) -> Vec<(String, PathBuf)> {
    VARIANTS
        .iter()
        .filter_map(|v| {
            p.theme_dirs
                .iter()
                .map(|root| root.join(v))
                .find(|d| d.join("index.theme").is_file())
                .map(|d| (v.to_string(), d))
        })
        .collect()
}

/// Where the theme is written.
pub fn dir(p: &Places) -> PathBuf {
    p.user_themes.join(THEME)
}

/// The variant to build on: the icon theme in use when it is one; the one
/// the theme was last built on when it is in use itself; else Papirus-Dark
/// for a dark scheme and Papirus for a light one, or whichever is there.
pub fn base(p: &Places, in_use: Option<&str>, dark: bool) -> Option<(String, PathBuf)> {
    let all = installed(p);
    let named = |n: &str| all.iter().find(|(v, _)| v == n).cloned();
    if let Some(found) = in_use.and_then(named) {
        return Some(found);
    }
    if in_use == Some(THEME) {
        let index = std::fs::read_to_string(dir(p).join("index.theme")).unwrap_or_default();
        let first = ini_get(&index, "Icon Theme", "Inherits").unwrap_or_default();
        if let Some(found) = first.split(',').next().and_then(named) {
            return Some(found);
        }
    }
    let preferred = if dark { "Papirus-Dark" } else { "Papirus" };
    named(preferred).or_else(|| all.first().cloned())
}

/// The three colors a blue folder's become, in [`BLUES`]' order.
pub fn folder_colors(accent: &str) -> [String; 3] {
    let a = scheme::parse(accent).unwrap_or_else(|| scheme::parse(BLUES[0]).unwrap());
    BLUES.map(|b| scheme::hex(scheme::at_tone_of(a, scheme::parse(b).unwrap())))
}

/// `svg` with the blue folder's colors swapped for `colors`.
fn recolor(svg: &str, colors: &[String; 3]) -> String {
    let mut out = svg.to_string();
    for (blue, to) in BLUES.iter().zip(colors) {
        out = out.replace(blue, to).replace(&blue.to_uppercase(), to);
    }
    out
}

/// Whether a file name is one of the blue folders (not blue-grey).
fn is_blue(name: &str) -> bool {
    let rest = name.strip_prefix("folder-").or_else(|| name.strip_prefix("user-"));
    rest.is_some_and(|r| r == "blue.svg" || r.starts_with("blue-")) && name.ends_with(".svg")
}

/// What `name` in `dir` ends up as, following links within the folder: the
/// file's name, or its path when a link leaves the folder.
fn resolve(dir: &Path, name: &str) -> Option<(String, Option<PathBuf>)> {
    let mut current = name.to_string();
    for _ in 0..16 {
        let path = dir.join(&current);
        match std::fs::read_link(&path) {
            Ok(target) => {
                let t = target.to_string_lossy().into_owned();
                if t.contains('/') {
                    let full = dir.join(&target);
                    let file = full.file_name()?.to_string_lossy().into_owned();
                    return Some((file, Some(full)));
                }
                current = t;
            }
            Err(_) => return path.is_file().then_some((current, None)),
        }
    }
    None
}

/// Write the theme over `base` (its name and folder), in `accent`.
pub fn write(p: &Places, base: (&str, &Path), accent: &str, scheme_name: &str) -> Result<()> {
    let (base_name, base_dir) = base;
    let index = std::fs::read_to_string(base_dir.join("index.theme"))
        .map_err(|e| Error::io(base_dir.join("index.theme"), e))?;
    let colors = folder_colors(accent);
    let out = dir(p);
    // Built beside the old one and swapped in, so the theme is never half
    // written while an app is reading it.
    let fresh = p.user_themes.join(format!(".{THEME}.new"));
    if fresh.exists() {
        std::fs::remove_dir_all(&fresh).map_err(|e| Error::io(&fresh, e))?;
    }
    let mut plain = Vec::new();
    let mut scaled = Vec::new();
    let mut sections = String::new();
    for (key, list) in [("Directories", &mut plain), ("ScaledDirectories", &mut scaled)] {
        let dirs = ini_get(&index, "Icon Theme", key).unwrap_or_default();
        for d in dirs.split(',').map(str::trim).filter(|d| d.ends_with("/places")) {
            if d.contains("symbolic") || !base_dir.join(d).is_dir() {
                continue;
            }
            if copy_places(&base_dir.join(d), &fresh.join(d), &colors)? == 0 {
                continue;
            }
            list.push(d.to_string());
            sections.push_str(&section(&index, d));
        }
    }
    if plain.is_empty() && scaled.is_empty() {
        let _ = std::fs::remove_dir_all(&fresh);
        return Err(Error::other(format!("{base_name} has no blue folders to recolor")));
    }
    let inherits = std::iter::once(base_name.to_string())
        .chain(ini_get(&index, "Icon Theme", "Inherits"))
        .collect::<Vec<_>>()
        .join(",");
    let text = format!(
        "# Written by hyprcustard: {base_name}'s folders in the {scheme_name} scheme's \
         accent.\n# Rewritten every time a color scheme is applied.\n[Icon Theme]\n\
         Name={base_name} (hyprcustard)\nComment={base_name} with folders in the color \
         scheme's accent\nInherits={inherits}\nExample=folder\n\nDirectories={}\n\
         ScaledDirectories={}\n\n{sections}",
        plain.join(","),
        scaled.join(","),
    );
    std::fs::write(fresh.join("index.theme"), text).map_err(|e| Error::io(&fresh, e))?;
    let old = p.user_themes.join(format!(".{THEME}.old"));
    if old.exists() {
        std::fs::remove_dir_all(&old).map_err(|e| Error::io(&old, e))?;
    }
    if out.exists() {
        std::fs::rename(&out, &old).map_err(|e| Error::io(&out, e))?;
    }
    std::fs::rename(&fresh, &out).map_err(|e| Error::io(&out, e))?;
    if old.exists() {
        std::fs::remove_dir_all(&old).map_err(|e| Error::io(&old, e))?;
    }
    Ok(())
}

/// The `[dir]` section of an `index.theme`, as written.
fn section(index: &str, dir: &str) -> String {
    let head = format!("[{dir}]");
    let mut out = String::new();
    let mut inside = false;
    for line in index.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            inside = t == head;
        }
        if inside {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push('\n');
    out
}

/// Copy one `places` folder's blue folders recolored, and the links that
/// lead to them. Returns how many entries were written.
fn copy_places(from: &Path, to: &Path, colors: &[String; 3]) -> Result<usize> {
    let entries = std::fs::read_dir(from).map_err(|e| Error::io(from, e))?;
    std::fs::create_dir_all(to).map_err(|e| Error::io(to, e))?;
    let mut n = 0;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some((last, outside)) = resolve(from, &name) else { continue };
        if !is_blue(&last) {
            continue;
        }
        let dest = to.join(&name);
        let link = std::fs::read_link(e.path()).ok();
        match (link, outside) {
            // A link within the folder: the same link, to the recolored copy.
            (Some(target), None) => {
                std::os::unix::fs::symlink(&target, &dest).map_err(|e| Error::io(&dest, e))?;
            }
            (_, source) => {
                let source = source.unwrap_or_else(|| e.path());
                let svg = std::fs::read_to_string(&source).map_err(|e| Error::io(&source, e))?;
                std::fs::write(&dest, recolor(&svg, colors)).map_err(|e| Error::io(&dest, e))?;
            }
        }
        n += 1;
    }
    Ok(n)
}

/// Write the theme for `scheme`, over the variant [`base`] picks. Nothing,
/// with no Papirus installed to build on.
pub fn write_for(p: &Places, in_use: Option<&str>, scheme: &Scheme) -> Result<()> {
    let Some((name, folder)) = base(p, in_use, scheme.dark) else { return Ok(()) };
    write(p, (&name, &folder), scheme.role("primary"), &scheme.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = "<svg><path style=\"fill:#4877b1\"/><rect style=\"fill:#e4e4e4\"/>\
                          <rect style=\"fill:#5294e2\"/><path style=\"fill:#1d344f\"/></svg>";

    fn places(root: &Path) -> Places {
        Places {
            config_home: root.join("config"),
            theme_dirs: vec![root.join("user"), root.join("system")],
            user_themes: root.join("user"),
            home_icons: root.join("home-icons"),
            cache: root.join("cache"),
        }
    }

    /// A tiny Papirus-Dark: two sizes of places, blue and grey folders, and
    /// the links that name them.
    fn papirus(root: &Path) -> PathBuf {
        let d = root.join("system/Papirus-Dark");
        for size in ["48x48/places", "48x48@2x/places", "16x16/symbolic/places"] {
            let p = d.join(size);
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join("folder-blue.svg"), FOLDER).unwrap();
            std::fs::write(p.join("folder-blue-documents.svg"), FOLDER).unwrap();
            std::fs::write(p.join("folder-bluegrey.svg"), "grey").unwrap();
            std::fs::write(p.join("desktop.svg"), "other").unwrap();
            std::os::unix::fs::symlink("folder-blue.svg", p.join("folder.svg")).unwrap();
            std::os::unix::fs::symlink("folder-blue-documents.svg", p.join("folder-documents.svg"))
                .unwrap();
            std::os::unix::fs::symlink("folder-documents.svg", p.join("folder-text.svg")).unwrap();
        }
        std::fs::write(
            d.join("index.theme"),
            "[Icon Theme]\nName=Papirus-Dark\nInherits=breeze-dark,hicolor\n\
             Directories=48x48/places,48x48/apps,16x16/symbolic/places\n\
             ScaledDirectories=48x48@2x/places\n\n\
             [48x48/places]\nContext=Places\nSize=48\nType=Fixed\n\n\
             [48x48@2x/places]\nContext=Places\nSize=48\nScale=2\nType=Fixed\n\n\
             [16x16/symbolic/places]\nContext=Places\nSize=16\nType=Scalable\n",
        )
        .unwrap();
        d
    }

    #[test]
    fn folder_colors_keep_papirus_tones_in_the_accent_hue() {
        let blue = folder_colors("#5294e2");
        // Papirus's own blue comes back about as it was.
        let near = |a: &str, b: &str| {
            let (a, b) = (scheme::parse(a).unwrap(), scheme::parse(b).unwrap());
            [(a.red, b.red), (a.green, b.green), (a.blue, b.blue)]
                .iter()
                .all(|(x, y)| (*x as i32 - *y as i32).abs() <= 24)
        };
        assert!(near(&blue[0], "#5294e2"), "{blue:?}");
        // A pale accent comes out as dark as Papirus's front, not pale.
        let pale = folder_colors("#dad9ff");
        let lum = |h: &str| scheme::luminance(scheme::parse(h).unwrap());
        assert!((lum(&pale[0]) - lum("#5294e2")).abs() < 0.03, "{pale:?}");
        assert!(lum(&pale[2]) < lum(&pale[1]) && lum(&pale[1]) < lum(&pale[0]));
    }

    #[test]
    fn the_theme_holds_only_recolored_folders_and_inherits_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let p = places(tmp.path());
        let base_dir = papirus(tmp.path());
        let (name, folder) = base(&p, Some("Papirus-Dark"), true).unwrap();
        assert_eq!((name.as_str(), &folder), ("Papirus-Dark", &base_dir));
        write(&p, (&name, &folder), "#d3869b", "Gruvbox").unwrap();

        let out = dir(&p);
        let index = std::fs::read_to_string(out.join("index.theme")).unwrap();
        assert!(index.contains("Inherits=Papirus-Dark,breeze-dark,hicolor"), "{index}");
        assert!(index.contains("Directories=48x48/places\n"), "{index}");
        assert!(index.contains("ScaledDirectories=48x48@2x/places\n"), "{index}");
        assert!(index.contains("[48x48@2x/places]\nContext=Places\nSize=48\nScale=2"), "{index}");
        assert!(!index.contains("symbolic"), "symbolic folders are left to Papirus");

        let places = out.join("48x48/places");
        let svg = std::fs::read_to_string(places.join("folder-blue.svg")).unwrap();
        assert!(!svg.contains("#5294e2") && !svg.contains("#4877b1") && !svg.contains("#1d344f"));
        assert!(svg.contains("#e4e4e4"), "the paper stays: {svg}");
        assert_eq!(
            std::fs::read_link(places.join("folder.svg")).unwrap(),
            Path::new("folder-blue.svg")
        );
        assert_eq!(
            std::fs::read_to_string(places.join("folder-text.svg")).unwrap(),
            std::fs::read_to_string(places.join("folder-blue-documents.svg")).unwrap(),
            "a chain of links leads to the recolored copy"
        );
        assert!(!places.join("folder-bluegrey.svg").exists());
        assert!(!places.join("desktop.svg").exists());

        // Written again over itself, in use: the same base, nothing left over.
        let (again, _) = base(&p, Some(THEME), false).unwrap();
        assert_eq!(again, "Papirus-Dark");
        write(&p, (&again, &folder), "#83a598", "Gruvbox").unwrap();
        let names: Vec<_> = std::fs::read_dir(&p.user_themes)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, [THEME]);
    }

    #[test]
    fn with_no_papirus_in_use_the_scheme_picks_light_or_dark() {
        let tmp = tempfile::tempdir().unwrap();
        let p = places(tmp.path());
        assert!(base(&p, None, true).is_none());
        papirus(tmp.path());
        // Only Papirus-Dark is there, so a light scheme gets it too.
        assert_eq!(base(&p, Some("Adwaita"), false).unwrap().0, "Papirus-Dark");
        assert_eq!(base(&p, None, true).unwrap().0, "Papirus-Dark");
    }
}

/// Against the Papirus installed here, into a folder of one's own, to look
/// at: `CUSTARD_PAPIRUS_OUT=/some/dir CUSTARD_PAPIRUS_ACCENT=#83a598 cargo
/// test -p custard-core papirus_installed -- --ignored`.
#[cfg(test)]
mod installed_tests {
    use super::*;

    #[test]
    #[ignore = "reads the Papirus installed here, writes where CUSTARD_PAPIRUS_OUT says"]
    fn papirus_installed() {
        let out = PathBuf::from(std::env::var("CUSTARD_PAPIRUS_OUT").expect("CUSTARD_PAPIRUS_OUT"));
        let accent = std::env::var("CUSTARD_PAPIRUS_ACCENT").unwrap_or_else(|_| "#83a598".into());
        let p = Places {
            config_home: out.join("config"),
            theme_dirs: vec![PathBuf::from("/usr/share/icons")],
            user_themes: out.clone(),
            home_icons: out.join("home-icons"),
            cache: out.join("cache"),
        };
        let (name, folder) = base(&p, Some("Papirus-Dark"), true).expect("Papirus-Dark installed");
        let started = std::time::Instant::now();
        write(&p, (&name, &folder), &accent, "test").unwrap();
        eprintln!("written in {:?}", started.elapsed());
    }
}
