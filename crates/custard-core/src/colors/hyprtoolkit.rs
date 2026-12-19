//! hyprtoolkit's palette, in hyprcustard's look.
//!
//! hyprtoolkit (hyprpwcenter, hyprlauncher, hyprshutdown, Hyprland's own
//! dialogs) reads its colors, corner rounding, fonts and icon theme from
//! `~/.config/hypr/hyprtoolkit.conf`. It draws every control the same way: a
//! fill in `base` with a 1px border in `alternate_base`, on a window in
//! `background`, with no shadows. So a style can only come through in those
//! colors and the rounding, and this file makes them as close to the app's
//! own window as that allows:
//!
//! - neumorphic: controls are the pressed-in floor (`well`), outlined in the
//!   lit edge's color, rounded as the app's cards are;
//! - neubrutalism: lifted faces in black ink, square corners, and the
//!   accents at full strength;
//! - acrylic: the window as see-through as the app's, which Hyprland blurs
//!   when its blur is on, frosted controls over it, and a lit rim.
//!
//! The colors are those of the theme the app is wearing; the numbers come
//! from `style/spec.toml`, which the app, the bar and the Qt style draw from.

use std::path::Path;
use std::sync::OnceLock;

use material_colors::color::Rgb;

use super::scheme::{self, Scheme};
use super::toolkits::{Desktop, Interface};
use crate::settings::Settings;
use crate::theme::{self, Palette, Theme};

/// The styles' numbers. Built into the program, so a test (`style_spec`)
/// already holds them in step with what the app draws.
const SPEC: &str = include_str!("../../../../style/spec.toml");

/// The app's corner rounding, which `Theme.qml` keeps outside the spec:
/// cards and buttons, and small shapes.
const RADIUS: (i64, i64) = (12, 8);

pub(crate) fn spec() -> &'static toml::Table {
    static SPEC_TABLE: OnceLock<toml::Table> = OnceLock::new();
    SPEC_TABLE.get_or_init(|| SPEC.parse().unwrap_or_default())
}

/// A number from the spec, as a dark or a light background has it. A table
/// inside another is named with a dot: `depth.bar`.
pub(crate) fn num(table: &str, key: &str, dark: bool) -> f64 {
    let as_f = |v: &toml::Value| v.as_float().or_else(|| v.as_integer().map(|i| i as f64));
    let mut parts = table.split('.');
    let first = parts.next().and_then(|p| spec().get(p));
    let v = parts.fold(first, |t, p| t.and_then(|t| t.get(p))).and_then(|t| t.get(key));
    match v {
        Some(toml::Value::Array(pair)) if pair.len() == 2 => {
            as_f(&pair[if dark { 0 } else { 1 }]).unwrap_or(0.0)
        }
        Some(v) => as_f(v).unwrap_or(0.0),
        None => 0.0,
    }
}

/// What the palette is made from.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// The theme's name, for the file's header.
    pub name: String,
    /// The app's colors.
    pub colors: Palette,
    /// Whether they are a dark theme's.
    pub dark: bool,
    /// The theme's window opacity, 0.3 to 1.
    pub opacity: f64,
    /// `neumorphic`, `neubrutalism` or `acrylic`.
    pub style: String,
    /// In acrylic, how opaque a window's own tint is: the opacity the user
    /// set. A card is coated over it (spec `acrylic.card_coat`).
    pub frost: f64,
    /// The interface font, when one is set.
    pub font: Option<String>,
    /// The monospace font, when one is set.
    pub mono: Option<String>,
    /// The icon theme in use, when known.
    pub icon_theme: Option<String>,
    /// The red of the bar's notification mark: the color scheme's `base08`,
    /// or the theme's error color without one.
    pub red: String,
    /// The scheme's aqua or blue (`base0C`, `base0D`), whichever is nearer
    /// teal; without a scheme, whichever of the theme's colored roles is.
    pub teal: String,
}

/// What the look takes from the desktop rather than from the app: its fonts
/// and icon theme. Reading it starts a program, so what only shows the look
/// uses one read earlier.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct System {
    /// The interface font's family.
    pub font: Option<String>,
    /// The monospaced font's family.
    pub mono: Option<String>,
    /// The icon theme.
    pub icon_theme: Option<String>,
}

impl System {
    /// Ask the desktop.
    pub fn read(config_home: &Path) -> System {
        let gsettings = Interface::default();
        System::read_with(config_home, &gsettings, &Desktop::read_with(config_home, &gsettings))
    }

    /// [`System::read`], from what another reader already has.
    pub fn read_with(config_home: &Path, gsettings: &Interface, desktop: &Desktop) -> System {
        let fonts = crate::fonts::read_with(config_home, gsettings);
        System {
            font: fonts.interface.map(|f| f.family),
            mono: fonts.mono.map(|f| f.family),
            icon_theme: desktop.icon_theme.clone(),
        }
    }
}

impl Look {
    /// The scheme's colors in the default style, with nothing else set.
    pub fn plain(scheme: &Scheme) -> Look {
        let t = theme::from_scheme(scheme);
        Look {
            name: t.name,
            colors: t.colors,
            dark: t.dark,
            opacity: 1.0,
            style: crate::settings::STYLES[0].into(),
            frost: crate::settings::ACRYLIC_OPACITY,
            font: None,
            mono: None,
            icon_theme: None,
            red: scheme.base(0x8).to_string(),
            teal: nearest_teal([scheme.base(0xC), scheme.base(0xD)]),
        }
    }

    /// The app's look: the theme it wears, in its style and font. A theme
    /// that follows the color scheme (or Qt, whose colors the scheme sets
    /// when the app writes them) takes `scheme`, the one being applied.
    pub fn of(
        theme: &Theme,
        settings: &Settings,
        scheme: Option<&Scheme>,
        system: &System,
    ) -> Look {
        let t = match scheme {
            Some(s) if theme.id == "scheme" || theme.system => theme::from_scheme(s),
            _ => theme.clone(),
        };
        // The bar's marks take the scheme's own colors whatever the app
        // wears, as the Quickshell bar does.
        let (red, teal) = match scheme {
            Some(s) => (s.base(0x8).to_string(), nearest_teal([s.base(0xC), s.base(0xD)])),
            None => {
                let p = &t.colors;
                (p.error.clone(), nearest_teal([&p.accent, &p.accent_alt, &p.ok, &p.warn]))
            }
        };
        let font = Some(settings.font.trim().to_string())
            .filter(|f| !f.is_empty())
            .or_else(|| system.font.clone());
        let style = if crate::settings::STYLES.contains(&settings.style.as_str()) {
            settings.style.clone()
        } else {
            crate::settings::STYLES[0].into()
        };
        Look {
            name: t.name,
            colors: t.colors,
            dark: t.dark,
            opacity: (t.opacity as f64).clamp(0.3, 1.0),
            style,
            frost: settings.acrylic_opacity,
            font,
            mono: system.mono.clone(),
            icon_theme: system.icon_theme.clone(),
            red,
            teal,
        }
    }

    /// [`Look::of`] from what is saved: the app's settings, and the theme
    /// named in its block of the Hyprland config. For when the app is not
    /// the one applying, as when the watcher follows the wallpaper.
    pub fn saved(scheme: &Scheme) -> Look {
        let (settings, _) = Settings::load();
        let id = crate::session::read_config(&settings.resolved_config_path())
            .map(|c| c.theme)
            .unwrap_or_default();
        let (themes, _) = theme::load_all();
        let theme = themes.into_iter().find(|t| t.id == id).unwrap_or_else(theme::slate);
        let system = System::read(&crate::paths::apps_config_home());
        Look::of(&theme, &settings, Some(scheme), &system)
    }
}

/// Of `colors`, the one whose hue is nearest teal-blue.
fn nearest_teal<const N: usize>(colors: [&str; N]) -> String {
    const TEAL: f64 = 195.0;
    let off = |hex: &str| {
        let hue = material_colors::hct::Hct::new(rgb(hex)).get_hue();
        let d = (hue - TEAL).abs() % 360.0;
        d.min(360.0 - d)
    };
    colors.into_iter().min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or("#000000").to_string()
}

pub(crate) fn rgb(hex: &str) -> Rgb {
    scheme::parse(hex).unwrap_or(Rgb::new(128, 128, 128))
}

/// Toward white (positive) or black (negative), as `Theme.qml`'s `_shade`.
pub(crate) fn shade(c: Rgb, amount: f64) -> Rgb {
    if amount >= 0.0 {
        scheme::mix(Rgb::new(255, 255, 255), c, amount)
    } else {
        scheme::mix(Rgb::new(0, 0, 0), c, -amount)
    }
}

/// `rgba(rrggbbaa)`, hyprlang's spelling.
fn rgba(c: Rgb, alpha: f64) -> String {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("rgba({:02x}{:02x}{:02x}{a:02x})", c.red, c.green, c.blue)
}

fn to_hsl(c: Rgb) -> (f64, f64, f64) {
    let (r, g, b) = (c.red as f64 / 255.0, c.green as f64 / 255.0, c.blue as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    (h, s, l)
}

fn from_hsl(h: f64, s: f64, l: f64) -> Rgb {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h * 6.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let f = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Rgb::new(f(r), f(g), f(b))
}

/// Neubrutalism's accent at full strength, as `Theme.qml`'s `_pop`: the hue
/// kept, saturated to at least the spec's share, at a set luminance. A gray
/// stays gray.
pub(crate) fn pop(c: Rgb, target: f64) -> Rgb {
    let (h, s, _) = to_hsl(c);
    let sat = if s < 0.08 { s } else { s.max(num("brutal", "pop_saturation", true)) };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..18 {
        let mid = (lo + hi) / 2.0;
        if scheme::luminance(from_hsl(h, sat, mid)) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    from_hsl(h, sat, (lo + hi) / 2.0)
}

/// The file's text.
pub fn render(look: &Look) -> String {
    let c = &look.colors;
    let dark = look.dark;
    let bg = rgb(&c.bg);
    let fg = rgb(&c.fg);
    let mut accent = rgb(&c.accent);
    let mut second = rgb(&c.accent_alt);
    let mut link = accent;
    let on_accent = rgb(&c.on_accent);
    // hyprtoolkit puts `background` on a light accent and `bright_text` on a
    // dark one, so bright_text is the lighter of the two texts.
    let mut bright =
        if scheme::luminance(on_accent) > scheme::luminance(fg) { on_accent } else { fg };
    let window_alpha;
    let base;
    let border;
    let rounding;
    match look.style.as_str() {
        "neubrutalism" => {
            window_alpha = look.opacity;
            base = (shade(bg, num("brutal", "face_shade", dark)), 1.0);
            border = (shade(bg, num("brutal", "ink_shade", dark)), 1.0);
            let r = spec().get("brutal").and_then(|t| t.get("radius")).and_then(|v| v.as_integer());
            let r = r.unwrap_or(0);
            rounding = (r, r);
            // On a dark background a fill is popped bright, and hyprtoolkit
            // writes on it in the dark background. A light background's
            // would be near white on it, so there the accents take the
            // darker, text strength, which takes bright_text: white.
            let fill = if dark {
                num("brutal", "pop_fill_luminance", dark)
            } else {
                num("brutal", "pop_text_luminance", dark)
            };
            accent = pop(rgb(&c.accent), fill);
            second = pop(rgb(&c.accent_alt), fill);
            link = pop(rgb(&c.accent), num("brutal", "pop_text_luminance", dark));
            if !dark {
                bright = Rgb::new(255, 255, 255);
            }
        }
        "acrylic" => {
            // The window's tint is the opacity the user set, as the app's
            // own window has it; a card is coated over it (`card_coat`).
            let tint = look.frost.clamp(0.3, 0.95);
            window_alpha = tint;
            base =
                (shade(bg, num("acrylic", "face_shade", dark)), num("acrylic", "card_coat", dark));
            border = (Rgb::new(255, 255, 255), num("acrylic", "rim_alpha", dark));
            rounding = RADIUS;
        }
        _ => {
            window_alpha = look.opacity;
            base = (shade(bg, num("neu", "well_shade", dark)), 1.0);
            // The lit edge, laid over the background.
            let lit = shade(bg, num("neu", "shadow_light_shade", dark));
            border = (scheme::mix(lit, bg, num("neu", "shadow_light_alpha", dark)), 1.0);
            rounding = RADIUS;
        }
    }

    let mut out = format!(
        "# hyprtoolkit in hyprcustard's look: the colors of {}, in the {} style.\n\
         # Rewritten when the scheme, the theme, the style or the font changes, so\n\
         # change them in hyprcustard rather than here. Your own settings go in\n\
         # hyprtoolkit.conf, after the line that loads this file.\n",
        look.name.replace('\n', " "),
        look.style
    );
    for (k, v) in [
        ("background", rgba(bg, window_alpha)),
        ("base", rgba(base.0, base.1)),
        ("alternate_base", rgba(border.0, border.1)),
        ("text", rgba(fg, 1.0)),
        ("bright_text", rgba(bright, 1.0)),
        ("link_text", rgba(link, 1.0)),
        ("accent", rgba(accent, 1.0)),
        ("accent_secondary", rgba(second, 1.0)),
    ] {
        out.push_str(&format!("{k} = {v}\n"));
    }
    out.push_str(&format!("rounding_large = {}\nrounding_small = {}\n", rounding.0, rounding.1));
    // A family hyprlang would cut short (a `#` starts a comment) is left out.
    let safe = |s: &Option<String>| s.clone().filter(|f| !f.is_empty() && !f.contains(['#', '\n']));
    for (k, v) in [
        ("font_family", safe(&look.font)),
        ("font_family_monospace", safe(&look.mono)),
        ("icon_theme", safe(&look.icon_theme)),
    ] {
        if let Some(v) = v {
            out.push_str(&format!("{k} = {v}\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gruvbox() -> Scheme {
        crate::colors::named::builtins()[0].scheme()
    }

    fn value<'a>(text: &'a str, key: &str) -> &'a str {
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("{key} = ")))
            .unwrap_or_else(|| panic!("no {key} in\n{text}"))
    }

    #[test]
    fn the_spec_is_built_in_and_read() {
        assert_eq!(num("neu", "well_shade", true), -0.16);
        assert_eq!(num("neu", "well_shade", false), -0.05);
        assert_eq!(num("brutal", "ink_width", true), 3.0);
    }

    #[test]
    fn each_style_comes_through() {
        let mut look = Look::plain(&gruvbox());
        let neu = render(&look);
        assert_eq!(value(&neu, "rounding_large"), "12");
        assert!(value(&neu, "background").ends_with("ff)"), "opaque window");

        look.style = "neubrutalism".into();
        let brutal = render(&look);
        assert_eq!(value(&brutal, "rounding_small"), "0");
        assert_eq!(value(&brutal, "alternate_base"), "rgba(000000ff)", "black ink");
        // The accent popped to the fill's luminance.
        let accent = scheme::parse(&value(&brutal, "accent")[5..11]).unwrap();
        assert!((scheme::luminance(accent) - 0.42).abs() < 0.02);

        look.style = "acrylic".into();
        look.frost = 0.7;
        let acrylic = render(&look);
        let alpha = |k: &str| u8::from_str_radix(&value(&acrylic, k)[11..13], 16).unwrap();
        assert_eq!(alpha("background"), (0.7_f64 * 255.0).round() as u8, "as the app's window");
        assert!(alpha("base") < 255 && alpha("alternate_base") < 255);
    }

    #[test]
    fn fonts_and_icons_are_written_when_known_and_safe() {
        let mut look = Look::plain(&gruvbox());
        assert!(!render(&look).contains("font_family"));
        look.font = Some("Inter".into());
        look.mono = Some("Bad # Font".into());
        look.icon_theme = Some("Papirus-Dark".into());
        let text = render(&look);
        assert_eq!(value(&text, "font_family"), "Inter");
        assert!(!text.contains("font_family_monospace"));
        assert_eq!(value(&text, "icon_theme"), "Papirus-Dark");
    }

    #[test]
    fn a_light_brutal_accent_takes_white_text() {
        let mut look = Look::plain(&crate::colors::scheme::flipped(&gruvbox()));
        assert!(!look.dark);
        look.style = "neubrutalism".into();
        let text = render(&look);
        assert_eq!(value(&text, "bright_text"), "rgba(ffffffff)");
        let accent = scheme::parse(&value(&text, "accent")[5..11]).unwrap();
        assert!(scheme::luminance(accent) < 0.2, "dark enough for white");
    }
}
