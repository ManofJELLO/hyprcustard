//! Custard for GTK: a GTK 3 and GTK 4 theme in hyprcustard's look.
//!
//! GTK has had no theme engines since GTK 3 (they were deprecated in 3.14
//! and GTK 4 removed them), so a GTK theme is a stylesheet. This one is
//! written, not drawn: `$XDG_DATA_HOME/themes/Custard`, with a `gtk-3.0`
//! and a `gtk-4.0` stylesheet, each of which
//!
//! 1. loads adw-gtk3 (or adw-gtk3-dark), a complete theme that draws with
//!    GTK's named colors and covers every widget;
//! 2. defines those names in the colors of the theme the app wears;
//! 3. gives the main shapes the app's style: raised buttons and cards over
//!    pressed-in fields and tracks (neumorphic), frosted sheets on a
//!    see-through window that Hyprland blurs (acrylic), or square faces in
//!    black ink over hard shadows (neubrutalism).
//!
//! The numbers are `style/spec.toml`'s, which the app, the bar and the Qt
//! style draw from; GTK widgets are about the size of Qt's, so their depths
//! are Qt's (`depth.qt`). CSS shadows are smooth blurs, so the dithering of
//! the app's own shadows is the one thing that does not come through.
//!
//! The theme follows the app: it is written again whenever the app's theme,
//! style, opacity or color scheme changes, once it has been used. GTK reads
//! a theme as an app starts, so open apps keep the look they started with.
//!
//! Apps built on libadwaita take no theme at all, only the user's own
//! `gtk-4.0/gtk.css`, which GTK puts over every stylesheet. So for them the
//! same colors and shapes, without adw-gtk3, go into a file that `gtk.css`
//! loads ([`use_shapes`]), when the user asks for it: libadwaita does not
//! support being restyled, and an update of it may need these rules to change.

use std::path::{Path, PathBuf};

use material_colors::color::Rgb;

use super::hyprtoolkit::{num, pop, rgb, shade, Look};
use super::scheme;
use super::toolkits::Desktop;
use crate::error::{Error, Result};

/// The theme's name: its folder, and what GTK's settings take.
pub const NAME: &str = "Custard";

/// The line in `index.theme` that marks the folder as the app's, so a
/// theme of the user's that happens to be called Custard is never written
/// over.
const MARK: &str = "X-Hyprcustard=written by hyprcustard";

/// The app's corner rounding, as `Theme.qml` has it: cards and buttons,
/// and small shapes.
const RADIUS: (i64, i64) = (12, 8);

/// Where the theme is written.
pub fn dir() -> PathBuf {
    if cfg!(test) {
        return crate::paths::app_config_dir().join("data/themes").join(NAME);
    }
    crate::paths::data_home().join("themes").join(NAME)
}

/// Whether `dir` holds the app's theme (and not someone else's Custard).
pub fn ours(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("index.theme")).is_ok_and(|t| t.lines().any(|l| l == MARK))
}

/// The adw-gtk3 folder the theme loads, in the light or dark version.
pub fn base(desk: &Desktop, dark: bool) -> Option<PathBuf> {
    let name = desk.adw_gtk3(dark).or_else(|| desk.adw_gtk3(!dark))?;
    desk.find_theme(name)
}

/// Write the theme into `dir`, built on adw-gtk3 as `desk` finds it.
/// Returns whether anything changed.
pub fn write(dir: &Path, look: &Look, desk: &Desktop) -> Result<bool> {
    if cfg!(test) {
        assert!(dir.starts_with(std::env::temp_dir()), "a test would write {}", dir.display());
    }
    let base = base(desk, look.dark).ok_or_else(|| {
        Error::other(
            "Custard for GTK is built on adw-gtk3, which is not installed (on Arch it is the \
             adw-gtk-theme package)",
        )
    })?;
    if dir.exists() && !ours(dir) {
        return Err(Error::other(format!(
            "{} is a GTK theme that hyprcustard did not write, so it is left alone",
            crate::paths::contract(dir)
        )));
    }
    let files = [
        ("index.theme".to_string(), index(look)),
        ("gtk-3.0/gtk.css".to_string(), render(look, false, &base)),
        ("gtk-4.0/gtk.css".to_string(), render(look, true, &base)),
    ];
    let mut changed = false;
    for (name, text) in files {
        let path = dir.join(&name);
        if std::fs::read_to_string(&path).ok().as_deref() == Some(text.as_str()) {
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        crate::paths::write_atomic(&path, &text)?;
        changed = true;
    }
    Ok(changed)
}

/// The stylesheet `gtk-4.0/gtk.css` loads for libadwaita apps.
pub const SHAPES_FILE: &str = "hyprcustard-shapes.css";

/// How that file starts, so one that is not the app's is left alone.
const SHAPES_MARK: &str = "/* Custard for libadwaita, written by hyprcustard";

/// Where it is written.
pub fn shapes_file(config_home: &Path) -> PathBuf {
    config_home.join("gtk-4.0").join(SHAPES_FILE)
}

/// The line that loads it.
pub fn shapes_line() -> String {
    format!("@import \"{SHAPES_FILE}\";")
}

/// Whether `gtk.css`'s text loads it.
pub fn loads_shapes(gtk_css: &str) -> bool {
    gtk_css.lines().any(|l| l.trim() == shapes_line())
}

fn gtk4_css(config_home: &Path) -> PathBuf {
    config_home.join("gtk-4.0/gtk.css")
}

/// Whether libadwaita apps wear the app's look.
pub fn shapes_on(config_home: &Path) -> bool {
    std::fs::read_to_string(gtk4_css(config_home)).is_ok_and(|t| loads_shapes(&t))
        && std::fs::read_to_string(shapes_file(config_home))
            .is_ok_and(|t| t.starts_with(SHAPES_MARK))
}

/// What the file says, in `look`.
pub fn render_shapes(look: &Look) -> String {
    format!(
        "{SHAPES_MARK}: the colors of {}, in the\n * {} style. Written again whenever \
         hyprcustard's theme, style or colors change, so change\n * them there rather than \
         here. The GTK and Qt page turns it off. */\n{}",
        look.name.replace("*/", "* /").replace('\n', " "),
        look.style,
        rules(look, true)
    )
}

/// Write the file. Returns whether anything changed.
pub fn write_shapes(config_home: &Path, look: &Look) -> Result<bool> {
    let path = shapes_file(config_home);
    if cfg!(test) {
        assert!(path.starts_with(std::env::temp_dir()), "a test would write {}", path.display());
    }
    let old = std::fs::read_to_string(&path).ok();
    if old.as_deref().is_some_and(|t| !t.starts_with(SHAPES_MARK)) {
        return Err(Error::other(format!(
            "{} is a file that hyprcustard did not write, so it is left alone",
            crate::paths::contract(&path)
        )));
    }
    let text = render_shapes(look);
    if old.as_deref() == Some(text.as_str()) {
        return Ok(false);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    crate::paths::write_atomic(&path, &text)?;
    Ok(true)
}

/// Have libadwaita apps wear `look`: write the file and load it last in
/// `gtk.css`, over the color scheme's. A `gtk.css` that is a whole theme
/// would show through, so it is set aside; its backup is returned.
pub fn use_shapes(config_home: &Path, look: &Look, keep: usize) -> Result<Option<PathBuf>> {
    let css = gtk4_css(config_home);
    let text = crate::paths::read_or_empty(&css)?;
    write_shapes(config_home, look)?;
    if loads_shapes(&text) {
        return Ok(None);
    }
    let line = shapes_line();
    if super::toolkits::whole_theme(&text) {
        let backup = crate::paths::backup(&css, keep.max(1))?;
        // The scheme's colors stay loaded, if they were.
        let colors = format!("@import \"{}\";", super::targets::GTK_FILE);
        let colors = if text.lines().any(|l| l.trim() == colors) {
            format!("{colors}\n")
        } else {
            String::new()
        };
        crate::paths::write_atomic(&css, &format!("{colors}{line}\n"))?;
        return Ok(backup);
    }
    crate::paths::backup(&css, keep)?;
    let sep = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
    crate::paths::write_atomic(&css, &format!("{text}{sep}{line}\n"))?;
    Ok(None)
}

/// Give libadwaita apps their own shapes back: the line out of `gtk.css`,
/// and the file gone.
pub fn drop_shapes(config_home: &Path, keep: usize) -> Result<()> {
    let css = gtk4_css(config_home);
    let text = crate::paths::read_or_empty(&css)?;
    if loads_shapes(&text) {
        crate::paths::backup(&css, keep)?;
        let line = shapes_line();
        let left: String = text.split_inclusive('\n').filter(|l| l.trim() != line).collect();
        crate::paths::write_atomic(&css, &left)?;
    }
    let file = shapes_file(config_home);
    if std::fs::read_to_string(&file).is_ok_and(|t| t.starts_with(SHAPES_MARK)) {
        std::fs::remove_file(&file).map_err(|e| Error::io(&file, e))?;
    }
    Ok(())
}

fn index(look: &Look) -> String {
    format!(
        "[Desktop Entry]\nType=X-GNOME-Metatheme\nName={NAME}\n\
         Comment=hyprcustard's look for GTK: {} in the {} style\nEncoding=UTF-8\n{MARK}\n\n\
         [X-GNOME-Metatheme]\nGtkTheme={NAME}\n",
        look.name.replace('\n', " "),
        look.style
    )
}

/// A color as CSS has it.
fn css(c: Rgb, alpha: f64) -> String {
    if alpha >= 1.0 {
        format!("#{:02x}{:02x}{:02x}", c.red, c.green, c.blue)
    } else {
        format!("rgba({}, {}, {}, {:.3})", c.red, c.green, c.blue, alpha.max(0.0))
    }
}

/// A length in pixels, to a tenth.
fn px(v: f64) -> String {
    let v = (v * 10.0).round() / 10.0;
    if v.fract() == 0.0 {
        format!("{}px", v as i64)
    } else {
        format!("{v}px")
    }
}

/// `url("file:///…")`, with anything a URL cannot hold escaped.
fn file_url(path: &Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    format!("url(\"{out}\")")
}

/// What a style makes of the shapes.
struct Shapes {
    /// The window's own color.
    window: String,
    /// The header bar's color and shading.
    header: String,
    header_shadow: String,
    header_border: String,
    /// A raised face: its color and, for a small neumorphic one, its curve.
    face: String,
    face_image: String,
    /// A pressed-in floor.
    well: String,
    /// The faint face a flat button takes under the pointer.
    hover: String,
    /// A button's, a small control's and a card's corners.
    radius: i64,
    radius_small: i64,
    /// A face's outline: a CSS border.
    border: String,
    /// A pressed-in floor's outline, and a small one's (a check box's).
    well_border: String,
    small_border: String,
    /// Shadows: a raised button, a small raised control, a card, a button
    /// under the pointer, a button held or toggled on, a field, a track.
    raised: String,
    raised_small: String,
    raised_card: String,
    raised_hover: String,
    pressed: String,
    sunk: String,
    sunk_small: String,
    /// A field's focus: its border color and its shadow.
    focus_border: String,
    focus: String,
    /// The chosen one among several (a notebook's tab on show): its face
    /// and shadow.
    chosen: String,
    chosen_shadow: String,
    /// A popup (menu, popover, tooltip): face, outline and shadow.
    popup: String,
    popup_border: String,
    popup_shadow: String,
    /// The accent as a fill, the text on it, and as text.
    fill: Rgb,
    on_fill: Rgb,
    accent_text: Rgb,
    /// The see-through window's views have no color of their own.
    clear_views: bool,
    /// GTK 4 only: where a button moves under the pointer and when held
    /// (neubrutalism lifts it and sits it down into its shadow).
    hover_move: Option<String>,
    press_move: Option<String>,
}

/// GTK widgets are Qt's size, so take Qt's depths.
fn depth(key: &str) -> f64 {
    num("depth.qt", key, true)
}

fn shapes(look: &Look) -> Shapes {
    let c = &look.colors;
    let dark = look.dark;
    let bg = rgb(&c.bg);
    let accent = rgb(&c.accent);
    let on_accent = rgb(&c.on_accent);
    let normal = depth("normal");
    let card = depth("card");
    let small = (normal - 1.0).max(1.0);
    let popup_depth = depth("popup");
    match look.style.as_str() {
        "neubrutalism" => {
            let ink = shade(bg, num("brutal", "ink_shade", dark));
            let ink_css = css(ink, 1.0);
            let w = num("brutal", "ink_width", dark);
            let hard = |o: f64| format!("{} {} 0 0 {ink_css}", px(o), px(o));
            let (s_small, s, s_large) = (
                num("brutal", "shadow_small", dark),
                num("brutal", "shadow", dark),
                num("brutal", "shadow_large", dark),
            );
            let lift = num("brutal", "lift", dark);
            let r = num("brutal", "radius", dark) as i64;
            let face = shade(bg, num("brutal", "face_shade", dark));
            let fill = pop(accent, num("brutal", "pop_fill_luminance", dark));
            Shapes {
                window: css(bg, look.opacity),
                header: css(bg, look.opacity),
                header_shadow: "none".into(),
                header_border: format!("{} solid {ink_css}", px(w)),
                face: css(face, 1.0),
                face_image: "none".into(),
                well: css(face, 1.0),
                hover: css(face, 1.0),
                radius: r,
                radius_small: r,
                border: format!("{} solid {ink_css}", px(w)),
                well_border: format!("{} solid {ink_css}", px(w)),
                small_border: format!("{} solid {ink_css}", px((w - 1.0).max(1.0))),
                raised: hard(s),
                raised_small: hard(s_small),
                raised_card: hard(s),
                raised_hover: hard(s + lift),
                pressed: "none".into(),
                sunk: "none".into(),
                sunk_small: "none".into(),
                focus_border: ink_css.clone(),
                focus: hard(s_small),
                chosen: css(fill, 1.0),
                chosen_shadow: "none".into(),
                popup: css(face, 1.0),
                popup_border: format!("{} solid {ink_css}", px(w)),
                popup_shadow: hard(s_large),
                fill,
                on_fill: ink,
                accent_text: pop(accent, num("brutal", "pop_text_luminance", dark)),
                clear_views: false,
                hover_move: Some(format!("translate({}, {})", px(-lift), px(-lift))),
                press_move: Some(format!("translate({}, {})", px(s), px(s))),
            }
        }
        "acrylic" => {
            // The window's tint is the opacity the user set; a sheet is
            // coated over it (`card_coat`), so it lets through less light.
            let tint = look.frost.clamp(0.3, 0.95);
            let card_coat = num("acrylic", "card_coat", dark);
            let frost = tint + (1.0 - tint) * card_coat;
            let coat = |a: f64| ((a - tint) / (1.0 - tint)).max(0.0);
            let face = shade(bg, num("acrylic", "face_shade", dark));
            let well = shade(bg, num("acrylic", "well_shade", dark));
            let well_alpha = coat((frost + num("acrylic", "well_extra", dark)).min(0.98));
            let drop = css(Rgb::new(0, 0, 0), num("acrylic", "drop_alpha", dark));
            let rim_a = num("acrylic", "rim_alpha", dark);
            let rim = css(Rgb::new(255, 255, 255), rim_a);
            let rim_faint = css(Rgb::new(255, 255, 255), rim_a * 0.4);
            let inner = css(Rgb::new(0, 0, 0), num("acrylic", "inner_alpha", dark));
            let blur = num("acrylic.qt", "drop_blur", dark);
            let blur = if blur > 0.0 { blur } else { num("acrylic", "drop_blur", dark) };
            let sheet = |d: f64| {
                format!(
                    "0 {} {} {drop}, inset 0 1px 0 {rim}, inset 0 0 0 1px {rim_faint}",
                    px(d * num("acrylic", "drop_offset", dark)),
                    px((d * blur).max(1.0) * 2.0)
                )
            };
            let sunk = |d: f64| {
                format!(
                    "inset 0 {} {} {inner}",
                    px(d * num("neu", "sunk_offset", dark)),
                    px((d * num("neu", "sunk_blur", dark)).max(1.0) * 2.0)
                )
            };
            Shapes {
                window: css(bg, tint),
                header: "transparent".into(),
                header_shadow: format!("inset 0 -1px 0 {rim_faint}"),
                header_border: "none".into(),
                face: css(face, card_coat),
                face_image: "none".into(),
                well: css(well, well_alpha),
                hover: css(face, card_coat * 0.6),
                radius: RADIUS.0,
                radius_small: RADIUS.1,
                border: "1px solid transparent".into(),
                well_border: "1px solid transparent".into(),
                small_border: format!("1px solid {rim_faint}"),
                raised: sheet(normal),
                raised_small: sheet(small),
                raised_card: sheet(card),
                raised_hover: sheet(normal),
                pressed: sunk(normal),
                sunk: sunk(normal),
                sunk_small: sunk(small),
                focus_border: css(accent, 0.6),
                focus: sunk(normal),
                chosen: css(face, card_coat),
                chosen_shadow: sheet(small),
                popup: css(bg, frost),
                popup_border: "1px solid transparent".into(),
                popup_shadow: sheet(popup_depth),
                fill: accent,
                on_fill: on_accent,
                accent_text: accent,
                clear_views: true,
                hover_move: None,
                press_move: None,
            }
        }
        _ => {
            let pair = |light: &str, dark_key: &str| {
                let l = shade(bg, num("neu", &format!("{light}_shade"), dark));
                let d = shade(bg, num("neu", &format!("{dark_key}_shade"), dark));
                (
                    css(l, num("neu", &format!("{light}_alpha"), dark)),
                    css(d, num("neu", &format!("{dark_key}_alpha"), dark)),
                )
            };
            let (light, darkc) = pair("shadow_light", "shadow_dark");
            let (inner_light, inner_dark) = pair("inner_light", "inner_dark");
            let raised = |d: f64| {
                let b = px((d * num("neu", "raised_blur", dark)).max(1.0) * 2.0);
                format!("{o} {o} {b} {darkc}, {n} {n} {b} {light}", o = px(d), n = px(-d))
            };
            let sunk = |d: f64| {
                let o = d * num("neu", "sunk_offset", dark);
                let b = px((d * num("neu", "sunk_blur", dark)).max(1.0) * 2.0);
                format!(
                    "inset {o} {o} {b} {inner_dark}, inset {n} {n} {b} {inner_light}",
                    o = px(o),
                    n = px(-o)
                )
            };
            // A popup stands on something not its own color, so it casts
            // one plain shadow (`float_*`).
            let float = {
                let d = popup_depth;
                let shadow = shade(bg, num("neu", "shadow_dark_shade", dark));
                format!(
                    "{o} {o} {b} {}",
                    css(shadow, num("neu", "float_alpha", dark)),
                    o = px(d * num("neu", "float_offset", dark)),
                    b = px(d * num("neu", "float_blur", dark) * 2.0)
                )
            };
            let convex = num("neu", "convex", dark);
            let popup = if dark { shade(bg, num("neu", "popup_shade", dark)) } else { bg };
            let well = shade(bg, num("neu", "well_shade", dark));
            Shapes {
                window: css(bg, look.opacity),
                header: css(bg, look.opacity),
                header_shadow: "none".into(),
                header_border: "none".into(),
                face: css(bg, 1.0),
                face_image: format!(
                    "linear-gradient(to bottom right, {}, {})",
                    css(shade(bg, convex), 1.0),
                    css(shade(bg, -convex), 1.0)
                ),
                well: css(well, 1.0),
                hover: css(shade(bg, if dark { 0.04 } else { -0.03 }), 1.0),
                radius: RADIUS.0,
                radius_small: RADIUS.1,
                border: "1px solid transparent".into(),
                well_border: "1px solid transparent".into(),
                // A small well shows little shading, so it is outlined in
                // the lit edge's color, as hyprtoolkit's controls are.
                small_border: {
                    let lit = shade(bg, num("neu", "shadow_light_shade", dark));
                    format!(
                        "1px solid {}",
                        css(
                            scheme::mix(lit, bg, num("neu", "shadow_light_alpha", dark) * 0.6),
                            1.0
                        )
                    )
                },
                raised: raised(normal),
                raised_small: raised(small),
                raised_card: raised(card),
                raised_hover: raised(normal),
                pressed: sunk(normal),
                sunk: sunk(normal),
                sunk_small: sunk(small),
                focus_border: css(accent, 0.6),
                focus: sunk(normal),
                chosen: css(well, 1.0),
                chosen_shadow: sunk(small),
                popup: css(popup, 1.0),
                popup_border: "1px solid transparent".into(),
                popup_shadow: float,
                fill: accent,
                on_fill: on_accent,
                accent_text: accent,
                clear_views: false,
                hover_move: None,
                press_move: None,
            }
        }
    }
}

/// GTK's named colors (libadwaita's, and GTK 3's older set) in the look's
/// colors.
fn names(look: &Look, s: &Shapes) -> Vec<(&'static str, String)> {
    let c = &look.colors;
    let hex = |h: &str| css(rgb(h), 1.0);
    let bg = rgb(&c.bg);
    let fg = hex(&c.fg);
    let face = match look.style.as_str() {
        "neubrutalism" => shade(bg, num("brutal", "face_shade", look.dark)),
        _ => bg,
    };
    let popup = if look.dark { shade(bg, num("neu", "popup_shade", look.dark)) } else { bg };
    let shadow = |a: f64| css(Rgb::new(0, 0, 0), a);
    let on = |h: &str| {
        let c = rgb(h);
        if scheme::luminance(c) > 0.4 {
            "rgba(0, 0, 0, 0.8)".to_string()
        } else {
            "#ffffff".into()
        }
    };
    let fill = css(s.fill, 1.0);
    let on_fill = css(s.on_fill, 1.0);
    let accent = css(s.accent_text, 1.0);
    let brutal = look.style == "neubrutalism";
    let strong = |h: &str| {
        if brutal {
            css(pop(rgb(h), num("brutal", "pop_fill_luminance", look.dark)), 1.0)
        } else {
            hex(h)
        }
    };
    let strong_text = |h: &str| {
        if brutal {
            css(pop(rgb(h), num("brutal", "pop_text_luminance", look.dark)), 1.0)
        } else {
            hex(h)
        }
    };
    let on_strong = |h: &str| if brutal { on_fill.clone() } else { on(h) };
    let bg_hex = css(bg, 1.0);
    let face_hex = css(face, 1.0);
    let popup_hex = css(popup, 1.0);
    let selected = hex(&c.selection);
    let insensitive = hex(&c.muted);
    vec![
        ("accent_color", accent.clone()),
        ("accent_bg_color", fill.clone()),
        ("accent_fg_color", on_fill.clone()),
        ("destructive_color", strong_text(&c.error)),
        ("destructive_bg_color", strong(&c.error)),
        ("destructive_fg_color", on_strong(&c.error)),
        ("success_color", strong_text(&c.ok)),
        ("success_bg_color", strong(&c.ok)),
        ("success_fg_color", on_strong(&c.ok)),
        ("warning_color", strong_text(&c.warn)),
        ("warning_bg_color", strong(&c.warn)),
        ("warning_fg_color", on_strong(&c.warn)),
        ("error_color", strong_text(&c.error)),
        ("error_bg_color", strong(&c.error)),
        ("error_fg_color", on_strong(&c.error)),
        ("window_bg_color", bg_hex.clone()),
        ("window_fg_color", fg.clone()),
        ("view_bg_color", face_hex.clone()),
        ("view_fg_color", fg.clone()),
        ("headerbar_bg_color", bg_hex.clone()),
        ("headerbar_fg_color", fg.clone()),
        ("headerbar_border_color", fg.clone()),
        ("headerbar_backdrop_color", bg_hex.clone()),
        ("headerbar_shade_color", shadow(0.12)),
        ("headerbar_darker_shade_color", shadow(0.24)),
        ("sidebar_bg_color", bg_hex.clone()),
        ("sidebar_fg_color", fg.clone()),
        ("sidebar_backdrop_color", bg_hex.clone()),
        ("sidebar_shade_color", shadow(0.07)),
        ("sidebar_border_color", hex(&c.border)),
        ("secondary_sidebar_bg_color", bg_hex.clone()),
        ("secondary_sidebar_fg_color", fg.clone()),
        ("secondary_sidebar_backdrop_color", bg_hex.clone()),
        ("secondary_sidebar_shade_color", shadow(0.07)),
        ("secondary_sidebar_border_color", hex(&c.border)),
        ("card_bg_color", face_hex.clone()),
        ("card_fg_color", fg.clone()),
        ("card_shade_color", shadow(0.07)),
        ("thumbnail_bg_color", face_hex.clone()),
        ("thumbnail_fg_color", fg.clone()),
        ("dialog_bg_color", popup_hex.clone()),
        ("dialog_fg_color", fg.clone()),
        ("popover_bg_color", popup_hex.clone()),
        ("popover_fg_color", fg.clone()),
        ("popover_shade_color", shadow(0.07)),
        ("shade_color", shadow(0.07)),
        ("scrollbar_outline_color", shadow(0.5)),
        ("theme_bg_color", bg_hex.clone()),
        ("theme_fg_color", fg.clone()),
        ("theme_base_color", face_hex.clone()),
        ("theme_text_color", fg.clone()),
        ("theme_selected_bg_color", fill.clone()),
        ("theme_selected_fg_color", on_fill.clone()),
        ("theme_unfocused_bg_color", bg_hex.clone()),
        ("theme_unfocused_fg_color", fg.clone()),
        ("theme_unfocused_base_color", face_hex.clone()),
        ("theme_unfocused_text_color", fg.clone()),
        ("theme_unfocused_selected_bg_color", fill.clone()),
        ("theme_unfocused_selected_fg_color", on_fill.clone()),
        ("insensitive_bg_color", bg_hex.clone()),
        ("insensitive_fg_color", insensitive.clone()),
        ("insensitive_base_color", bg_hex.clone()),
        ("unfocused_insensitive_color", insensitive),
        ("borders", hex(&c.border)),
        ("unfocused_borders", hex(&c.border)),
        ("content_view_bg", face_hex.clone()),
        ("text_view_bg", face_hex),
        ("custard_selection", selected),
    ]
}

/// Rules, one per selector list.
struct Sheet(String);

impl Sheet {
    fn rule(&mut self, selectors: &[&str], decls: &[(&str, &str)]) {
        self.0.push_str(&selectors.join(",\n"));
        self.0.push_str(" {\n");
        for (k, v) in decls {
            self.0.push_str(&format!("  {k}: {v};\n"));
        }
        self.0.push_str("}\n");
    }
    fn note(&mut self, text: &str) {
        self.0.push_str(&format!("\n/* {text} */\n"));
    }
}

/// A button that is a button, not a flat one, a window's own or a
/// sidebar's: appended to every button selector, so they all weigh the
/// same and the later wins.
const B: &str = ":not(.flat):not(.titlebutton):not(.sidebar-button):not(.osd)";

/// The stylesheet, for GTK 3 or GTK 4, loading adw-gtk3 from `base`.
pub fn render(look: &Look, gtk4: bool, base: &Path) -> String {
    let v = if gtk4 { "gtk-4.0" } else { "gtk-3.0" };
    let mut out = format!(
        "/* Custard: hyprcustard's look for GTK {}: the colors of {}, in the {} style.\n * \
         Written by hyprcustard, again whenever its theme, style or colors change, so\n * \
         change them there rather than here. Built on adw-gtk3. */\n\
         @import {};\n",
        if gtk4 { 4 } else { 3 },
        look.name.replace("*/", "* /").replace('\n', " "),
        look.style,
        file_url(&base.join(v).join("gtk.css"))
    );
    out.push_str(&rules(look, gtk4));
    out
}

/// The colors and shapes themselves, over whatever theme is under them:
/// adw-gtk3, or libadwaita's own stylesheet.
fn rules(look: &Look, gtk4: bool) -> String {
    let s = shapes(look);
    let mut out = String::new();
    out.push_str("\n/* GTK's named colors, which adw-gtk3 and libadwaita draw with. */\n");
    let named = names(look, &s);
    for (k, v) in &named {
        out.push_str(&format!("@define-color {k} {v};\n"));
    }
    if gtk4 {
        out.push_str("\n:root {\n");
        for (k, v) in named.iter().filter(|(k, _)| *k != "custard_selection") {
            out.push_str(&format!("  --{}: {v};\n", k.replace('_', "-")));
        }
        out.push_str("}\n");
    }

    let mut sh = Sheet(String::new());
    let r = format!("{}px", s.radius);
    let rs = format!("{}px", s.radius_small);
    let fill = css(s.fill, 1.0);
    let on_fill = css(s.on_fill, 1.0);
    let b = |sel: &str| sel.replace("{B}", B);

    sh.note("The window.");
    sh.rule(&["window.background", "window.background.csd"], &[("background-color", &s.window)]);
    sh.rule(
        &["headerbar", ".titlebar:not(headerbar)"],
        &[
            ("background-color", &s.header),
            ("background-image", "none"),
            ("box-shadow", &s.header_shadow),
            ("border-style", "none"),
            ("border-bottom", &s.header_border),
        ],
    );

    sh.note("Buttons: raised faces, pressed in when held or toggled on.");
    let button = b("button{B}");
    let combo = b("combobox button.combo{B}");
    let dropdown = b("dropdown > button{B}");
    let mut faces: Vec<&str> = vec![&button, &combo];
    if gtk4 {
        faces.push(&dropdown);
    }
    sh.rule(
        &faces,
        &[
            ("background-color", &s.face),
            ("background-image", &s.face_image),
            ("border", &s.border),
            ("border-radius", &r),
            ("box-shadow", &s.raised),
            ("color", &css(rgb(&look.colors.fg), 1.0)),
        ],
    );
    let hover = b("button{B}:hover");
    let mut hover_decls = vec![
        ("background-color", s.face.as_str()),
        ("background-image", s.face_image.as_str()),
        ("box-shadow", s.raised_hover.as_str()),
    ];
    if let (true, Some(m)) = (gtk4, s.hover_move.as_deref()) {
        hover_decls.push(("transform", m));
    }
    sh.rule(&[&hover], &hover_decls);
    let held = [b("button{B}:active"), b("button{B}:checked")];
    let mut held_decls = vec![
        ("background-color", s.well.as_str()),
        ("background-image", "none"),
        ("box-shadow", s.pressed.as_str()),
    ];
    if look.style == "neubrutalism" {
        held_decls[0].1 = s.face.as_str();
    }
    sh.rule(&[&held[0], &held[1]], &held_decls);
    // Held, a neubrutalist button sits down into its shadow (GTK 4 only:
    // GTK 3 cannot move a widget). One toggled on stays where it is.
    if let (true, Some(m)) = (gtk4, s.press_move.as_deref()) {
        sh.rule(&[&held[0]], &[("transform", m)]);
    }
    // A toggled-on button in neubrutalism is the accent, as a chosen one,
    // and keeps its shadow.
    if look.style == "neubrutalism" {
        sh.rule(
            &[&b("button{B}:checked")],
            &[("background-color", &fill), ("color", &on_fill), ("box-shadow", &s.raised)],
        );
    }
    sh.rule(
        &[&b("button{B}:disabled")],
        &[("background-image", "none"), ("box-shadow", "none"), ("opacity", "0.6")],
    );
    // Flat buttons stay flat, with a faint face under the pointer; so do a
    // header bar's, as libadwaita has them, and a spin button's.
    let flat_hover = b("headerbar button{B}:hover");
    sh.rule(
        &[&b("headerbar button{B}"), &b("spinbutton button{B}"), &b(".titlebar button{B}")],
        &[
            ("background-color", "transparent"),
            ("background-image", "none"),
            ("box-shadow", "none"),
            ("border-color", "transparent"),
            ("transform", "none"),
        ][..if gtk4 { 5 } else { 4 }],
    );
    sh.rule(
        &[&flat_hover, &b(".titlebar button{B}:hover"), "button.flat:hover"],
        &[("background-color", &s.hover), ("background-image", "none"), ("box-shadow", "none")],
    );
    // The accent's buttons, in a header bar too, where they stay raised.
    for (class, color, fg) in [
        ("suggested-action", fill.clone(), on_fill.clone()),
        (
            "destructive-action",
            named_value(&named, "destructive_bg_color"),
            named_value(&named, "destructive_fg_color"),
        ),
    ] {
        let mut states = Vec::new();
        for place in ["", "headerbar ", ".titlebar "] {
            let base = b(&format!("{place}button.{class}{{B}}"));
            for state in ["", ":hover", ":active", ":checked"] {
                states.push(format!("{base}{state}"));
            }
        }
        let refs: Vec<&str> = states.iter().map(String::as_str).collect();
        sh.rule(
            &refs,
            &[
                ("background-color", &color),
                ("background-image", "none"),
                ("color", &fg),
                ("border", &s.border),
            ],
        );
        let raised = [
            b(&format!("headerbar button.{class}{{B}}")),
            b(&format!(".titlebar button.{class}{{B}}")),
        ];
        sh.rule(&[&raised[0], &raised[1]], &[("box-shadow", &s.raised_small)]);
    }
    let held_flat = [b("headerbar button{B}:active"), b("headerbar button{B}:checked")];
    sh.rule(
        &[&held_flat[0], &held_flat[1]],
        &[("background-color", &s.well), ("box-shadow", &s.sunk_small)],
    );

    sh.note("Fields: pressed in.");
    sh.rule(
        &["entry", "spinbutton:not(.vertical)"],
        &[
            ("background-color", &s.well),
            ("background-image", "none"),
            ("border", &s.well_border),
            ("border-radius", &rs),
            ("box-shadow", &s.sunk),
        ],
    );
    sh.rule(
        &["entry:focus", "entry:focus-within", "spinbutton:not(.vertical):focus"],
        &[("border-color", &s.focus_border), ("box-shadow", &s.focus)],
    );
    // A field inside another (a spin button's own, a combo box's) is part
    // of it.
    sh.rule(
        &["spinbutton entry", "combobox entry", "spinbutton:not(.vertical) > text"],
        &[
            ("background-color", "transparent"),
            ("border-color", "transparent"),
            ("box-shadow", "none"),
        ],
    );

    sh.note("Check boxes and radio buttons: pressed in, raised and filled when on.");
    let (check, radio) =
        if gtk4 { ("checkbutton > check", "checkbutton > radio") } else { ("check", "radio") };
    let check_r = if look.style == "neubrutalism" { "0".to_string() } else { "6px".to_string() };
    sh.rule(
        &[check, radio],
        &[
            ("background-color", &s.well),
            ("background-image", "none"),
            ("border", &s.small_border),
            ("box-shadow", &s.sunk),
        ],
    );
    sh.rule(&[check], &[("border-radius", &check_r)]);
    sh.rule(&[radio], &[("border-radius", "100px")]);
    let on = [
        format!("{check}:checked"),
        format!("{check}:indeterminate"),
        format!("{radio}:checked"),
        format!("{radio}:indeterminate"),
    ];
    let on: Vec<&str> = on.iter().map(String::as_str).collect();
    sh.rule(
        &on,
        &[("background-color", &fill), ("color", &on_fill), ("box-shadow", &s.raised_small)],
    );

    sh.note("Switches, sliders and progress bars: a pressed-in track, a raised knob.");
    let slider = if gtk4 { "switch > slider" } else { "switch slider" };
    let pill = if s.radius == 0 { "0".to_string() } else { "100px".to_string() };
    sh.rule(
        &["switch"],
        &[
            ("background-color", &s.well),
            ("background-image", "none"),
            ("border", &s.well_border),
            ("border-radius", &pill),
            ("box-shadow", &s.sunk_small),
        ],
    );
    // On, the track fills with the accent: washed, under a knob in the full
    // accent, or in neubrutalism the full accent under a plain knob.
    let brutal = look.style == "neubrutalism";
    let track = if brutal { fill.clone() } else { css(s.fill, 0.45) };
    sh.rule(&["switch:checked"], &[("background-color", &track), ("color", &on_fill)]);
    let knob = if look.style == "acrylic" {
        css(shade(rgb(&look.colors.bg), num("acrylic", "face_shade", look.dark)), 0.92)
    } else {
        s.face.clone()
    };
    let knob_border = if look.style == "neubrutalism" { s.border.clone() } else { "none".into() };
    sh.rule(
        &[slider, if gtk4 { "scale > trough > slider" } else { "scale slider" }],
        &[
            ("background-color", &knob),
            ("background-image", &s.face_image),
            ("border", &knob_border),
            ("border-radius", &pill),
            ("box-shadow", &s.raised_small),
        ],
    );
    let slider_on = slider.replace("switch", "switch:checked");
    if brutal {
        // Clear of the track's outline, with a thinner one and no shadow.
        sh.rule(&[slider], &[("border", &s.small_border), ("box-shadow", "none")]);
    } else {
        sh.rule(&[&slider_on], &[("background-color", &fill), ("background-image", "none")]);
    }
    sh.rule(
        &["scale trough", "progressbar trough", "levelbar trough"],
        &[
            ("background-color", &s.well),
            ("background-image", "none"),
            ("border", &s.well_border),
            ("border-radius", &pill),
            ("box-shadow", &s.sunk_small),
        ],
    );
    sh.rule(
        &["scale highlight", "progressbar progress"],
        &[
            ("background-color", &fill),
            ("background-image", "none"),
            ("border-radius", &pill),
            ("box-shadow", "none"),
        ],
    );

    // GTK 3 clips a frame's or a scrolled window's own shadow to its box,
    // so a raised one comes out cut off at its bottom right: what is framed
    // is pressed in instead, whose shading falls inside. Its views take no
    // color of their own, so the shading shows.
    sh.note("Frames and framed lists: pressed into the window.");
    sh.rule(
        &[if gtk4 { "frame" } else { "frame > border" }, "scrolledwindow.frame"],
        &[
            ("background-color", &s.well),
            ("background-image", "none"),
            ("border", &s.well_border),
            ("border-radius", &r),
            ("box-shadow", &s.sunk),
        ],
    );
    sh.rule(
        &[
            "scrolledwindow.frame list",
            "scrolledwindow.frame > viewport",
            "scrolledwindow.frame treeview.view",
            "scrolledwindow.frame textview text",
            "scrolledwindow.frame iconview",
            "scrolledwindow.frame > listview",
            "scrolledwindow.frame > gridview",
            "scrolledwindow.frame > columnview",
            "frame > list",
        ],
        &[("background-color", "transparent")],
    );
    if gtk4 {
        sh.note("Cards and boxed lists: raised out of the window.");
        sh.rule(
            &[".card", "list.boxed-list"],
            &[
                ("background-color", &s.face),
                ("background-image", "none"),
                ("border", &s.border),
                ("border-radius", &r),
                ("box-shadow", &s.raised_card),
            ],
        );
    }

    // A notebook is its tabs on the window, the one on show chosen as the
    // app chooses: pressed in, lifted in acrylic, the accent in
    // neubrutalism.
    sh.note("Notebooks: the tab on show is the chosen one.");
    sh.rule(
        &["notebook", "notebook.frame", "notebook > header", "notebook > stack:not(:only-child)"],
        &[
            ("background-color", "transparent"),
            ("background-image", "none"),
            ("border-color", "transparent"),
            ("box-shadow", "none"),
        ],
    );
    let mut tabs = Vec::new();
    let mut chosen = Vec::new();
    for side in ["top", "bottom", "left", "right"] {
        let tab = format!("notebook > header.{side} > tabs > tab:not(.reorderable-page)");
        chosen.push(format!("{tab}:checked"));
        chosen.push(format!("{tab}:checked:hover"));
        tabs.push(format!("{tab}:hover"));
        tabs.push(tab);
    }
    let tabs: Vec<&str> = tabs.iter().map(String::as_str).collect();
    let chosen: Vec<&str> = chosen.iter().map(String::as_str).collect();
    sh.rule(
        &tabs,
        &[("border-radius", &rs), ("box-shadow", "none"), ("border", "1px solid transparent")],
    );
    let chosen_fg =
        if look.style == "neubrutalism" { on_fill.clone() } else { css(rgb(&look.colors.fg), 1.0) };
    let chosen_border =
        if look.style == "neubrutalism" { s.border.as_str() } else { "1px solid transparent" };
    sh.rule(
        &chosen,
        &[
            ("background-color", &s.chosen),
            ("box-shadow", &s.chosen_shadow),
            ("color", &chosen_fg),
            ("border", chosen_border),
        ],
    );

    if s.clear_views {
        sh.note("A see-through window's views let the frost through.");
        sh.rule(
            &[
                ".view",
                "textview text",
                "treeview.view",
                "iconview",
                "list",
                "listview",
                "columnview",
                "gridview",
                "placessidebar",
                "stacksidebar",
                ".sidebar",
                ".navigation-sidebar",
            ],
            &[("background-color", "transparent")],
        );
    }

    sh.note("Popups: menus, popovers and tooltips.");
    if gtk4 {
        sh.rule(
            &["popover > contents", "popover.menu > contents"],
            &[
                ("background-color", &s.popup),
                ("border", &s.popup_border),
                ("border-radius", &r),
                ("box-shadow", &s.popup_shadow),
            ],
        );
        sh.rule(
            &["popover > arrow"],
            &[("background-color", &s.popup), ("border", &s.popup_border)],
        );
    } else {
        sh.rule(
            &["popover.background"],
            &[
                ("background-color", &s.popup),
                ("border", &s.popup_border),
                ("border-radius", &r),
                ("box-shadow", &s.popup_shadow),
            ],
        );
        sh.rule(
            &["menu", ".menu", ".context-menu"],
            &[("background-color", &s.popup), ("border", &s.popup_border)],
        );
        sh.rule(
            &[".csd.popup decoration"],
            &[("border-radius", &rs), ("box-shadow", &s.popup_shadow)],
        );
    }
    sh.rule(
        &["tooltip.background", "tooltip"],
        &[
            ("background-color", &s.popup),
            ("border", &s.popup_border),
            ("color", &css(rgb(&look.colors.fg), 1.0)),
        ],
    );

    if look.style == "neubrutalism" {
        sh.note("Neubrutalism: square, inked scroll bars and selections.");
        sh.rule(&["scrollbar slider"], &[("border-radius", "0")]);
        sh.rule(&["row", "list > row", "row:selected"], &[("border-radius", "0")]);
        sh.rule(
            &[
                "row:selected",
                "row:selected label",
                "treeview.view:selected",
                "list > row:selected",
                "list > row:selected label",
            ],
            &[("background-color", &fill), ("color", &on_fill)],
        );
        sh.rule(&["row:selected label"], &[("background-color", "transparent")]);
    }

    if gtk4 {
        adwaita_widgets(&mut sh, look, &s);
    }

    out.push_str(&sh.0);
    out
}

/// GTK 4's joined buttons and libadwaita's own widgets, which nothing above
/// names. An app without libadwaita has none of the latter.
fn adwaita_widgets(sh: &mut Sheet, look: &Look, s: &Shapes) {
    let brutal = look.style == "neubrutalism";
    let b = |sel: &str| sel.replace("{B}", B);
    let r = format!("{}px", s.radius);
    let rs = format!("{}px", s.radius_small);
    let pill = if brutal { "0" } else { "100px" };
    let fg = css(rgb(&look.colors.fg), 1.0);
    let fill = css(s.fill, 1.0);
    let on_fill = css(s.on_fill, 1.0);
    let chosen_fg = if brutal { &on_fill } else { &fg };
    let list = |sh: &mut Sheet, sels: &[String], decls: &[(&str, &str)]| {
        let refs: Vec<&str> = sels.iter().map(String::as_str).collect();
        sh.rule(&refs, decls);
    };

    sh.note("Round buttons, and joined ones, which are one shape.");
    list(sh, &[b("button.pill{B}"), b("button.circular{B}")], &[("border-radius", pill)]);
    // (the button after another, the button before another), by direction.
    let mut after = Vec::new();
    let mut before = Vec::new();
    for dir in ["ltr", "rtl"] {
        let joined = b(&format!(".linked:not(.vertical):dir({dir}) > button{{B}}"));
        let split = b(&format!("splitbutton:dir({dir}) > button{{B}}"));
        let menu = b(&format!("splitbutton:dir({dir}) > menubutton > button{{B}}"));
        after.push([format!("{joined}:not(:first-child)"), menu]);
        before.push([format!("{joined}:not(:last-child)"), split]);
    }
    let left = [("border-top-left-radius", "0"), ("border-bottom-left-radius", "0")];
    let right = [("border-top-right-radius", "0"), ("border-bottom-right-radius", "0")];
    list(sh, &after[0], &left);
    list(sh, &before[0], &right);
    list(sh, &after[1], &right);
    list(sh, &before[1], &left);
    let stacked = b(".linked.vertical > button{B}");
    list(
        sh,
        &[format!("{stacked}:not(:first-child)")],
        &[("border-top-left-radius", "0"), ("border-top-right-radius", "0")],
    );
    list(
        sh,
        &[format!("{stacked}:not(:last-child)")],
        &[("border-bottom-left-radius", "0"), ("border-bottom-right-radius", "0")],
    );

    sh.note("Buttons that are flat for where they are, as libadwaita has them.");
    let mut flat = Vec::new();
    let mut flat_hover = Vec::new();
    let mut flat_held = Vec::new();
    for place in [
        ".toolbar button{B}",
        "actionbar button{B}",
        "searchbar button{B}",
        "menubutton.flat > button{B}",
        "dropdown.flat > button{B}",
        "splitbutton.flat > button{B}",
        "splitbutton.flat > menubutton > button{B}",
        "popover button.model{B}",
        "columnview > header > button{B}",
        "treeview > header > button{B}",
    ] {
        let sel = b(place);
        flat_hover.push(format!("{sel}:hover"));
        flat_held.push(format!("{sel}:active"));
        flat_held.push(format!("{sel}:checked"));
        flat.push(sel);
    }
    let flatten = [
        ("background-color", "transparent"),
        ("background-image", "none"),
        ("box-shadow", "none"),
        ("border-color", "transparent"),
        ("transform", "none"),
    ];
    list(sh, &flat, &flatten);
    list(
        sh,
        &flat_hover,
        &[
            ("background-color", &s.hover),
            ("background-image", "none"),
            ("box-shadow", "none"),
            ("transform", "none"),
        ],
    );
    list(
        sh,
        &flat_held,
        &[
            ("background-color", &s.well),
            ("box-shadow", &s.sunk_small),
            ("color", &fg),
            ("transform", "none"),
        ],
    );
    // A window's own buttons are the round images in them.
    let own = b("windowcontrols > button{B}");
    let own = [format!("headerbar {own}"), own];
    let mut states = Vec::new();
    for sel in &own {
        for state in ["", ":hover", ":active", ":checked"] {
            states.push(format!("{sel}{state}"));
        }
    }
    list(sh, &states, &flatten);
    list(sh, &own, &[("border", "none")]);
    sh.rule(&["windowcontrols > button > image"], &[("border-radius", pill)]);
    // An accent named on the button's parent, or a raised one in a header.
    let mut accents = Vec::new();
    for parent in [
        "menubutton.suggested-action > ",
        "splitbutton.suggested-action > ",
        "splitbutton.suggested-action > menubutton > ",
    ] {
        for state in ["", ":hover", ":active", ":checked"] {
            accents.push(b(&format!("{parent}button{{B}}{state}")));
        }
    }
    list(
        sh,
        &accents,
        &[("background-color", &fill), ("background-image", "none"), ("color", &on_fill)],
    );
    list(
        sh,
        &[b("headerbar button.raised{B}"), b(".toolbar button.raised{B}")],
        &[
            ("background-color", &s.face),
            ("background-image", &s.face_image),
            ("border", &s.border),
            ("box-shadow", &s.raised_small),
        ],
    );
    // An outline makes a button taller than libadwaita's, and the header
    // bar with it, so split headers would not line up.
    let outline = if brutal { num("brutal", "ink_width", look.dark) } else { 1.0 };
    let short = px(24.0 - 2.0 * outline);
    list(sh, &[b("headerbar button{B}")], &[("min-height", &short)]);

    sh.note("Header bars that stand on their view's color.");
    sh.rule(
        &["toolbarview > .top-bar headerbar", "toolbarview > .bottom-bar headerbar"],
        &[("background-color", "transparent")],
    );
    if s.clear_views {
        sh.rule(
            &[".sidebar-pane", ".sidebar-pane:backdrop", ".content-pane", ".content-pane:backdrop"],
            &[("background-color", "transparent")],
        );
    }

    sh.note("Spin rows: the row is the field.");
    sh.rule(
        &["row.spin spinbutton", "row.spin spinbutton:focus", "row.spin spinbutton:focus-within"],
        &[
            ("background-color", "transparent"),
            ("border-color", "transparent"),
            ("box-shadow", "none"),
        ],
    );
    let spin = b("row.spin spinbutton > button{B}");
    list(
        sh,
        &[spin.clone(), format!("{spin}:hover")],
        &[
            ("background-color", &s.face),
            ("background-image", &s.face_image),
            ("border", if brutal { &s.small_border } else { &s.border }),
            ("border-radius", pill),
            ("box-shadow", &s.raised_small),
            ("transform", "none"),
        ],
    );
    list(
        sh,
        &[format!("{spin}:active")],
        &[
            ("background-color", &s.well),
            ("background-image", "none"),
            ("box-shadow", &s.sunk_small),
        ],
    );

    sh.note("Rows that are cards of their own.");
    sh.rule(
        &["list.boxed-list-separate > row"],
        &[
            ("background-color", &s.face),
            ("border", &s.border),
            ("border-radius", &r),
            ("box-shadow", &s.raised_card),
        ],
    );

    sh.note("Toggle groups: a pressed-in track, the chosen one raised.");
    sh.rule(
        &["toggle-group:not(.flat)"],
        &[
            ("background-color", &s.well),
            ("border", &s.well_border),
            ("border-radius", &r),
            ("box-shadow", &s.sunk_small),
        ],
    );
    sh.rule(&["toggle-group > toggle"], &[("border-radius", &rs)]);
    let (on_face, on_image, on_shadow) = if brutal {
        (&fill, "none", "none")
    } else {
        (&s.face, s.face_image.as_str(), s.raised_small.as_str())
    };
    sh.rule(
        &["toggle-group:not(.flat) > toggle:checked"],
        &[
            ("background-color", on_face),
            ("background-image", on_image),
            ("color", chosen_fg),
            ("box-shadow", on_shadow),
        ],
    );

    sh.note("The page, tab or view on show: the chosen one, as in the app.");
    sh.rule(
        &[
            "viewswitcher button.toggle:checked",
            "headerbar viewswitcher button.toggle:checked",
            "toggle-group.flat > toggle:checked",
            "tabbar tabbox tab:selected",
            ".navigation-sidebar > row:selected",
        ],
        &[
            ("background-color", &s.chosen),
            ("background-image", "none"),
            ("color", chosen_fg),
            ("border-radius", &rs),
            ("box-shadow", &s.chosen_shadow),
        ],
    );

    sh.note("Banners, toasts and dialogs.");
    let tint = css(s.fill, if brutal { 1.0 } else { 0.18 });
    let edge = if brutal { s.border.clone() } else { "none".to_string() };
    sh.rule(
        &["banner > revealer > widget", "banner > revealer > widget:backdrop"],
        &[
            ("background-color", &tint),
            ("color", chosen_fg),
            ("border-bottom", &edge),
            ("box-shadow", "none"),
        ],
    );
    sh.rule(
        &["toast"],
        &[
            ("background-color", &css(solid_popup(look), 1.0)),
            ("color", &fg),
            ("border", &s.popup_border),
            ("border-radius", pill),
            ("box-shadow", &s.popup_shadow),
        ],
    );
    sh.rule(
        &["floating-sheet > sheet"],
        &[
            ("background-color", &css(solid_popup(look), 1.0)),
            ("border", &s.popup_border),
            ("border-radius", &r),
            ("box-shadow", &s.popup_shadow),
            ("outline", "none"),
        ],
    );
    if brutal {
        sh.rule(&["window.csd"], &[("border-radius", "0")]);
    }
}

/// A popup's solid color, for one with nothing blurred behind it.
fn solid_popup(look: &Look) -> Rgb {
    let bg = rgb(&look.colors.bg);
    match look.style.as_str() {
        "neubrutalism" => shade(bg, num("brutal", "face_shade", look.dark)),
        _ if look.dark => shade(bg, num("neu", "popup_shade", look.dark)),
        _ => bg,
    }
}

fn named_value(named: &[(&str, String)], key: &str) -> String {
    named.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gruvbox() -> super::super::scheme::Scheme {
        crate::colors::named::builtins()[0].scheme()
    }

    fn base_dir() -> PathBuf {
        PathBuf::from("/usr/share/themes/adw-gtk3-dark")
    }

    #[test]
    fn it_loads_adw_gtk3_first_and_defines_the_names() {
        let look = Look::plain(&gruvbox());
        for gtk4 in [false, true] {
            let text = render(&look, gtk4, &base_dir());
            let first = text.lines().find(|l| l.starts_with('@')).unwrap();
            let v = if gtk4 { "gtk-4.0" } else { "gtk-3.0" };
            assert_eq!(
                first,
                format!("@import url(\"file:///usr/share/themes/adw-gtk3-dark/{v}/gtk.css\");")
            );
            assert!(text.contains(&format!("@define-color window_bg_color {};", look.colors.bg)));
            assert_eq!(text.contains("--window-bg-color:"), gtk4, "CSS variables only in GTK 4");
            assert_eq!(text.contains("transform"), gtk4, "GTK 3 has no transform");
            assert!(text.matches('{').count() == text.matches('}').count());
        }
    }

    #[test]
    fn each_style_comes_through() {
        let mut look = Look::plain(&gruvbox());
        let neu = render(&look, false, &base_dir());
        assert!(neu.contains("border-radius: 12px"));
        assert!(neu.contains("inset "), "pressed-in fields");

        look.style = "neubrutalism".into();
        let brutal = render(&look, true, &base_dir());
        assert!(brutal.contains("3px solid #000000"), "black ink");
        assert!(brutal.contains("5px 5px 0 0 #000000"), "hard shadows");
        assert!(!brutal.contains("border-radius: 12px"));
        assert!(brutal.contains("transform: translate(-2px, -2px)"), "lifts under the pointer");

        look.style = "acrylic".into();
        look.frost = 0.7;
        let acrylic = render(&look, false, &base_dir());
        let bg = rgb(&look.colors.bg);
        assert!(
            acrylic.contains(&format!(
                "background-color: rgba({}, {}, {}, 0.700)",
                bg.red, bg.green, bg.blue
            )),
            "the window as see-through as the app's"
        );
        assert!(acrylic.contains("A see-through window's views"));
    }

    #[test]
    fn libadwaita_gets_the_rules_without_a_theme_to_load() {
        let mut look = Look::plain(&gruvbox());
        for style in ["neumorphic", "acrylic", "neubrutalism"] {
            look.style = style.into();
            let text = render_shapes(&look);
            assert!(text.starts_with(SHAPES_MARK));
            assert!(!text.contains("@import"), "libadwaita brings its own stylesheet");
            assert!(text.contains("toggle-group"));
            assert!(text.matches('{').count() == text.matches('}').count());
            assert!(!render(&look, false, &base_dir()).contains("toggle-group"), "not GTK 3's");
        }
    }

    #[test]
    fn shapes_go_in_and_come_out_of_gtk_css() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let css = home.join("gtk-4.0/gtk.css");
        let read = || std::fs::read_to_string(&css).unwrap();
        let mut look = Look::plain(&gruvbox());
        std::fs::create_dir_all(home.join("gtk-4.0")).unwrap();
        let before = "@import \"hyprcustard-colors.css\";\nwindow { margin: 0; }\n";
        std::fs::write(&css, before).unwrap();
        assert!(!shapes_on(home));

        assert!(use_shapes(home, &look, 0).unwrap().is_none());
        assert!(shapes_on(home));
        assert_eq!(read(), format!("{before}{}\n", shapes_line()), "last, over the colors");
        assert!(!super::super::toolkits::whole_theme(&read()), "ours is not a theme of theirs");
        use_shapes(home, &look, 0).unwrap();
        assert_eq!(read().matches(SHAPES_FILE).count(), 1);

        assert!(!write_shapes(home, &look).unwrap(), "nothing changed");
        look.style = "neubrutalism".into();
        assert!(write_shapes(home, &look).unwrap());

        drop_shapes(home, 0).unwrap();
        assert_eq!(read(), before);
        assert!(!shapes_file(home).exists());

        // A file of the user's by that name is neither written nor removed.
        std::fs::write(shapes_file(home), "button { color: red; }").unwrap();
        assert!(use_shapes(home, &look, 0).is_err());
        assert_eq!(read(), before);
        drop_shapes(home, 0).unwrap();
        assert!(shapes_file(home).exists());
        std::fs::remove_file(shapes_file(home)).unwrap();

        // A whole theme is set aside; the scheme's colors stay loaded.
        std::fs::write(&css, format!("@import \"some/theme.css\";\n{before}")).unwrap();
        use_shapes(home, &look, 0).unwrap();
        assert_eq!(read(), format!("@import \"hyprcustard-colors.css\";\n{}\n", shapes_line()));
        drop_shapes(home, 0).unwrap();
        assert_eq!(read(), "@import \"hyprcustard-colors.css\";\n");

        // A file that cannot be read is left as it is, not taken for empty.
        let latin1 = b"/* caf\xe9 */\nwindow { margin: 0; }\n";
        std::fs::write(&css, latin1).unwrap();
        assert!(use_shapes(home, &look, 0).is_err());
        assert_eq!(std::fs::read(&css).unwrap(), latin1);
        assert!(!shapes_file(home).exists());
    }

    #[test]
    fn a_path_is_escaped_in_its_url() {
        assert_eq!(file_url(Path::new("/a b/\"c\"")), "url(\"file:///a%20b/%22c%22\")");
    }

    #[test]
    fn it_writes_its_own_folder_and_no_one_elses() {
        let tmp = tempfile::tempdir().unwrap();
        let themes = tmp.path().join("themes");
        let adw = themes.join("adw-gtk3-dark");
        std::fs::create_dir_all(adw.join("gtk-3.0")).unwrap();
        std::fs::write(adw.join("index.theme"), "").unwrap();
        let desk = Desktop { theme_dirs: vec![themes.clone()], ..Default::default() };
        let look = Look::plain(&gruvbox());
        assert!(look.dark);

        let dir = themes.join(NAME);
        assert!(write(&dir, &look, &desk).unwrap());
        assert!(ours(&dir));
        let css = std::fs::read_to_string(dir.join("gtk-3.0/gtk.css")).unwrap();
        assert!(css.contains(&adw.to_string_lossy().to_string()));
        assert!(dir.join("gtk-4.0/gtk.css").is_file());
        assert!(!write(&dir, &look, &desk).unwrap(), "nothing changed the second time");
        // In use, it counts as following the scheme, as adw-gtk3 does.
        let using = Desktop { gtk_theme: NAME.into(), ..desk.clone() };
        assert!(using.gtk_theme_follows());

        // Someone else's Custard is left alone.
        let other = themes.join("Other");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("index.theme"), "[Desktop Entry]\nName=Custard\n").unwrap();
        assert!(write(&other, &look, &desk).is_err());

        // Without adw-gtk3 there is nothing to build on.
        let none = Desktop { theme_dirs: vec![tmp.path().join("nowhere")], ..Default::default() };
        assert!(write(&dir, &look, &none).is_err());
    }

    /// Writes the theme in every style for a look at it: set
    /// `CUSTARD_GTK_OUT` to a themes folder and run with `--ignored`.
    #[test]
    #[ignore]
    fn write_for_a_look() {
        let Some(out) = std::env::var_os("CUSTARD_GTK_OUT") else { return };
        let out = PathBuf::from(out);
        let desk =
            Desktop { theme_dirs: vec![PathBuf::from("/usr/share/themes")], ..Default::default() };
        for dark in [true, false] {
            let scheme = if dark { gruvbox() } else { super::super::scheme::flipped(&gruvbox()) };
            for style in ["neumorphic", "acrylic", "neubrutalism"] {
                let mut look = Look::plain(&scheme);
                look.style = style.into();
                look.frost = 0.65;
                let name = format!("Custard-{style}-{}", if dark { "dark" } else { "light" });
                let dir = out.join(&name);
                let base = base(&desk, look.dark).unwrap();
                std::fs::create_dir_all(dir.join("gtk-3.0")).unwrap();
                std::fs::create_dir_all(dir.join("gtk-4.0")).unwrap();
                std::fs::write(dir.join("index.theme"), index(&look)).unwrap();
                std::fs::write(dir.join("gtk-3.0/gtk.css"), render(&look, false, &base)).unwrap();
                std::fs::write(dir.join("gtk-4.0/gtk.css"), render(&look, true, &base)).unwrap();
                std::fs::write(dir.join("gtk-4.0").join(SHAPES_FILE), render_shapes(&look))
                    .unwrap();
            }
        }
    }
}
