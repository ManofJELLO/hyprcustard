//! A color scheme: the Material roles and a base16 set, side by side.
//!
//! Both come out of every scheme whatever made it, so anything written for
//! another app can use either vocabulary. A wallpaper or a picked color makes
//! the Material roles directly — the same library matugen uses — and the
//! base16 set is derived from them. A named palette is the other way round:
//! it is a base16 set, and the Material roles are derived from that.

use std::collections::BTreeMap;

use material_colors::blend::harmonize;
use material_colors::color::Rgb;
use material_colors::contrast::ratio_of_tones;
use material_colors::dynamic_color::{DynamicScheme, Variant};
use material_colors::hct::Hct;
use material_colors::palette::TonalPalette;
use serde::{Deserialize, Serialize};

/// Every Material role a scheme carries, in the order matugen lists them.
pub const ROLES: &[&str] = &[
    "background",
    "on_background",
    "surface",
    "surface_dim",
    "surface_bright",
    "surface_container_lowest",
    "surface_container_low",
    "surface_container",
    "surface_container_high",
    "surface_container_highest",
    "on_surface",
    "surface_variant",
    "on_surface_variant",
    "inverse_surface",
    "inverse_on_surface",
    "outline",
    "outline_variant",
    "shadow",
    "scrim",
    "surface_tint",
    "primary",
    "on_primary",
    "primary_container",
    "on_primary_container",
    "inverse_primary",
    "secondary",
    "on_secondary",
    "secondary_container",
    "on_secondary_container",
    "tertiary",
    "on_tertiary",
    "tertiary_container",
    "on_tertiary_container",
    "error",
    "on_error",
    "error_container",
    "on_error_container",
    "primary_fixed",
    "primary_fixed_dim",
    "on_primary_fixed",
    "on_primary_fixed_variant",
    "secondary_fixed",
    "secondary_fixed_dim",
    "on_secondary_fixed",
    "on_secondary_fixed_variant",
    "tertiary_fixed",
    "tertiary_fixed_dim",
    "on_tertiary_fixed",
    "on_tertiary_fixed_variant",
    "source_color",
];

/// The styles a seed color can be turned into a scheme with, as
/// `(id, label, hint)`. The ids are matugen's `--type` names without the
/// `scheme-` prefix.
pub const STYLES: &[(&str, &str, &str)] = &[
    ("tonal-spot", "Tonal spot", "Calm: the seed's hue, softly. Matugen's default."),
    ("content", "Content", "Keeps close to the wallpaper's actual colors."),
    ("fidelity", "Fidelity", "Like Content, holding the seed's own chroma."),
    ("vibrant", "Vibrant", "Saturated accents, colorful surfaces."),
    ("expressive", "Expressive", "Playful: the hues are shifted away from the seed."),
    ("rainbow", "Rainbow", "Gray surfaces, colorful accents."),
    ("fruit-salad", "Fruit salad", "Bold, with the hues rotated."),
    ("neutral", "Neutral", "Nearly gray, with a hint of the seed."),
    ("monochrome", "Monochrome", "Grays only."),
];

/// A finished scheme.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scheme {
    /// What it is called: a palette's name, or what the seed came from.
    pub name: String,
    /// Whether the surfaces are dark.
    pub dark: bool,
    /// The seed color, or a named palette's main accent, as `#rrggbb`.
    pub source: String,
    /// Every name in [`ROLES`], as `#rrggbb`.
    pub roles: BTreeMap<String, String>,
    /// `base00` to `base0F`, as `#rrggbb`.
    pub base16: Vec<String>,
}

/// The least a terminal's selection stands apart from the background and
/// from each accent, as a contrast ratio.
const SELECTION_APART: f64 = 1.6;

/// The least a terminal's plain blue reads at on the background.
const BLUE_READS: f64 = 3.0;

/// The contrast colored text should have on a [`Scheme::highlight`].
const HIGHLIGHT_READS: f64 = 3.0;

impl Scheme {
    /// A terminal's selection: its background and its text.
    ///
    /// It is the secondary container where that stands apart from both the
    /// background and every accent, the terminal's deeper blue included. At higher contrast Material lifts that
    /// container to the accents' own tone, and a word in an accent color
    /// then looks the same as a selected one. The selection moves to the tone
    /// furthest from both instead, in the same hue.
    pub fn selection(&self) -> (String, String) {
        let was = self.role("secondary_container").to_string();
        let text = self.role("on_secondary_container").to_string();
        let ground = tone_of(self.role("surface"));
        // base03 is comments; 08 and up are the accents.
        let words: Vec<f64> = std::iter::once(3)
            .chain(8..16)
            .map(|n| tone_of(self.base(n)))
            .chain([tone_of(&self.deep_blue())])
            .collect();
        let apart = |t: f64| {
            words.iter().map(|w| ratio_of_tones(t, *w)).fold(ratio_of_tones(t, ground), f64::min)
        };
        let Some(color) = parse(&was) else { return (was, text) };
        if apart(tone_of(&was)) >= SELECTION_APART {
            return (was, text);
        }
        let best = (0..=100).map(f64::from).max_by(|a, b| apart(*a).total_cmp(&apart(*b)));
        let hct = Hct::new(color);
        let ground = hex(Hct::from(hct.get_hue(), hct.get_chroma(), best.unwrap_or(50.0)).into());
        let reads = |c: &str| ratio_of_tones(tone_of(c), tone_of(&ground));
        let text = [self.role("on_surface"), &text, "#ffffff", "#000000"]
            .into_iter()
            .find(|c| reads(c) >= 4.5)
            .unwrap_or(if reads("#ffffff") >= reads("#000000") { "#ffffff" } else { "#000000" })
            .to_string();
        (ground, text)
    }

    /// A terminal's sixteen colors, in its palette's order.
    ///
    /// The bright ones are the accents, and so are the plain ones but blue.
    /// Terminal programs use blue as a background, under plain text or
    /// bright colors, more than any other, so it is a deeper one.
    pub fn terminal(&self) -> [String; 16] {
        let mut out =
            [0x0, 0x8, 0xB, 0xA, 0xD, 0xE, 0xC, 0x5, 0x3, 0x8, 0xB, 0xA, 0xD, 0xE, 0xC, 0x7]
                .map(|n| self.base(n).to_string());
        out[4] = self.deep_blue();
        out
    }

    /// The blue accent moved toward the background, to where text on it
    /// reads as well as it does as text, but still as text: at
    /// [`BLUE_READS`] or what it had, if that was less.
    fn deep_blue(&self) -> String {
        let blue = self.base(0xD);
        let Some(color) = parse(blue) else { return blue.to_string() };
        let (ground, text) = (tone_of(self.role("surface")), tone_of(self.role("on_surface")));
        let was = tone_of(blue);
        let least = ratio_of_tones(was, ground).min(BLUE_READS);
        let step = if ground < was { -1.0 } else { 1.0 };
        let mut deep = was;
        while ratio_of_tones(deep, text) < ratio_of_tones(deep, ground)
            && ratio_of_tones(deep + step, ground) >= least
        {
            deep += step;
        }
        if deep == was {
            return blue.to_string();
        }
        let hct = Hct::new(color);
        hex(Hct::from(hct.get_hue(), hct.get_chroma(), deep).into())
    }

    /// A background for selected text that keeps its own colors, as Claude
    /// Code draws it: the terminal's selection where the text and every
    /// accent read on it, or else, in the same hue, the tone the accents read
    /// best on that suits plain text and stands apart from the background.
    pub fn highlight(&self) -> String {
        let was = self.selection().0;
        let ground = tone_of(self.role("surface"));
        let text = tone_of(self.role("on_surface"));
        let reads = |t: f64| {
            (8..16)
                .map(|n| ratio_of_tones(t, tone_of(self.base(n))))
                .fold(ratio_of_tones(t, text), f64::min)
        };
        // From the background toward the text: past it, a dark scheme's would
        // be a black hole.
        let fits = |t: f64, apart: f64| {
            (t > ground) == (text > ground)
                && ratio_of_tones(t, ground) >= apart
                && ratio_of_tones(t, text) >= 4.5
        };
        let Some(color) = parse(self.role("secondary_container")) else { return was };
        if fits(tone_of(&was), SELECTION_APART) && reads(tone_of(&was)) >= HIGHLIGHT_READS {
            return was;
        }
        // A palette with soft text has less room between the two; the softest
        // cannot have both, so there the text gets what is left.
        let best = [SELECTION_APART, 1.4, 1.2]
            .into_iter()
            .find_map(|apart| {
                (0..=100)
                    .map(f64::from)
                    .filter(|t| fits(*t, apart))
                    .max_by(|a, b| reads(*a).total_cmp(&reads(*b)))
            })
            .or_else(|| {
                (0..=100)
                    .map(f64::from)
                    .filter(|t| {
                        (*t > ground) == (text > ground) && ratio_of_tones(*t, ground) >= 1.2
                    })
                    .max_by(|a, b| ratio_of_tones(*a, text).total_cmp(&ratio_of_tones(*b, text)))
            });
        let hct = Hct::new(color);
        best.map_or(was, |t| hex(Hct::from(hct.get_hue(), hct.get_chroma(), t).into()))
    }

    /// `color` moved toward the text color until it reads on `on` at
    /// `least`, or is as far as the text itself.
    pub fn toward_text(&self, color: &str, on: &str, least: f64) -> String {
        let Some(from) = parse(color) else { return color.to_string() };
        let (on, text) = (tone_of(on), tone_of(self.role("on_surface")));
        let mut tone = tone_of(color);
        if ratio_of_tones(tone, on) >= least && (tone > on) == (text > on) {
            return color.to_string();
        }
        while ratio_of_tones(tone, on) < least || (tone > on) != (text > on) {
            if (text - tone).abs() <= 1.0 {
                tone = text;
                break;
            }
            tone += (text - tone).signum();
        }
        let hct = Hct::new(from);
        hex(Hct::from(hct.get_hue(), hct.get_chroma(), tone).into())
    }

    /// A role's color, or black for a name the scheme does not have.
    pub fn role(&self, name: &str) -> &str {
        self.roles.get(name).map(String::as_str).unwrap_or("#000000")
    }

    /// `base00` .. `base0F` by number.
    pub fn base(&self, n: usize) -> &str {
        self.base16.get(n).map(String::as_str).unwrap_or("#000000")
    }

    /// Every name a colors file defines, with its color: the roles, then the
    /// base16 set. This is the documented vocabulary of every file written.
    pub fn named(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> =
            ROLES.iter().map(|r| (r.to_string(), self.role(r).to_string())).collect();
        for (i, c) in self.base16.iter().enumerate() {
            out.push((format!("base{i:02X}"), c.clone()));
        }
        out
    }
}

/// The Material variant behind a style id, defaulting to tonal spot.
pub fn variant(style: &str) -> Variant {
    match style {
        "content" => Variant::Content,
        "fidelity" => Variant::Fidelity,
        "vibrant" => Variant::Vibrant,
        "expressive" => Variant::Expressive,
        "rainbow" => Variant::Rainbow,
        "fruit-salad" => Variant::FruitSalad,
        "neutral" => Variant::Neutral,
        "monochrome" => Variant::Monochrome,
        _ => Variant::TonalSpot,
    }
}

/// The cast of a wallpaper's neutral areas, for surfaces to take on: its
/// hue, and how strong it is in HCT chroma.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cast {
    /// HCT hue, 0 to 360.
    pub hue: f64,
    /// HCT chroma; near 0 for a gray.
    pub chroma: f64,
}

/// A family of hue a wallpaper has (see [`super::extract::hues`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hue {
    /// HCT hue, 0 to 360.
    pub hue: f64,
    /// Its typical HCT chroma.
    pub chroma: f64,
    /// Its share of the picture's color, 0 to 1.
    pub share: f64,
}

/// What a seed scheme is built with besides the seed, style and contrast.
#[derive(Debug, Clone, PartialEq)]
pub struct Shaping {
    /// Tint the surfaces with this rather than the seed's hue.
    pub cast: Option<Cast>,
    /// How strongly surfaces are tinted: 1 is the style's own, 0 gray, up to
    /// [`MAX_TINT`].
    pub tint: f64,
    /// The wallpaper's hue families, to build base16's accents from. Empty
    /// keeps base16's own hues.
    pub hues: Vec<Hue>,
    /// Mid-tone surfaces in the primary's hue, muted, with light text: a
    /// dark scheme as apps see it. See [`Shade::Mid`].
    pub mid: bool,
    /// A light scheme's background tone, within [`LIGHT_TONES`].
    pub light_tone: f64,
    /// A dark scheme's background tone, within [`DARK_TONES`].
    pub dark_tone: f64,
    /// How muted a mid scheme's surfaces are: 0 the most color
    /// ([`MID_MOST`]), 1 gray. It stands in for the tint there.
    pub mid_muted: f64,
}

impl Default for Shaping {
    fn default() -> Self {
        Self {
            cast: None,
            tint: 1.0,
            hues: Vec::new(),
            mid: false,
            light_tone: LIGHT_TONE,
            dark_tone: DARK_TONE,
            mid_muted: MID_MUTED,
        }
    }
}

/// How light a seed scheme's surfaces are.
///
/// Material's own are at the ends: light surfaces at tone 98, nearly white,
/// and dark ones at tone 6, nearly black. Both are moved in from there:
/// light to an off-white or light gray that shows its tint, dark far enough
/// off black that shading and the steps between containers still show.
/// Text and accents keep Material's tones, so their contrast holds.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shade {
    /// Surfaces this many tones below Material's.
    Light(f64),
    /// The primary's hue, muted, at a middle tone: a background with color
    /// that is still calm to look at, under light text.
    Mid,
    /// Surfaces this many tones above Material's.
    Dark(f64),
}

/// Material's own background tones, light and dark, at standard contrast.
const MATERIAL_LIGHT: f64 = 98.0;
const MATERIAL_DARK: f64 = 6.0;
/// A light scheme's background tone: off-white turning light gray. Lower
/// than [`LIGHT_TONES`]' start and primary text would fall under 4.5:1.
pub const LIGHT_TONE: f64 = 90.0;
/// The range the light background's tone can be set in.
pub const LIGHT_TONES: (f64, f64) = (87.0, 98.0);
/// A dark scheme's background tone, off black.
pub const DARK_TONE: f64 = 11.0;
/// The range the dark background's tone can be set in.
pub const DARK_TONES: (f64, f64) = (2.0, 20.0);
/// A mid scheme's background tone.
const MID_TONE: f64 = 30.0;
/// The lightest a mid scheme's surface goes, so white text still reads on
/// it at 5:1. Material spreads its surfaces further apart at higher
/// contrast, which would otherwise take the top ones past it.
const MID_TOP: f64 = 46.0;
/// How muted a mid scheme's surfaces are by default, 0 to 1.
pub const MID_MUTED: f64 = 0.5;
/// The most chroma a mid scheme's surfaces take, at no muting.
const MID_MOST: f64 = 32.0;
/// The tone a mid scheme's colored containers go down to, so they stand
/// apart from its surfaces rather than matching them.
const MID_CONTAINER: i32 = 18;

/// The background roles and containers, from the neutral palette.
const SURFACES: &[&str] = &[
    "background",
    "surface",
    "surface_dim",
    "surface_bright",
    "surface_container_lowest",
    "surface_container_low",
    "surface_container",
    "surface_container_high",
    "surface_container_highest",
];
/// The roles from the neutral variant palette.
const VARIANTS: &[&str] = &["surface_variant", "on_surface_variant", "outline", "outline_variant"];
/// The colored containers.
const CONTAINERS: &[&str] =
    &["primary_container", "secondary_container", "tertiary_container", "error_container"];

/// Text roles and the backgrounds they are read on. Reshading moves the
/// backgrounds and not the text, so afterwards each of these is moved as far
/// as it takes to read as well as Material made it, up to [`TEXT_RATIO`]: a
/// mid scheme's containers go dark under what was dark text, and a terminal
/// selection (on_secondary_container on secondary_container) came out the
/// same color as its text.
const TEXT_ON: &[(&str, &[&str])] = &[
    ("on_background", &["background"]),
    (
        "on_surface",
        &[
            "surface",
            "surface_container_lowest",
            "surface_container_low",
            "surface_container",
            "surface_container_high",
            "surface_container_highest",
        ],
    ),
    (
        "on_surface_variant",
        &["surface", "surface_variant", "surface_container", "surface_container_high"],
    ),
    ("on_primary_container", &["primary_container"]),
    ("on_secondary_container", &["secondary_container"]),
    ("on_tertiary_container", &["tertiary_container"]),
    ("on_error_container", &["error_container"]),
];
/// The contrast a text role is brought back up to at most: 7:1, WCAG's AAA.
const TEXT_RATIO: f64 = 7.0;

impl Shade {
    /// A surface's tone, from Material's.
    fn surface(self, t: f64) -> f64 {
        match self {
            Shade::Light(drop) => t - drop,
            Shade::Dark(lift) => t + lift,
            // Material's dark ladder (4 to 24) spread a little tighter
            // above the mid background.
            Shade::Mid => (MID_TONE + (t - 6.0) * 0.9).min(MID_TOP),
        }
    }

    /// A neutral variant role's tone, from Material's: the pale ones move
    /// with the surfaces, the text-like ones stay where they read.
    fn variant(self, t: f64) -> f64 {
        match self {
            Shade::Light(drop) if t > 60.0 => t - drop,
            Shade::Dark(lift) if t < 50.0 => t + lift,
            Shade::Mid if t < 50.0 => t + 18.0,
            Shade::Mid => t + (100.0 - t) * 0.3,
            _ => t,
        }
    }

    /// base16's eight grays, background first.
    fn grays(self) -> [i32; 8] {
        let at = |t: f64| t.round().clamp(0.0, 100.0) as i32;
        match self {
            Shade::Light(drop) => {
                [at(98.0 - drop), at(94.0 - drop), at(87.0 - drop), 50, 30, 10, 6, 0]
            }
            Shade::Mid => [30, 35, 44, 62, 82, 92, 96, 99],
            // Comments (base03) keep their distance from a lifted background.
            Shade::Dark(lift) => {
                let comment = (50.0 + lift).clamp(50.0, 60.0);
                [at(6.0 + lift), at(12.0 + lift), at(22.0 + lift), at(comment), 80, 90, 95, 99]
            }
        }
    }
}

fn tone_of(hex_color: &str) -> f64 {
    parse(hex_color).map(|c| Hct::new(c).get_tone()).unwrap_or(0.0)
}

/// Move a scheme's surfaces to `shade`'s tones (see [`Shade`]).
fn reshade(roles: &mut BTreeMap<String, String>, s: &DynamicScheme, shade: Shade) {
    let at = |p: &TonalPalette, t: f64| hex(p.tone(t.round().clamp(0.0, 100.0) as i32));
    let before = roles.clone();
    for name in SURFACES {
        let t = shade.surface(tone_of(&roles[*name]));
        roles.insert(name.to_string(), at(&s.neutral_palette, t));
    }
    for name in VARIANTS {
        let t = shade.variant(tone_of(&roles[*name]));
        roles.insert(name.to_string(), at(&s.neutral_variant_palette, t));
    }
    for name in CONTAINERS {
        let p = match *name {
            "primary_container" => &s.primary_palette,
            "secondary_container" => &s.secondary_palette,
            "tertiary_container" => &s.tertiary_palette,
            _ => &s.error_palette,
        };
        let t = match shade {
            // Material's light containers (tone 90) would vanish into the
            // lowered surfaces.
            Shade::Light(drop) => tone_of(&roles[*name]) - drop,
            Shade::Mid => f64::from(MID_CONTAINER),
            Shade::Dark(_) => continue,
        };
        roles.insert(name.to_string(), at(p, t));
    }
    keep_contrast(roles, &before, s);
}

/// Move each text role in [`TEXT_ON`] until it reads on its backgrounds as
/// well as it did in `before`, up to [`TEXT_RATIO`]. It moves away from
/// them on the side it is on, unless only the other side gets there: dark
/// text on a container that went dark turns light.
fn keep_contrast(
    roles: &mut BTreeMap<String, String>,
    before: &BTreeMap<String, String>,
    s: &DynamicScheme,
) {
    for (text, grounds) in TEXT_ON {
        let palette = match *text {
            "on_surface_variant" => &s.neutral_variant_palette,
            "on_primary_container" => &s.primary_palette,
            "on_secondary_container" => &s.secondary_palette,
            "on_tertiary_container" => &s.tertiary_palette,
            "on_error_container" => &s.error_palette,
            _ => &s.neutral_palette,
        };
        // The worst contrast of tone `t` against the grounds in `m`.
        let worst = |m: &BTreeMap<String, String>, t: f64| {
            grounds.iter().map(|g| ratio_of_tones(t, tone_of(&m[*g]))).fold(f64::INFINITY, f64::min)
        };
        let want = worst(before, tone_of(&before[*text])).min(TEXT_RATIO);
        let from = tone_of(&roles[*text]).round();
        if worst(roles, from) >= want {
            continue;
        }
        let mean = grounds.iter().map(|g| tone_of(&roles[*g])).sum::<f64>() / grounds.len() as f64;
        let side_up = from > mean;
        let (top, bottom) = (worst(roles, 100.0), worst(roles, 0.0));
        let up = if side_up { top >= want || top >= bottom } else { bottom < want && top > bottom };
        let mut t = from;
        while worst(roles, t) < want && (if up { t < 100.0 } else { t > 0.0 }) {
            t += if up { 1.0 } else { -1.0 };
        }
        roles.insert(text.to_string(), hex(palette.tone(t as i32)));
    }
}

/// The chroma at which a wallpaper's cast tints surfaces fully. Below it the
/// tint fades, so a wallpaper with truly gray shadows gets gray surfaces
/// rather than a hue read out of noise.
const FULL_CAST: f64 = 4.0;

/// The most a scheme's surfaces can be tinted, as a multiple of the style's
/// own chroma.
pub const MAX_TINT: f64 = 4.0;

/// Build a scheme from one seed color.
///
/// `contrast` runs from -1 (softer) through 0 (as designed) to 1 (sharper).
pub fn from_seed(name: &str, seed: Rgb, style: &str, dark: bool, contrast: f64) -> Scheme {
    from_seed_with(name, seed, style, dark, contrast, &Shaping::default())
}

/// The other kind of the same scheme, light for dark or dark for light,
/// for something that asks for the other (the bar's light/dark choice). It
/// is built from the scheme's seed, a named palette's main accent, in the
/// calm tonal-spot style.
pub fn flipped(s: &Scheme) -> Scheme {
    let seed = parse(&s.source).unwrap_or(Rgb::new(0x83, 0xa5, 0x98));
    from_seed(&s.name, seed, "tonal-spot", !s.dark, 0.0)
}

/// [`from_seed`], shaped further by `with`.
///
/// Material gives every surface the seed's hue at low chroma, so an orange
/// seed makes brown backgrounds even when the wallpaper's darks are cool.
/// With a cast the accents still come from the seed, but the neutral
/// palettes take the cast's hue. Their chroma stays the style's own, faded
/// when the cast is weaker than [`FULL_CAST`].
///
/// The tint scales the surfaces' chroma, cast or not: 1 is the style's own,
/// 0 gray, up to [`MAX_TINT`]. Material keeps dark surfaces so faintly
/// tinted that every style and seed reads as the same near-black in an app;
/// more tint lets the wallpaper's color into backgrounds, bars and sidebars.
///
/// With hues, base16's accents are made from them (see
/// [`wallpaper_accents`]) rather than from base16's own eight hues.
pub fn from_seed_with(
    name: &str,
    seed: Rgb,
    style: &str,
    dark: bool,
    contrast: f64,
    with: &Shaping,
) -> Scheme {
    let level =
        |t: f64, (lo, hi): (f64, f64), or: f64| if t.is_finite() { t.clamp(lo, hi) } else { or };
    let shade = match (with.mid, dark) {
        (true, _) => Shade::Mid,
        (false, true) => Shade::Dark(level(with.dark_tone, DARK_TONES, DARK_TONE) - MATERIAL_DARK),
        (false, false) => {
            Shade::Light(MATERIAL_LIGHT - level(with.light_tone, LIGHT_TONES, LIGHT_TONE))
        }
    };
    // Mid is built as a dark scheme: light text and accents.
    let dark = dark || with.mid;
    let mut s =
        DynamicScheme::by_variant(seed, &variant(style), dark, Some(contrast.clamp(-1.0, 1.0)));
    let (cast, tint) = (with.cast, with.tint);
    let tint = if tint.is_finite() { tint.clamp(0.0, MAX_TINT) } else { 1.0 };
    let (hue, variant_hue, keep) = match cast {
        Some(c) => (c.hue, c.hue, (c.chroma / FULL_CAST).clamp(0.0, 1.0)),
        None => (s.neutral_palette.hue(), s.neutral_variant_palette.hue(), 1.0),
    };
    if cast.is_some() || tint != 1.0 {
        s.neutral_palette = TonalPalette::of(hue, s.neutral_palette.chroma() * keep * tint);
        s.neutral_variant_palette =
            TonalPalette::of(variant_hue, s.neutral_variant_palette.chroma() * keep * tint);
    }
    let three = main_hues(seed, &with.hues);
    // Secondary and tertiary take the wallpaper's next two hues, at the
    // style's own strength, so the style still shows.
    if let Some(f) = three.get(1) {
        s.secondary_palette = TonalPalette::of(f.hue, s.secondary_palette.chroma());
    }
    if let Some(f) = three.get(2) {
        s.tertiary_palette = TonalPalette::of(f.hue, s.tertiary_palette.chroma());
    }
    // Mid surfaces take the primary's hue, muted, whatever the cast: the
    // color of the background is the point of it.
    if shade == Shade::Mid {
        let muted = level(with.mid_muted, (0.0, 1.0), MID_MUTED);
        let chroma = (1.0 - muted) * MID_MOST;
        let hue = s.primary_palette.hue();
        s.neutral_palette = TonalPalette::of(hue, chroma);
        s.neutral_variant_palette = TonalPalette::of(hue, (chroma * 1.25).min(MID_MOST));
    }
    let mut roles = BTreeMap::new();
    for name in ROLES {
        let rgb = if *name == "source_color" { seed } else { role_of(&s, name) };
        roles.insert(name.to_string(), hex(rgb));
    }
    reshade(&mut roles, &s, shade);
    Scheme {
        name: name.to_string(),
        dark,
        source: hex(seed),
        roles,
        base16: base16_from_material(&s, seed, style, shade, &three),
    }
}

/// The three hues a wallpaper's scheme is built from: the seed's own family
/// first, as primary, then the biggest of the rest, as secondary and
/// tertiary. Every other hue in the picture is left out, as if it were not
/// there: matching to all of them made every wallpaper's palette alike.
///
/// The seed's family is the one within [`SEED_REACH`] of it. When it has
/// none (a small bright subject picked as the most colorful color), the
/// seed stands for itself.
fn main_hues(seed: Rgb, hues: &[Hue]) -> Vec<Hue> {
    if hues.is_empty() {
        return Vec::new();
    }
    let mut by_share = hues.to_vec();
    by_share.sort_by(|a, b| b.share.total_cmp(&a.share));
    let s = Hct::new(seed);
    let own = by_share
        .iter()
        .enumerate()
        .filter(|(_, f)| hue_distance(f.hue, s.get_hue()) <= SEED_REACH)
        .min_by(|(_, a), (_, b)| {
            hue_distance(a.hue, s.get_hue()).total_cmp(&hue_distance(b.hue, s.get_hue()))
        })
        .map(|(i, _)| i);
    let primary = match own {
        Some(i) => by_share.remove(i),
        None => Hue { hue: s.get_hue(), chroma: s.get_chroma(), share: SEED_SHARE },
    };
    std::iter::once(primary).chain(by_share).take(3).collect()
}

/// How far from the seed, in degrees, a hue family counts as the seed's.
const SEED_REACH: f64 = 30.0;

/// The share a seed with no family of its own is counted as having.
const SEED_SHARE: f64 = 0.05;

fn role_of(s: &DynamicScheme, name: &str) -> Rgb {
    match name {
        "background" => s.background(),
        "on_background" => s.on_background(),
        "surface" => s.surface(),
        "surface_dim" => s.surface_dim(),
        "surface_bright" => s.surface_bright(),
        "surface_container_lowest" => s.surface_container_lowest(),
        "surface_container_low" => s.surface_container_low(),
        "surface_container" => s.surface_container(),
        "surface_container_high" => s.surface_container_high(),
        "surface_container_highest" => s.surface_container_highest(),
        "on_surface" => s.on_surface(),
        "surface_variant" => s.surface_variant(),
        "on_surface_variant" => s.on_surface_variant(),
        "inverse_surface" => s.inverse_surface(),
        "inverse_on_surface" => s.inverse_on_surface(),
        "outline" => s.outline(),
        "outline_variant" => s.outline_variant(),
        "shadow" => s.shadow(),
        "scrim" => s.scrim(),
        "surface_tint" => s.surface_tint(),
        "primary" => s.primary(),
        "on_primary" => s.on_primary(),
        "primary_container" => s.primary_container(),
        "on_primary_container" => s.on_primary_container(),
        "inverse_primary" => s.inverse_primary(),
        "secondary" => s.secondary(),
        "on_secondary" => s.on_secondary(),
        "secondary_container" => s.secondary_container(),
        "on_secondary_container" => s.on_secondary_container(),
        "tertiary" => s.tertiary(),
        "on_tertiary" => s.on_tertiary(),
        "tertiary_container" => s.tertiary_container(),
        "on_tertiary_container" => s.on_tertiary_container(),
        "error" => s.error(),
        "on_error" => s.on_error(),
        "error_container" => s.error_container(),
        "on_error_container" => s.on_error_container(),
        "primary_fixed" => s.primary_fixed(),
        "primary_fixed_dim" => s.primary_fixed_dim(),
        "on_primary_fixed" => s.on_primary_fixed(),
        "on_primary_fixed_variant" => s.on_primary_fixed_variant(),
        "secondary_fixed" => s.secondary_fixed(),
        "secondary_fixed_dim" => s.secondary_fixed_dim(),
        "on_secondary_fixed" => s.on_secondary_fixed(),
        "on_secondary_fixed_variant" => s.on_secondary_fixed_variant(),
        "tertiary_fixed" => s.tertiary_fixed(),
        "tertiary_fixed_dim" => s.tertiary_fixed_dim(),
        "on_tertiary_fixed" => s.on_tertiary_fixed(),
        "on_tertiary_fixed_variant" => s.on_tertiary_fixed_variant(),
        _ => Rgb::new(0, 0, 0),
    }
}

/// base16's accents as designed — red, orange, yellow, green, cyan, blue,
/// magenta, brown — as HCT (hue, chroma).
const ACCENTS: [(f64, f64); 8] = [
    (25.0, 60.0),
    (55.0, 55.0),
    (95.0, 50.0),
    (145.0, 45.0),
    (195.0, 40.0),
    (265.0, 45.0),
    (330.0, 45.0),
    (50.0, 25.0),
];

/// base16 out of a Material scheme.
///
/// The eight grays are tones of the scheme's neutral palette, so they carry
/// its tint. Without `hues` the eight accents keep base16's meaning —
/// base08 is a red, base0D a blue — each pulled a little toward the seed so
/// they sit together. With them, the accents come from the wallpaper (see
/// [`wallpaper_accents`]). Either way their strength follows the style (see
/// [`accent_strength`]).
fn base16_from_material(
    s: &DynamicScheme,
    seed: Rgb,
    style: &str,
    shade: Shade,
    hues: &[Hue],
) -> Vec<String> {
    let dark = !matches!(shade, Shade::Light(_));
    let mut out: Vec<String> =
        shade.grays().iter().map(|t| hex(s.neutral_palette.tone(*t))).collect();
    let strength = accent_strength(style, seed);
    let accents = if hues.is_empty() {
        classic_accents(seed, strength, dark)
    } else {
        wallpaper_accents(hues, seed, strength, dark)
    };
    out.extend(accents.into_iter().map(hex));
    out
}

/// The tone accents are drawn at.
fn accent_tone(dark: bool) -> f64 {
    if dark {
        75.0
    } else {
        40.0
    }
}

/// base16's own eight hues, each harmonized toward the seed.
fn classic_accents(seed: Rgb, strength: f64, dark: bool) -> [Rgb; 8] {
    let mut i = 0;
    ACCENTS.map(|(hue, chroma)| {
        // Red is also the error color, which Material keeps red in every
        // style, so it never fades below the neutral style's.
        let k = if i == 0 { strength.max(ACCENT_STRENGTH_NEUTRAL) } else { strength };
        i += 1;
        classic(hue, chroma, seed, k, dark)
    })
}

fn classic(hue: f64, chroma: f64, seed: Rgb, strength: f64, dark: bool) -> Rgb {
    harmonize(Hct::from(hue, chroma * strength, accent_tone(dark)).into(), seed)
}

/// How far, in degrees, a wallpaper's hue may be from red and still stand
/// in for base08.
const RED_REACH: f64 = 45.0;

/// The degrees of hue distance a family's whole share of the picture is
/// worth when slots choose among families: a big one wins slots a little
/// further from it than a small one.
const SHARE_PULL: f64 = 40.0;

/// The most tone the slots sharing one family spread either side of the
/// accent tone.
const TONE_SPREAD: f64 = 15.0;

fn hue_distance(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

/// `to - from`, the short way round, -180 to 180.
fn hue_offset(from: f64, to: f64) -> f64 {
    let d = (to - from).rem_euclid(360.0);
    if d > 180.0 {
        d - 360.0
    } else {
        d
    }
}

/// base16's accents out of the wallpaper's main hue families (see
/// [`main_hues`]).
///
/// Each slot takes the family nearest its own hue, a big family reaching a
/// little further than a small one, so the picture's colors fill the
/// palette and a hue it does not have is left out: with no cyan in it,
/// base0C becomes its nearest — a teal from the blues, or a green. Slots
/// that land on the same family are told apart by tone, and lean a few
/// degrees toward their own hue.
///
/// base08 is the exception: it is also the error color, so it stays a red
/// when the picture has none near red.
///
/// Each family's own chroma sets the accents' strength, kept within reach
/// of base16's design, and the style scales it as it does the classic ones.
fn wallpaper_accents(hues: &[Hue], seed: Rgb, strength: f64, dark: bool) -> [Rgb; 8] {
    let pick: Vec<usize> = ACCENTS
        .iter()
        .map(|(hue, _)| {
            (0..hues.len())
                .min_by(|&a, &b| {
                    let cost = |f: &Hue| hue_distance(*hue, f.hue) - SHARE_PULL * f.share;
                    cost(&hues[a]).total_cmp(&cost(&hues[b]))
                })
                .unwrap_or(0)
        })
        .collect();
    let red_stays = hue_distance(ACCENTS[0].0, hues[pick[0]].hue) > RED_REACH;
    // Within a family, the slot nearest it keeps the base tone and the
    // others step away from it, alternately lighter and darker, the steps
    // shrinking as more slots share it so all stay within the range.
    let mut tone_offset = [0.0f64; 8];
    for (f, family) in hues.iter().enumerate() {
        let mut slots: Vec<usize> =
            (0..8).filter(|&i| pick[i] == f && !(i == 0 && red_stays)).collect();
        let distance = |i: usize| hue_distance(ACCENTS[i].0, family.hue);
        slots.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
        let reach = slots.len().saturating_sub(1).div_ceil(2).max(1) as f64;
        let step = (TONE_SPREAD / reach).min(9.0);
        for (rank, &i) in slots.iter().enumerate() {
            let side = if rank % 2 == 1 { 1.0 } else { -1.0 };
            tone_offset[i] = rank.div_ceil(2) as f64 * side * step;
        }
    }
    let base = accent_tone(dark);
    // Lighter means away from the background: up when dark, down when light.
    let away = if dark { 1.0 } else { -1.0 };
    let mut out = [Rgb::new(0, 0, 0); 8];
    for (i, (slot_hue, design)) in ACCENTS.into_iter().enumerate() {
        let f = &hues[pick[i]];
        let k = if i == 0 { strength.max(ACCENT_STRENGTH_NEUTRAL) } else { strength };
        if i == 0 && red_stays {
            out[i] = classic(slot_hue, design, seed, k, dark);
            continue;
        }
        let lean = hue_offset(f.hue, slot_hue).clamp(-15.0, 15.0);
        // base16's design chroma, against its typical 50, scales the
        // family's: brown stays a muted one.
        let chroma = f.chroma.clamp(24.0, 72.0) * design / 50.0 * k;
        let tone = base + away * tone_offset[i];
        out[i] = Hct::from((f.hue + lean).rem_euclid(360.0), chroma, tone).into();
    }
    out
}

/// The neutral style's accent strength, and the least base08 gets.
const ACCENT_STRENGTH_NEUTRAL: f64 = 0.4;

/// How strong base16's accents are for a style, against tonal spot's 1.
///
/// Terminals and prompts draw almost everything colored with these, so they
/// have to follow the style for the style to show there: monochrome makes
/// grays, neutral muted colors, vibrant and fruit salad saturated ones.
/// Content and fidelity follow the seed's own chroma, as their Material
/// palettes do. The screen's gamut still caps the result.
fn accent_strength(style: &str, seed: Rgb) -> f64 {
    match style {
        "monochrome" => 0.0,
        "neutral" => ACCENT_STRENGTH_NEUTRAL,
        "vibrant" => 1.5,
        "fruit-salad" => 1.4,
        "expressive" | "rainbow" => 1.25,
        "content" | "fidelity" => (chroma(seed) / 48.0).clamp(ACCENT_STRENGTH_NEUTRAL, 1.5),
        _ => 1.0,
    }
}

/// Build a scheme from a base16 set, deriving the Material roles.
///
/// The derivation keeps to the palette's own colors wherever a role has an
/// obvious counterpart, and mixes two of them where it does not, so a named
/// palette still looks like itself in every app.
pub fn from_base16(name: &str, dark: bool, base16: &[String; 16]) -> Scheme {
    let b = |n: usize| parse(&base16[n]).unwrap_or(Rgb::new(0, 0, 0));
    let (bg, fg) = (b(0x0), b(0x5));
    let container = |c: Rgb| mix(c, bg, 0.30);
    let on_container = |c: Rgb| mix(c, fg, 0.35);
    let black = Rgb::new(0, 0, 0);

    let accent = |c: Rgb| [c, bg, container(c), on_container(c), c, mix(c, bg, 0.75), bg, b(0x1)];
    let [primary, on_primary, primary_container, on_primary_container, ..] = accent(b(0xD));
    let [secondary, on_secondary, secondary_container, on_secondary_container, ..] = accent(b(0xC));
    let [tertiary, on_tertiary, tertiary_container, on_tertiary_container, ..] = accent(b(0xE));
    let [error, on_error, error_container, on_error_container, ..] = accent(b(0x8));

    let pairs: Vec<(&str, Rgb)> = vec![
        ("background", bg),
        ("on_background", fg),
        ("surface", bg),
        ("surface_dim", mix(bg, black, if dark { 0.80 } else { 0.92 })),
        ("surface_bright", b(0x2)),
        ("surface_container_lowest", mix(bg, black, if dark { 0.75 } else { 0.97 })),
        ("surface_container_low", mix(b(0x1), bg, 0.5)),
        ("surface_container", b(0x1)),
        ("surface_container_high", b(0x2)),
        ("surface_container_highest", mix(b(0x3), b(0x2), 0.4)),
        ("on_surface", fg),
        ("surface_variant", b(0x2)),
        ("on_surface_variant", b(0x4)),
        ("inverse_surface", fg),
        ("inverse_on_surface", bg),
        ("outline", b(0x3)),
        ("outline_variant", b(0x2)),
        ("shadow", black),
        ("scrim", black),
        ("surface_tint", primary),
        ("primary", primary),
        ("on_primary", on_primary),
        ("primary_container", primary_container),
        ("on_primary_container", on_primary_container),
        ("inverse_primary", mix(primary, bg, 0.6)),
        ("secondary", secondary),
        ("on_secondary", on_secondary),
        ("secondary_container", secondary_container),
        ("on_secondary_container", on_secondary_container),
        ("tertiary", tertiary),
        ("on_tertiary", on_tertiary),
        ("tertiary_container", tertiary_container),
        ("on_tertiary_container", on_tertiary_container),
        ("error", error),
        ("on_error", on_error),
        ("error_container", error_container),
        ("on_error_container", on_error_container),
        ("primary_fixed", primary),
        ("primary_fixed_dim", mix(primary, bg, 0.8)),
        ("on_primary_fixed", bg),
        ("on_primary_fixed_variant", b(0x1)),
        ("secondary_fixed", secondary),
        ("secondary_fixed_dim", mix(secondary, bg, 0.8)),
        ("on_secondary_fixed", bg),
        ("on_secondary_fixed_variant", b(0x1)),
        ("tertiary_fixed", tertiary),
        ("tertiary_fixed_dim", mix(tertiary, bg, 0.8)),
        ("on_tertiary_fixed", bg),
        ("on_tertiary_fixed_variant", b(0x1)),
        ("source_color", primary),
    ];
    Scheme {
        name: name.to_string(),
        dark,
        source: hex(primary),
        roles: pairs.into_iter().map(|(k, v)| (k.to_string(), hex(v))).collect(),
        base16: base16.iter().map(|c| hex(parse(c).unwrap_or(black))).collect(),
    }
}

// ---------------------------------------------------------------------------
// Color helpers
// ---------------------------------------------------------------------------

/// `#rrggbb`.
pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.red, c.green, c.blue)
}

/// Read `#rrggbb`, `rrggbb`, `#rgb` or `#aarrggbb` (the alpha is dropped).
pub fn parse(text: &str) -> Option<Rgb> {
    let h = text.trim().trim_start_matches('#');
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let h = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => h.to_string(),
        8 => h[2..].to_string(),
        _ => return None,
    };
    u32::from_str_radix(&h, 16).ok().map(Rgb::from_u32)
}

/// `a` weighted by `t` against `b`, in plain sRGB — `t = 1` is all `a`.
pub fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |x: u8, y: u8| (x as f64 * t + y as f64 * (1.0 - t)).round().clamp(0.0, 255.0) as u8;
    Rgb::new(m(a.red, b.red), m(a.green, b.green), m(a.blue, b.blue))
}

/// Relative luminance, 0 for black to 1 for white.
pub fn luminance(c: Rgb) -> f64 {
    let lin = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.red) + 0.7152 * lin(c.green) + 0.0722 * lin(c.blue)
}

/// How colorful a color is, in HCT chroma.
pub fn chroma(c: Rgb) -> f64 {
    Hct::new(c).get_chroma()
}

/// `c`'s hue and chroma at the tone of `like`, as far as the screen's colors
/// allow: a color as light or dark as another, in the same hue.
pub fn at_tone_of(c: Rgb, like: Rgb) -> Rgb {
    let h = Hct::new(c);
    Hct::from(h.get_hue(), h.get_chroma(), Hct::new(like).get_tone()).into()
}

/// `c` with its hue turned by `degrees`, its chroma and tone kept as far as
/// the screen's colors allow.
pub fn turn_hue(c: Rgb, degrees: f64) -> Rgb {
    if degrees == 0.0 {
        return c;
    }
    let h = Hct::new(c);
    Hct::from((h.get_hue() + degrees).rem_euclid(360.0), h.get_chroma(), h.get_tone()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gruvbox() -> [String; 16] {
        [
            "282828", "3c3836", "504945", "665c54", "bdae93", "d5c4a1", "ebdbb2", "fbf1c7",
            "fb4934", "fe8019", "fabd2f", "b8bb26", "8ec07c", "83a598", "d3869b", "d65d0e",
        ]
        .map(|s| format!("#{s}"))
    }

    #[test]
    fn a_seed_scheme_has_every_role_and_sixteen_bases() {
        let s = from_seed("t", Rgb::from_u32(0x88d0ec), "tonal-spot", true, 0.0);
        for r in ROLES {
            assert!(parse(s.role(r)).is_some(), "{r}");
        }
        assert_eq!(s.roles.len(), ROLES.len());
        assert_eq!(s.base16.len(), 16);
        assert_eq!(s.role("source_color"), "#88d0ec");
    }

    #[test]
    fn dark_and_light_put_text_and_surface_on_the_right_sides() {
        let seed = Rgb::from_u32(0x6750a4);
        let d = from_seed("d", seed, "tonal-spot", true, 0.0);
        let l = from_seed("l", seed, "tonal-spot", false, 0.0);
        let lum = |s: &Scheme, r: &str| luminance(parse(s.role(r)).unwrap());
        assert!(lum(&d, "surface") < 0.1 && lum(&d, "on_surface") > 0.6);
        assert!(lum(&l, "surface") > 0.7 && lum(&l, "on_surface") < 0.1);
        // base16's grays run the same way: base00 the background, base05 text.
        let b = |s: &Scheme, n| luminance(parse(s.base(n)).unwrap());
        assert!(b(&d, 0) < b(&d, 5));
        assert!(b(&l, 0) > b(&l, 5));
    }

    #[test]
    fn matches_matugen_for_the_same_seed() {
        // matugen 4.2: `matugen color hex 88d0ec --dry-run -j hex` (tonal
        // spot, dark). Its base16 set is not compared: matugen's keeps none
        // of base16's hue meanings, which is why this one is built here. Nor
        // are the surfaces, which are lifted off matugen's near-black (see
        // `Shade`).
        let s = from_seed("t", Rgb::from_u32(0x88d0ec), "tonal-spot", true, 0.0);
        for (role, want) in [
            ("primary", "#88d0ec"),
            ("on_surface", "#dee3e6"),
            ("secondary", "#b3cad5"),
            ("tertiary", "#c3c3eb"),
            ("outline", "#8a9296"),
        ] {
            assert_eq!(s.role(role), want, "{role}");
        }
    }

    /// WCAG's contrast ratio.
    fn ratio(a: &str, b: &str) -> f64 {
        let (x, y) = (luminance(parse(a).unwrap()), luminance(parse(b).unwrap()));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn light_mid_and_dark_surfaces_sit_where_they_should() {
        let seed = Rgb::from_u32(0xd04a9a);
        let mid = Shaping { mid: true, ..Default::default() };
        let l = from_seed("l", seed, "tonal-spot", false, 0.0);
        let d = from_seed("d", seed, "tonal-spot", true, 0.0);
        let m = from_seed_with("m", seed, "tonal-spot", false, 0.0, &mid);
        let tone = |s: &Scheme, r: &str| tone_of(s.role(r));
        let hct = |s: &Scheme, r: &str| Hct::new(parse(s.role(r)).unwrap());

        // Light: off-white, not white, and tinted.
        assert!((tone(&l, "background") - 90.0).abs() < 1.0, "{}", tone(&l, "background"));
        assert!(hct(&l, "background").get_chroma() > 2.0);
        // Dark: off black.
        assert!((tone(&d, "background") - 11.0).abs() < 1.0, "{}", tone(&d, "background"));
        // Mid: a muted color in the primary's hue, under light text.
        assert!(m.dark, "mid is a dark scheme as apps see it");
        assert!((tone(&m, "background") - 30.0).abs() < 1.0, "{}", tone(&m, "background"));
        let bg = hct(&m, "background");
        assert!(bg.get_chroma() >= 7.0 && bg.get_chroma() <= MID_MOST + 1.0, "{}", bg.get_chroma());
        assert!(hue_distance(bg.get_hue(), hct(&m, "primary").get_hue()) < 15.0);

        for s in [&l, &m, &d] {
            let bg = s.role("background");
            assert!(ratio(s.role("on_surface"), bg) >= 7.0, "{}: text", s.name);
            assert!(ratio(s.role("primary"), bg) >= 4.5, "{}: primary", s.name);
            // Containers are set apart from the background they sit on.
            assert!(ratio(s.role("primary_container"), bg) > 1.2, "{}: container", s.name);
            assert!(ratio(s.role("on_primary_container"), s.role("primary_container")) >= 4.5);
            // The surface ladder still steps up from the background.
            assert!(tone(s, "surface_container_highest") != tone(s, "surface_container_lowest"));
            // base16's background is the scheme's.
            assert!((tone_of(s.base(0)) - tone(s, "background")).abs() < 1.5, "{}", s.name);
        }
    }

    #[test]
    fn the_levels_move_the_background_and_text_still_reads() {
        let seed = Rgb::from_u32(0xd04a9a);
        let tone = |s: &Scheme| tone_of(s.role("background"));
        let chroma = |s: &Scheme| Hct::new(parse(s.role("background")).unwrap()).get_chroma();
        let build =
            |dark: bool, with: Shaping| from_seed_with("x", seed, "tonal-spot", dark, 0.0, &with);
        let mut all = Vec::new();
        for t in [LIGHT_TONES.0, LIGHT_TONES.1] {
            let s = build(false, Shaping { light_tone: t, ..Default::default() });
            assert!((tone(&s) - t).abs() < 1.0, "light {t}: {}", tone(&s));
            all.push(s);
        }
        for t in [DARK_TONES.0, DARK_TONES.1] {
            let s = build(true, Shaping { dark_tone: t, ..Default::default() });
            assert!((tone(&s) - t).abs() < 1.0, "dark {t}: {}", tone(&s));
            all.push(s);
        }
        // Muted all the way is gray; not at all is the most color.
        let gray = build(true, Shaping { mid: true, mid_muted: 1.0, ..Default::default() });
        let bold = build(true, Shaping { mid: true, mid_muted: 0.0, ..Default::default() });
        assert!(chroma(&gray) < 1.5 && chroma(&bold) > 20.0, "{} {}", chroma(&gray), chroma(&bold));
        all.extend([gray, bold]);
        // Out of range comes back into it.
        let wild = build(false, Shaping { light_tone: 300.0, ..Default::default() });
        assert!((tone(&wild) - LIGHT_TONES.1).abs() < 1.0);
        for s in &all {
            let bg = s.role("background");
            assert!(ratio(s.role("on_surface"), bg) >= 7.0, "text on {bg}");
            assert!(ratio(s.role("primary"), bg) >= 4.5, "primary on {bg}");
            assert!(ratio(s.base(3), s.base(0)) >= 2.5, "comments on {bg}");
        }
    }

    #[test]
    fn every_text_role_reads_on_its_background_at_every_setting() {
        // Text on a colored role, as apps pair them: a selection in a
        // terminal is on_secondary_container on secondary_container, in GTK
        // and Qt on_primary on primary. Every shade, level, contrast and
        // style, as reshading moves the backgrounds and not the text.
        let pairs = [
            ("primary", "on_primary"),
            ("secondary", "on_secondary"),
            ("tertiary", "on_tertiary"),
            ("error", "on_error"),
            ("primary_container", "on_primary_container"),
            ("secondary_container", "on_secondary_container"),
            ("tertiary_container", "on_tertiary_container"),
            ("error_container", "on_error_container"),
            ("surface", "on_surface"),
            ("surface_container_highest", "on_surface"),
            ("surface_variant", "on_surface_variant"),
            ("inverse_surface", "inverse_on_surface"),
        ];
        let shapings = [
            (false, Shaping { light_tone: LIGHT_TONES.0, ..Default::default() }),
            (false, Shaping { light_tone: LIGHT_TONES.1, ..Default::default() }),
            (true, Shaping { dark_tone: DARK_TONES.0, ..Default::default() }),
            (true, Shaping { dark_tone: DARK_TONES.1, ..Default::default() }),
            (true, Shaping { mid: true, mid_muted: 0.0, ..Default::default() }),
            (true, Shaping { mid: true, mid_muted: 1.0, ..Default::default() }),
        ];
        let mut bad = Vec::new();
        for seed in [0x48fcc9, 0xd04a9a, 0x2e7d32, 0xffd400, 0x1e3a8a, 0x808080] {
            for style in
                ["tonal-spot", "content", "vibrant", "expressive", "fidelity", "monochrome"]
            {
                for contrast in [-1.0, 0.0, 0.5, 1.0] {
                    for (dark, with) in &shapings {
                        let s =
                            from_seed_with("x", Rgb::from_u32(seed), style, *dark, contrast, with);
                        for (bg, fg) in pairs {
                            // Material's reduced contrast (-1) aims lower
                            // on purpose: no worse than it makes them.
                            let least = if contrast < 0.0 { 2.4 } else { 4.5 };
                            let r = ratio(s.role(fg), s.role(bg));
                            if r < least {
                                bad.push(format!(
                                    "{seed:06x} {style} c{contrast} mid={} dark={dark} {bg}/{fg}: {r:.2}",
                                    with.mid
                                ));
                            }
                        }
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} unreadable:\n{}", bad.len(), bad.join("\n"));
    }

    #[test]
    fn base16_accents_keep_their_hue_family() {
        let s = from_seed("t", Rgb::from_u32(0x2e7d32), "tonal-spot", true, 0.0);
        let hue = |n| Hct::new(parse(s.base(n)).unwrap()).get_hue();
        // base08 is red, base0B green, base0D blue: harmonizing moves a hue
        // by at most 15 degrees.
        let near = |h: f64, want: f64| {
            let d = (h - want).rem_euclid(360.0);
            d.min(360.0 - d) <= 16.0
        };
        assert!(near(hue(0x8), 25.0), "{}", hue(0x8));
        assert!(near(hue(0xB), 145.0), "{}", hue(0xB));
        assert!(near(hue(0xD), 265.0), "{}", hue(0xD));
    }

    #[test]
    fn base16_accents_follow_the_style() {
        let seed = Rgb::from_u32(0xa45400);
        let accent_chroma = |style: &str| {
            let s = from_seed("t", seed, style, true, 0.0);
            (0x9..=0xE).map(|n| chroma(parse(s.base(n)).unwrap())).sum::<f64>() / 6.0
        };
        let (mono, neutral, spot, vibrant) = (
            accent_chroma("monochrome"),
            accent_chroma("neutral"),
            accent_chroma("tonal-spot"),
            accent_chroma("vibrant"),
        );
        assert!(mono < 3.0, "{mono}");
        assert!(mono < neutral && neutral < spot && spot < vibrant, "{neutral} {spot} {vibrant}");
        // Red stays a red even in monochrome: it is the error color.
        let m = from_seed("t", seed, "monochrome", true, 0.0);
        assert!(chroma(parse(m.base(0x8)).unwrap()) > 15.0);
    }

    #[test]
    fn a_named_palette_keeps_its_own_colors() {
        let s = from_base16("Gruvbox", true, &gruvbox());
        assert_eq!(s.role("surface"), "#282828");
        assert_eq!(s.role("on_surface"), "#d5c4a1");
        assert_eq!(s.role("primary"), "#83a598");
        assert_eq!(s.role("error"), "#fb4934");
        assert_eq!(s.base(0xB), "#b8bb26");
        assert_eq!(s.roles.len(), ROLES.len());
    }

    #[test]
    fn named_lists_roles_then_bases() {
        let s = from_base16("Gruvbox", true, &gruvbox());
        let n = s.named();
        assert_eq!(n.len(), ROLES.len() + 16);
        assert_eq!(n[0].0, "background");
        assert_eq!(n.last().unwrap(), &("base0F".to_string(), "#d65d0e".to_string()));
    }

    #[test]
    fn a_cast_tints_the_surfaces_but_not_the_accents() {
        let seed = Rgb::from_u32(0xdd882d);
        let plain = from_seed("p", seed, "tonal-spot", true, 0.0);
        let teal = Cast { hue: 190.0, chroma: 6.0 };
        let cast = from_seed_with(
            "c",
            seed,
            "tonal-spot",
            true,
            0.0,
            &Shaping { cast: Some(teal), ..Default::default() },
        );
        assert_eq!(plain.role("primary"), cast.role("primary"));
        let hue = |s: &Scheme, r: &str| Hct::new(parse(s.role(r)).unwrap()).get_hue();
        assert!(hue(&plain, "surface_container") < 90.0);
        assert!((150.0..230.0).contains(&hue(&cast, "surface_container")));
        // A gray cast makes gray surfaces, not ones tinted by noise.
        let gray = Cast { hue: 300.0, chroma: 0.0 };
        let g = from_seed_with(
            "g",
            seed,
            "tonal-spot",
            true,
            0.0,
            &Shaping { cast: Some(gray), ..Default::default() },
        );
        // Truly gray: HCT gives even a pure gray a chroma near 1 at some tones.
        let c = parse(g.role("surface_container")).unwrap();
        assert!(c.red == c.green && c.green == c.blue, "{}", g.role("surface_container"));
    }

    #[test]
    fn tint_scales_the_surfaces_and_leaves_the_accents() {
        let seed = Rgb::from_u32(0xa45400);
        let at = |tint: f64| {
            from_seed_with(
                "t",
                seed,
                "tonal-spot",
                true,
                0.0,
                &Shaping { tint, ..Default::default() },
            )
        };
        let (plain, none, strong) = (at(1.0), at(0.0), at(3.0));
        assert_eq!(plain, from_seed("t", seed, "tonal-spot", true, 0.0));
        let c = |s: &Scheme, r: &str| chroma(parse(s.role(r)).unwrap());
        assert!(c(&none, "surface_container") < 1.5);
        assert!(c(&strong, "surface_container") > 2.0 * c(&plain, "surface_container"));
        assert!(c(&strong, "outline") > c(&plain, "outline"));
        assert_eq!(plain.role("primary"), strong.role("primary"));
        // The hue stays the style's when there is no cast.
        let hue = |s: &Scheme| Hct::new(parse(s.role("surface_container")).unwrap()).get_hue();
        assert!((hue(&strong) - hue(&plain)).abs() < 10.0);
        // Out of range is brought back into it.
        assert_eq!(at(f64::NAN), plain);
        assert_eq!(at(99.0), at(MAX_TINT));
    }

    #[test]
    fn wallpaper_accents_keep_to_the_wallpapers_hues() {
        let seed = Rgb::from_u32(0x2684e7);
        let blue = Hue { hue: 260.0, chroma: 34.0, share: 0.9 };
        let orange = Hue { hue: 50.0, chroma: 40.0, share: 0.1 };
        let with = |hues: Vec<Hue>| Shaping { hues, ..Default::default() };
        let s = from_seed_with("t", seed, "tonal-spot", true, 0.0, &with(vec![blue, orange]));
        let hue = |s: &Scheme, n| Hct::new(parse(s.base(n)).unwrap()).get_hue();
        let near = |h: f64, want: f64, by: f64| hue_distance(h, want) <= by;
        // No cyan or green in the picture, so none in the palette: those
        // slots come from its blue, leaning a little toward their own hue.
        assert!(near(hue(&s, 0xC), 260.0, 20.0), "{}", hue(&s, 0xC));
        assert!(near(hue(&s, 0xD), 260.0, 10.0), "{}", hue(&s, 0xD));
        // Orange and brown take the orange.
        assert!(near(hue(&s, 0x9), 50.0, 20.0), "{}", hue(&s, 0x9));
        // Red is near enough the orange to come from it.
        assert!(near(hue(&s, 0x8), 50.0, 20.0), "{}", hue(&s, 0x8));
        // Slots sharing a family differ.
        let accents: std::collections::BTreeSet<&str> = (8..16).map(|n| s.base(n)).collect();
        assert_eq!(accents.len(), 8, "{:?}", s.base16);

        // With only blue, red stays a red: it is the error color.
        let b = from_seed_with("t", seed, "tonal-spot", true, 0.0, &with(vec![blue]));
        assert!(near(hue(&b, 0x8), 25.0, 16.0), "{}", hue(&b, 0x8));
        assert!((9..16).all(|n| near(hue(&b, n), 260.0, 20.0)), "{:?}", b.base16);
        // Their tones stay usable as text on the background.
        for n in 9..16 {
            let t = Hct::new(parse(b.base(n)).unwrap()).get_tone();
            assert!((58.0..=92.0).contains(&t), "base{n:02X} tone {t}");
        }
        // The style still sets their strength; no hues keeps the classic set.
        let mono = from_seed_with("t", seed, "monochrome", true, 0.0, &with(vec![blue]));
        assert!(chroma(parse(mono.base(0xD)).unwrap()) < 3.0);
        let classic = from_seed_with("t", seed, "tonal-spot", true, 0.0, &with(vec![]));
        assert_eq!(classic, from_seed("t", seed, "tonal-spot", true, 0.0));
        // Primary is the seed's either way; secondary takes the picture's
        // next hue, and with only two hues tertiary stays the style's own.
        assert_eq!(classic.role("primary"), s.role("primary"));
        let role_hue = |s: &Scheme, r| Hct::new(parse(s.role(r)).unwrap()).get_hue();
        assert!(near(role_hue(&s, "secondary"), 50.0, 12.0), "{}", role_hue(&s, "secondary"));
        assert_eq!(classic.role("tertiary"), s.role("tertiary"));
    }

    #[test]
    fn only_the_three_main_hues_are_used() {
        let seed = Rgb::from_u32(0x2684e7);
        let hues = vec![
            Hue { hue: 260.0, chroma: 34.0, share: 0.45 },
            Hue { hue: 145.0, chroma: 30.0, share: 0.25 },
            Hue { hue: 50.0, chroma: 40.0, share: 0.15 },
            Hue { hue: 330.0, chroma: 50.0, share: 0.10 },
            Hue { hue: 195.0, chroma: 30.0, share: 0.05 },
        ];
        let s = from_seed_with(
            "t",
            seed,
            "tonal-spot",
            true,
            0.0,
            &Shaping { hues: hues.clone(), ..Default::default() },
        );
        let hue = |c: &str| Hct::new(parse(c).unwrap()).get_hue();
        let near = |h: f64, want: f64, by: f64| hue_distance(h, want) <= by;
        assert!(near(hue(s.role("secondary")), 145.0, 12.0), "{}", hue(s.role("secondary")));
        assert!(near(hue(s.role("tertiary")), 50.0, 12.0), "{}", hue(s.role("tertiary")));
        // Every accent but the error red comes from blue, green or orange:
        // the magenta and cyan in the picture are left out.
        for n in 9..16 {
            let h = hue(s.base(n));
            assert!(
                [260.0, 145.0, 50.0].iter().any(|&f| near(h, f, 16.0)),
                "base{n:02X} hue {h}: {:?}",
                s.base16
            );
        }
        // No red among the three, so base08 stays red for errors.
        assert!(near(hue(s.base(8)), 25.0, 16.0), "{}", hue(s.base(8)));

        // A seed with no family of its own is primary, and the two biggest
        // families follow it.
        let three = main_hues(Rgb::from_u32(0xff2a6d), &hues);
        assert_eq!(three.len(), 3);
        assert!((three[1].hue - 260.0).abs() < 1e-9 && (three[2].hue - 145.0).abs() < 1e-9);
        // The seed's own family is taken out of the running, not repeated.
        let three = main_hues(Rgb::from_u32(0x30a040), &hues);
        assert!((three[0].hue - 145.0).abs() < 1e-9, "{three:?}");
        assert!((three[1].hue - 260.0).abs() < 1e-9 && (three[2].hue - 50.0).abs() < 1e-9);
    }

    #[test]
    fn turning_the_hue_keeps_tone() {
        let c = Rgb::from_u32(0xdd882d);
        assert_eq!(turn_hue(c, 0.0), c);
        let (a, b) = (Hct::new(c), Hct::new(turn_hue(c, 25.0)));
        assert!((b.get_hue() - a.get_hue() - 25.0).abs() < 2.0);
        assert!((b.get_tone() - a.get_tone()).abs() < 1.0);
        assert!(
            (Hct::new(turn_hue(c, -90.0)).get_hue() - (a.get_hue() + 270.0) % 360.0).abs() < 2.0
        );
    }

    #[test]
    fn hex_reading() {
        assert_eq!(parse("#abc").map(hex), Some("#aabbcc".into()));
        assert_eq!(parse("ff112233").map(hex), Some("#112233".into()));
        assert_eq!(parse("#12345"), None);
        assert_eq!(parse("#gggggg"), None);
    }

    /// Plain blue is a background in terminal programs, and still a text
    /// color.
    #[test]
    fn a_terminals_blue_can_be_written_on() {
        let made = [true, false].into_iter().flat_map(|dark| {
            [0.0, 0.5, 1.0].map(|c| from_seed("t", parse("#3366cc").unwrap(), "content", dark, c))
        });
        let named = crate::colors::named::builtins().into_iter().map(|n| n.scheme());
        for s in made.chain(named) {
            let colors = s.terminal();
            assert_eq!(colors[12], s.base(0xD), "the bright one is the accent");
            let r = |a: &str, b: &str| ratio_of_tones(tone_of(a), tone_of(b));
            let (ground, text) = (s.role("surface"), s.role("on_surface"));
            let what = format!("{} dark {}: {} to {}", s.name, s.dark, colors[12], colors[4]);
            assert!(r(&colors[4], ground) >= 2.9, "{what} as text");
            // As good under text as it is as text, or as deep as it may go.
            let even = r(&colors[4], text) >= r(&colors[4], ground) * 0.95;
            assert!(even || r(&colors[4], ground) < 3.15, "{what} under text");
            assert!(r(&colors[4], text) >= 2.2, "{what} under text");
        }
    }

    /// Selected text keeps its color in some apps, so it must read there.
    #[test]
    fn text_reads_on_a_highlight() {
        let made =
            ["#88938e", "#d79921", "#3366cc", "#a03050", "#406040"].iter().flat_map(|seed| {
                STYLES.iter().flat_map(move |(style, _, _)| {
                    [true, false].into_iter().flat_map(move |dark| {
                        [-0.5, 0.0, 0.5, 1.0]
                            .map(|c| from_seed("t", parse(seed).unwrap(), style, dark, c))
                    })
                })
            });
        let named = crate::colors::named::builtins().into_iter().map(|n| n.scheme());
        for s in made.chain(named) {
            let ground = s.highlight();
            let r = |c: &str| ratio_of_tones(tone_of(c), tone_of(&ground));
            let what = format!("{} dark {}: {ground}", s.name, s.dark);
            assert!(r(s.role("surface")) >= 1.35, "{what} on the background");
            assert!(r(s.role("on_surface")) >= 4.5, "{what} under text");
            for n in 8..16 {
                // Some palettes' accents are faint on their own background.
                let there = ratio_of_tones(tone_of(s.base(n)), tone_of(s.role("surface")));
                let least = (there / 1.7).min(2.0);
                assert!(r(s.base(n)) >= least, "{what} under base {n} {}", s.base(n));
            }
        }
    }

    /// A word in an accent color must not look selected.
    #[test]
    fn a_selection_stands_apart_from_the_accents() {
        for seed in ["#88938e", "#d79921", "#3366cc", "#a03050", "#406040"] {
            for (style, _, _) in STYLES {
                for dark in [true, false] {
                    for contrast in [-0.5, 0.0, 0.5, 1.0] {
                        let s = from_seed("t", parse(seed).unwrap(), style, dark, contrast);
                        let (ground, text) = s.selection();
                        let what = format!("{seed} {style} dark {dark} {contrast}: {ground}");
                        let r = |a: &str| ratio_of_tones(tone_of(a), tone_of(&ground));
                        for n in std::iter::once(3).chain(8..16) {
                            assert!(r(s.base(n)) >= 1.3, "{what} on base {n} {}", s.base(n));
                        }
                        assert!(r(&s.terminal()[4]) >= 1.3, "{what} on plain blue");
                        assert!(r(s.role("surface")) >= 1.3, "{what} on the background");
                        assert!(r(&text) >= 4.5, "{what} under {text}");
                    }
                }
            }
        }
        for n in crate::colors::named::builtins() {
            let s = n.scheme();
            let ground = s.selection().0;
            let r = ratio_of_tones(tone_of(&s.terminal()[4]), tone_of(&ground));
            assert!(r >= 1.3, "{}: {ground} on plain blue {}", n.name, s.terminal()[4]);
        }
    }

    /// A palette whose text is soft has no room for a highlight that is far
    /// from both, and still must not get a black one.
    #[test]
    fn a_soft_palettes_highlight_stays_on_its_side() {
        let solarized = [
            "fdf6e3", "eee8d5", "93a1a1", "839496", "657b83", "586e75", "073642", "002b36",
            "dc322f", "cb4b16", "b58900", "859900", "2aa198", "268bd2", "6c71c4", "d33682",
        ];
        for dark in [false, true] {
            let mut base = solarized.map(|c| format!("#{c}"));
            if dark {
                base[..8].reverse();
            }
            let s = from_base16("Solarized", dark, &base);
            let ground = s.highlight();
            let (t, bg, text) =
                (tone_of(&ground), tone_of(s.role("surface")), tone_of(s.role("on_surface")));
            assert!((t > bg) == (text > bg), "dark {dark}: {ground}");
            assert!(ratio_of_tones(t, bg) >= 1.19, "dark {dark}: {ground} on the background");
            assert!(ratio_of_tones(t, text) >= 3.8, "dark {dark}: {ground} under text");
        }
    }
}
