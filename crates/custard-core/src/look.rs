//! Hyprland's own look: gaps, borders, rounding, opacity, shadow and blur.
//!
//! The app never edits the user's own `hl.config({...})`. Instead it writes a
//! second, managed `hl.config` call holding only the options the user changed
//! here. Hyprland merges repeated `hl.config` calls key by key, so everything
//! not overridden keeps coming from the user's config, and an override is
//! undone by simply leaving it out of the block.
//!
//! Current values are read from the running compositor rather than parsed out
//! of the file — the same approach the shader preview takes — and changes can
//! be pushed to it live with `hyprctl eval`, which is cheap enough (a few ms)
//! to follow a slider as it is dragged.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::block::Markers;
use crate::error::{Error, Result};
use crate::model::lua_quote;

/// The look block's markers.
pub const MARKERS: Markers = Markers {
    begin: "-- >>> HyprCustard look (managed by hyprcustard) >>>",
    end: "-- <<< HyprCustard look (managed by hyprcustard) <<<",
    name: "HyprCustard look",
};

/// Prefix of the line carrying the overrides as JSON.
pub const STATE_PREFIX: &str = "-- custard-look-v1 ";

/// What sort of value an option holds, which decides both its control and
/// how it is written as Lua.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// `true` / `false`.
    Bool,
    /// A whole number.
    Int,
    /// A real number.
    Float,
    /// One color.
    Color,
    /// One or more colors and an angle, as a border takes.
    Gradient,
    /// Four whole numbers: top, right, bottom, left.
    Sides,
    /// An x, y pair.
    Vec2,
    /// A line of text. Only rules use it, for an animation style.
    Text,
    /// One of a fixed list of names, held as text. Hyprland reports it as
    /// the name's index in the list.
    Choice,
    /// A file's path, held as text, or empty for none. `~/` is expanded
    /// when it is set: Hyprland takes the path as written.
    Path,
}

/// The sections of the Look page, in the order it shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// Gaps and borders.
    Borders,
    /// Rounding, opacity and dimming.
    Windows,
    /// Drop shadow.
    Shadow,
    /// Background blur.
    Blur,
    /// Windows wobbling and blurring as they move.
    Movement,
    /// The borders of windows in a group.
    Groups,
    /// The tab bar over a group.
    GroupBar,
    /// A colored glow around windows.
    Glow,
    /// The desktop behind everything, the splash, and the cursor.
    Desktop,
    /// Animations, as a whole.
    Motion,
    /// Behavior: layout and focus.
    Focus,
    /// Behavior: dwindle layout.
    Dwindle,
    /// Behavior: master layout.
    Master,
    /// Behavior: scrolling layout.
    Scrolling,
    /// Behavior: moving and resizing.
    Moving,
    /// Behavior: snapping floating windows.
    Snap,
    /// Behavior: window groups.
    GroupRules,
    /// Behavior: swallowing.
    Swallow,
    /// Behavior: keys and workspaces.
    Keys,
    /// Behavior: cursor.
    Warps,
    /// Behavior: touch gestures.
    Gestures,
    /// Behavior: screens and apps.
    Screens,
    /// Behavior: how the mouse moves the focus.
    MouseFocus,
    /// Input: the keyboard. Its layouts are on the page's own card.
    Keyboard,
    /// Input: mice, and pointers in general.
    Mouse,
    /// Input: touchpads, shown while one is connected.
    Touchpad,
    /// Input: touchscreens, shown while one is connected.
    Touchscreen,
    /// Input: drawing tablets, shown while one is connected.
    Tablet,
    /// Input: how the cursor is drawn, for when it misbehaves.
    CursorDrawing,
    /// Title bars (CustardBars): the bar itself.
    Bars,
    /// Title bars: the window's title on the bar.
    BarTitle,
    /// Title bars: how the buttons sit and act.
    BarButtons,
}

impl Group {
    /// Every group, in page order.
    pub const ALL: [Group; 32] = [
        Group::Borders,
        Group::Windows,
        Group::Shadow,
        Group::Glow,
        Group::Blur,
        Group::Movement,
        Group::Groups,
        Group::GroupBar,
        Group::Desktop,
        Group::Motion,
        Group::Focus,
        Group::MouseFocus,
        Group::Dwindle,
        Group::Master,
        Group::Scrolling,
        Group::Moving,
        Group::Snap,
        Group::GroupRules,
        Group::Swallow,
        Group::Keys,
        Group::Warps,
        Group::Gestures,
        Group::Screens,
        Group::Keyboard,
        Group::Mouse,
        Group::Touchpad,
        Group::Touchscreen,
        Group::Tablet,
        Group::CursorDrawing,
        Group::Bars,
        Group::BarTitle,
        Group::BarButtons,
    ];

    /// The heading the page shows.
    pub fn label(self) -> &'static str {
        match self {
            Group::Borders => "Gaps and borders",
            Group::Windows => "Windows",
            Group::Shadow => "Shadow",
            Group::Blur => "Blur",
            Group::Movement => "Wobble and motion blur",
            Group::Groups => "Window groups",
            Group::GroupBar => "Group tab bar",
            Group::Glow => "Glow",
            Group::Desktop => "Desktop and cursor",
            Group::Motion => "Animation",
            Group::Focus => "Layout and focus",
            Group::Dwindle => "Dwindle layout",
            Group::Master => "Master layout",
            Group::Scrolling => "Scrolling layout",
            Group::Moving => "Moving and resizing",
            Group::Snap => "Snapping floating windows",
            Group::GroupRules => "Window groups",
            Group::Swallow => "Swallowing",
            Group::Keys => "Keys and workspaces",
            Group::Warps => "Cursor",
            Group::Gestures => "Touch gestures",
            Group::Screens => "Screens and apps",
            Group::MouseFocus => "Mouse focus",
            Group::Keyboard => "Keyboard",
            Group::Mouse => "Mouse",
            Group::Touchpad => "Touchpad",
            Group::Touchscreen => "Touchscreen",
            Group::Tablet => "Drawing tablet",
            Group::CursorDrawing => "Cursor problems",
            Group::Bars => "The bar",
            Group::BarTitle => "Title",
            Group::BarButtons => "Button placement",
        }
    }

    /// The page it is on: `look`, what Hyprland draws, `behavior`, how
    /// windows act, `input`, keyboards, mice and the rest, or `titlebars`,
    /// the CustardBars plugin's.
    pub fn page(self) -> &'static str {
        match self {
            Group::Bars | Group::BarTitle | Group::BarButtons => "titlebars",
            Group::Keyboard
            | Group::Mouse
            | Group::Touchpad
            | Group::Touchscreen
            | Group::Tablet
            | Group::CursorDrawing => "input",
            Group::Focus
            | Group::Dwindle
            | Group::Master
            | Group::Scrolling
            | Group::Moving
            | Group::Snap
            | Group::GroupRules
            | Group::Swallow
            | Group::Keys
            | Group::Warps
            | Group::Gestures
            | Group::Screens
            | Group::MouseFocus => "behavior",
            _ => "look",
        }
    }
}

impl Group {
    /// The kind of device its settings are for, when they mean nothing
    /// without one: the page shows it only while one is connected. The
    /// names are [`crate::devices::Present`]'s.
    pub fn device(self) -> Option<&'static str> {
        match self {
            Group::Touchpad => Some("touchpad"),
            Group::Touchscreen => Some("touch"),
            Group::Tablet => Some("tablet"),
            _ => None,
        }
    }
}

/// One option the Look page can set.
#[derive(Debug, Clone, Copy)]
pub struct Opt {
    /// The dotted path `hl.config` and `hl.get_config` take.
    pub key: &'static str,
    /// The section it appears in.
    pub group: Group,
    /// What the row is called.
    pub label: &'static str,
    /// A line under the row, or empty.
    pub hint: &'static str,
    /// What kind of value it holds.
    pub kind: Kind,
    /// Slider range, for numbers and sides.
    pub min: f64,
    /// Slider range, for numbers and sides.
    pub max: f64,
    /// Slider step, for numbers.
    pub step: f64,
    /// Hyprland's own default, as JSON in the form [`parse`] takes. Shown when
    /// Hyprland is not running to ask.
    pub default: &'static str,
    /// For an option that, left unset, takes another's value — the unfocused
    /// shadow color is the focused one unless set — that other option's key.
    /// Empty otherwise.
    pub follows: &'static str,
    /// For [`Kind::Choice`], the names it takes, in Hyprland's order.
    pub choices: &'static [&'static str],
    /// Shown only while the option named first holds one of the values
    /// after it, as text: a blur variant's settings show only while that
    /// variant is chosen. Empty key: always shown.
    pub shown_when: (&'static str, &'static [&'static str]),
}

const fn opt(
    key: &'static str,
    group: Group,
    label: &'static str,
    kind: Kind,
    (min, max, step): (f64, f64, f64),
    default: &'static str,
    hint: &'static str,
) -> Opt {
    Opt {
        key,
        group,
        label,
        hint,
        kind,
        min,
        max,
        step,
        default,
        follows: "",
        choices: &[],
        shown_when: ("", &[]),
    }
}

/// `o`, a choice between `names`.
const fn choice(mut o: Opt, names: &'static [&'static str]) -> Opt {
    o.choices = names;
    o
}

/// `o`, shown only while the blur variant is one of `variants`.
const fn for_variants(mut o: Opt, variants: &'static [&'static str]) -> Opt {
    o.shown_when = ("decoration.blur.variant", variants);
    o
}

/// `o`, shown only while `layout` is the layout in use.
const fn for_layout(mut o: Opt, layout: &'static [&'static str]) -> Opt {
    o.shown_when = ("general.layout", layout);
    o
}

/// Hyprland's blur variants, in the order its numbers for them run.
pub const BLUR_VARIANTS: &[&str] = &[
    "kawase",
    "frost",
    "ripple",
    "drops",
    "water",
    "fluid_jar",
    "prism",
    "heat_shimmer",
    "acrylic",
    "aurora",
    "haze",
];

/// The variants whose shaders read the `glass` settings.
const GLASS: &[&str] = &["frost", "drops", "prism", "heat_shimmer", "aurora"];

/// `o`, shown only while `key` is one of `values`.
const fn when(mut o: Opt, key: &'static str, values: &'static [&'static str]) -> Opt {
    o.shown_when = (key, values);
    o
}

/// What `shown_when` holds for an option the page edits on a card of its
/// own rather than as a row: the keyboard's layouts.
pub const OWN_CARD: &str = "-";

/// `o`, set on its page's own card, not drawn as a row.
const fn on_own_card(mut o: Opt) -> Opt {
    o.shown_when = (OWN_CARD, &[]);
    o
}

/// `o`, taking `key`'s value while it is not set itself.
const fn following(mut o: Opt, key: &'static str) -> Opt {
    o.follows = key;
    o
}

const NONE: (f64, f64, f64) = (0.0, 0.0, 0.0);
const UNIT: (f64, f64, f64) = (0.0, 1.0, 0.01);

/// Every option the Look page offers, in the order it shows them.
pub static OPTIONS: &[Opt] = &[
    // --- gaps and borders ---
    opt(
        "general.gaps_in",
        Group::Borders,
        "Gaps between windows",
        Kind::Sides,
        (0.0, 50.0, 1.0),
        "[5,5,5,5]",
        "Half of the space between two windows, as each window keeps its own.",
    ),
    opt(
        "general.gaps_out",
        Group::Borders,
        "Gaps at screen edges",
        Kind::Sides,
        (0.0, 100.0, 1.0),
        "[20,20,20,20]",
        "",
    ),
    opt(
        "general.float_gaps",
        Group::Borders,
        "Floating windows' gaps at screen edges",
        Kind::Sides,
        (0.0, 100.0, 1.0),
        "[0,0,0,0]",
        "How close a floating window can be moved or snapped to the edge.",
    ),
    opt(
        "general.border_size",
        Group::Borders,
        "Border width",
        Kind::Int,
        (0.0, 20.0, 1.0),
        "1",
        "",
    ),
    opt(
        "general.col.active_border",
        Group::Borders,
        "Focused border",
        Kind::Gradient,
        NONE,
        r##"{"colors":["#ffffffff"],"angle":0}"##,
        "Up to ten colors, blended along the angle.",
    ),
    opt(
        "general.col.inactive_border",
        Group::Borders,
        "Other borders",
        Kind::Gradient,
        NONE,
        r##"{"colors":["#ff444444"],"angle":0}"##,
        "",
    ),
    opt(
        "decoration.border_part_of_window",
        Group::Borders,
        "Border is part of the window",
        Kind::Bool,
        NONE,
        "true",
        "Off, the border sits outside the window: rounding and opacity rules leave it alone.",
    ),
    // --- windows ---
    opt(
        "decoration.rounding",
        Group::Windows,
        "Corner rounding",
        Kind::Int,
        (0.0, 40.0, 1.0),
        "0",
        "",
    ),
    opt(
        "decoration.rounding_power",
        Group::Windows,
        "Corner shape",
        Kind::Float,
        (1.0, 10.0, 0.1),
        "2",
        "2 is a circle; higher values square the corner off into a squircle.",
    ),
    opt("decoration.active_opacity", Group::Windows, "Focused opacity", Kind::Float, UNIT, "1", ""),
    opt(
        "decoration.inactive_opacity",
        Group::Windows,
        "Unfocused opacity",
        Kind::Float,
        UNIT,
        "1",
        "",
    ),
    opt(
        "decoration.fullscreen_opacity",
        Group::Windows,
        "Fullscreen opacity",
        Kind::Float,
        UNIT,
        "1",
        "",
    ),
    opt(
        "decoration.dim_inactive",
        Group::Windows,
        "Dim unfocused windows",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt("decoration.dim_strength", Group::Windows, "Dim strength", Kind::Float, UNIT, "0.5", ""),
    opt(
        "decoration.dim_special",
        Group::Windows,
        "Dim behind a special workspace",
        Kind::Float,
        UNIT,
        "0.2",
        "How much the rest of the screen darkens while a special workspace is open.",
    ),
    opt(
        "decoration.dim_around",
        Group::Windows,
        "Dim-around strength",
        Kind::Float,
        UNIT,
        "0.4",
        "How much a dim-around rule darkens the screen behind its window.",
    ),
    opt(
        "decoration.dim_modal",
        Group::Windows,
        "Dim a window behind its dialog",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "layout.single_window_aspect_ratio",
        Group::Windows,
        "Shape of a window alone on a screen",
        Kind::Vec2,
        (0.0, 32.0, 1.0),
        "[0,0]",
        "Width to height, such as 16 by 9: a lone tiled window is kept to that shape and centered. 0 by 0 lets it fill the space.",
    ),
    opt(
        "layout.single_window_aspect_ratio_tolerance",
        Group::Windows,
        "Shape tolerance",
        Kind::Float,
        UNIT,
        "0.1",
        "How far the space may differ from that shape before the window is kept to it.",
    ),
    // --- shadow ---
    opt("decoration.shadow.enabled", Group::Shadow, "Shadows", Kind::Bool, NONE, "true", ""),
    opt("decoration.shadow.range", Group::Shadow, "Size", Kind::Int, (0.0, 100.0, 1.0), "4", ""),
    opt(
        "decoration.shadow.render_power",
        Group::Shadow,
        "Falloff",
        Kind::Int,
        (1.0, 4.0, 1.0),
        "3",
        "Higher is a harder edge.",
    ),
    opt(
        "decoration.shadow.color",
        Group::Shadow,
        "Color",
        Kind::Color,
        NONE,
        r##""#ee1a1a1a""##,
        "",
    ),
    opt(
        "decoration.shadow.offset",
        Group::Shadow,
        "Offset",
        Kind::Vec2,
        (-50.0, 50.0, 1.0),
        "[0,0]",
        "",
    ),
    following(
        opt(
            "decoration.shadow.color_inactive",
            Group::Shadow,
            "Unfocused color",
            Kind::Color,
            NONE,
            r##""#ee1a1a1a""##,
            "",
        ),
        "decoration.shadow.color",
    ),
    opt(
        "decoration.shadow.scale",
        Group::Shadow,
        "Scale",
        Kind::Float,
        UNIT,
        "1",
        "Below 1 the shadow is smaller than the window, so it shows only past the offset.",
    ),
    opt(
        "decoration.shadow.sharp",
        Group::Shadow,
        "Sharp edge",
        Kind::Bool,
        NONE,
        "false",
        "A hard-edged shadow with no falloff, like a solid offset copy of the window.",
    ),
    // --- glow ---
    opt(
        "decoration.glow.enabled",
        Group::Glow,
        "Glow",
        Kind::Bool,
        NONE,
        "false",
        "A soft colored light around windows, drawn like a shadow.",
    ),
    opt("decoration.glow.range", Group::Glow, "Size", Kind::Int, (0.0, 100.0, 1.0), "10", ""),
    opt(
        "decoration.glow.render_power",
        Group::Glow,
        "Falloff",
        Kind::Int,
        (1.0, 4.0, 1.0),
        "3",
        "Higher is a harder edge.",
    ),
    opt("decoration.glow.color", Group::Glow, "Color", Kind::Color, NONE, r##""#ee33ccff""##, ""),
    following(
        opt(
            "decoration.glow.color_inactive",
            Group::Glow,
            "Unfocused color",
            Kind::Color,
            NONE,
            r##""#ee33ccff""##,
            "",
        ),
        "decoration.glow.color",
    ),
    // --- blur ---
    opt(
        "decoration.blur.enabled",
        Group::Blur,
        "Blur",
        Kind::Bool,
        NONE,
        "true",
        "Behind transparent windows and any layer a rule asks it for.",
    ),
    opt("decoration.blur.size", Group::Blur, "Radius", Kind::Int, (1.0, 20.0, 1.0), "8", ""),
    opt(
        "decoration.blur.passes",
        Group::Blur,
        "Passes",
        Kind::Int,
        (1.0, 8.0, 1.0),
        "1",
        "Each pass blurs further and costs GPU time.",
    ),
    opt(
        "decoration.blur.noise",
        Group::Blur,
        "Noise",
        Kind::Float,
        (0.0, 1.0, 0.005),
        "0.0117",
        "",
    ),
    opt(
        "decoration.blur.contrast",
        Group::Blur,
        "Contrast",
        Kind::Float,
        (0.0, 2.0, 0.01),
        "0.8916",
        "",
    ),
    opt(
        "decoration.blur.brightness",
        Group::Blur,
        "Brightness",
        Kind::Float,
        (0.0, 2.0, 0.01),
        "1",
        "",
    ),
    opt(
        "decoration.blur.vibrancy",
        Group::Blur,
        "Vibrancy",
        Kind::Float,
        UNIT,
        "0.1696",
        "Saturates the brightest colors behind the blur.",
    ),
    opt(
        "decoration.blur.vibrancy_darkness",
        Group::Blur,
        "Vibrancy in darks",
        Kind::Float,
        UNIT,
        "0",
        "",
    ),
    opt(
        "decoration.blur.xray",
        Group::Blur,
        "X-ray",
        Kind::Bool,
        NONE,
        "false",
        "Floating windows blur only the wallpaper, not the windows under them.",
    ),
    opt(
        "decoration.blur.ignore_opacity",
        Group::Blur,
        "Ignore opacity",
        Kind::Bool,
        NONE,
        "true",
        "Blur at full strength however transparent the window is.",
    ),
    opt("decoration.blur.popups", Group::Blur, "Blur popups", Kind::Bool, NONE, "false", ""),
    opt(
        "decoration.blur.special",
        Group::Blur,
        "Blur behind special workspaces",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "decoration.blur.input_methods",
        Group::Blur,
        "Blur input method popups",
        Kind::Bool,
        NONE,
        "false",
        "The candidate windows of an input method, such as fcitx5's.",
    ),
    opt(
        "decoration.blur.new_optimizations",
        Group::Blur,
        "Optimized blur",
        Kind::Bool,
        NONE,
        "true",
        "Cheaper blur that skips redrawing what has not changed. Leave on unless it misbehaves.",
    ),
    opt(
        "decoration.blur.proportional",
        Group::Blur,
        "Follow window opacity",
        Kind::Bool,
        NONE,
        "false",
        "The more see-through a pixel, the less it blurs.",
    ),
    opt(
        "decoration.blur.popups_ignorealpha",
        Group::Blur,
        "Popups: skip below opacity",
        Kind::Float,
        UNIT,
        "0.2",
        "Parts of a popup more see-through than this are not blurred.",
    ),
    opt(
        "decoration.blur.input_methods_ignorealpha",
        Group::Blur,
        "Input method popups: skip below opacity",
        Kind::Float,
        UNIT,
        "0.2",
        "",
    ),
    // --- the blur variant, and each one's own settings ---
    choice(
        opt(
            "decoration.blur.variant",
            Group::Blur,
            "Variant",
            Kind::Choice,
            NONE,
            r#""kawase""#,
            "Effects laid over the blur. Kawase is the plain one. The animated ones (drops, \
             water, fluid jar, heat shimmer, aurora, ripple) keep the GPU busy, a lot for some.",
        ),
        BLUR_VARIANTS,
    ),
    for_variants(
        opt(
            "decoration.blur.glass.refraction",
            Group::Blur,
            "Glass: refraction",
            Kind::Float,
            (0.0, 20.0, 0.5),
            "20",
            "How far the pattern bends what is behind it, in pixels.",
        ),
        GLASS,
    ),
    for_variants(
        opt(
            "decoration.blur.glass.size",
            Group::Blur,
            "Glass: pattern size",
            Kind::Float,
            (4.0, 512.0, 1.0),
            "40",
            "",
        ),
        GLASS,
    ),
    for_variants(
        opt(
            "decoration.blur.glass.roughness",
            Group::Blur,
            "Glass: relief",
            Kind::Float,
            UNIT,
            "1",
            "",
        ),
        GLASS,
    ),
    for_variants(
        opt(
            "decoration.blur.acrylic.refraction",
            Group::Blur,
            "Acrylic: refraction",
            Kind::Float,
            (0.0, 48.0, 0.5),
            "24",
            "How far the curved edge bends what is behind it, in pixels.",
        ),
        &["acrylic"],
    ),
    for_variants(
        opt(
            "decoration.blur.acrylic.bulb",
            Group::Blur,
            "Acrylic: edge width",
            Kind::Float,
            (4.0, 256.0, 1.0),
            "48",
            "",
        ),
        &["acrylic"],
    ),
    for_variants(
        opt(
            "decoration.blur.acrylic.clarity",
            Group::Blur,
            "Acrylic: clarity",
            Kind::Float,
            UNIT,
            "0.82",
            "How much of the sharp background shows through.",
        ),
        &["acrylic"],
    ),
    for_variants(
        opt(
            "decoration.blur.acrylic.aberration",
            Group::Blur,
            "Acrylic: color fringing",
            Kind::Float,
            (0.0, 0.25, 0.005),
            "0.025",
            "",
        ),
        &["acrylic"],
    ),
    for_variants(
        opt(
            "decoration.blur.acrylic.tint",
            Group::Blur,
            "Acrylic: tint",
            Kind::Color,
            NONE,
            r##""#ff14eef5""##,
            "Its alpha is how much light the acrylic takes in.",
        ),
        &["acrylic"],
    ),
    for_variants(
        opt(
            "decoration.blur.aurora.color1",
            Group::Blur,
            "Aurora: first color",
            Kind::Color,
            NONE,
            r##""#ff29f0a0""##,
            "",
        ),
        &["aurora"],
    ),
    for_variants(
        opt(
            "decoration.blur.aurora.color2",
            Group::Blur,
            "Aurora: second color",
            Kind::Color,
            NONE,
            r##""#ff7a4dff""##,
            "",
        ),
        &["aurora"],
    ),
    for_variants(
        opt(
            "decoration.blur.aurora.intensity",
            Group::Blur,
            "Aurora: strength",
            Kind::Float,
            UNIT,
            "0.35",
            "",
        ),
        &["aurora"],
    ),
    for_variants(
        opt(
            "decoration.blur.aurora.speed",
            Group::Blur,
            "Aurora: speed",
            Kind::Float,
            (0.0, 10.0, 0.1),
            "1",
            "0 holds it still and costs nothing extra.",
        ),
        &["aurora"],
    ),
    for_variants(
        opt(
            "decoration.blur.drops.speed",
            Group::Blur,
            "Drops: speed",
            Kind::Float,
            (0.0, 10.0, 0.1),
            "3",
            "0 holds them still. Moving drops cost a lot of GPU time.",
        ),
        &["drops"],
    ),
    for_variants(
        opt(
            "decoration.blur.heat_shimmer.speed",
            Group::Blur,
            "Heat shimmer: speed",
            Kind::Float,
            (0.0, 10.0, 0.1),
            "1",
            "0 holds it still.",
        ),
        &["heat_shimmer"],
    ),
    for_variants(
        opt(
            "decoration.blur.haze.intensity",
            Group::Blur,
            "Haze: sheen",
            Kind::Float,
            UNIT,
            "0.35",
            "",
        ),
        &["haze"],
    ),
    for_variants(
        opt(
            "decoration.blur.haze.iridescence",
            Group::Blur,
            "Haze: color shift",
            Kind::Float,
            UNIT,
            "0.7",
            "",
        ),
        &["haze"],
    ),
    for_variants(
        opt(
            "decoration.blur.ripple.strength",
            Group::Blur,
            "Ripple: strength",
            Kind::Float,
            (0.0, 32.0, 0.5),
            "30",
            "Ripples spread from each click, bending what is behind by up to this many pixels.",
        ),
        &["ripple"],
    ),
    for_variants(
        opt(
            "decoration.blur.ripple.radius",
            Group::Blur,
            "Ripple: reach",
            Kind::Float,
            (1.0, 1000.0, 1.0),
            "400",
            "",
        ),
        &["ripple"],
    ),
    for_variants(
        opt(
            "decoration.blur.ripple.width",
            Group::Blur,
            "Ripple: wave width",
            Kind::Float,
            (1.0, 200.0, 1.0),
            "32",
            "",
        ),
        &["ripple"],
    ),
    for_variants(
        opt(
            "decoration.blur.ripple.duration",
            Group::Blur,
            "Ripple: duration (seconds)",
            Kind::Float,
            (0.05, 5.0, 0.05),
            "0.45",
            "",
        ),
        &["ripple"],
    ),
    for_variants(
        opt(
            "decoration.blur.water.strength",
            Group::Blur,
            "Water: strength",
            Kind::Float,
            (0.0, 32.0, 0.5),
            "32",
            "The pointer stirs the water; this is how far it bends what is behind.",
        ),
        &["water"],
    ),
    for_variants(
        opt(
            "decoration.blur.water.radius",
            Group::Blur,
            "Water: pointer size",
            Kind::Float,
            (1.0, 1000.0, 1.0),
            "20",
            "",
        ),
        &["water"],
    ),
    for_variants(
        opt(
            "decoration.blur.water.speed",
            Group::Blur,
            "Water: wave speed",
            Kind::Float,
            (0.0, 10.0, 0.01),
            "0.76",
            "",
        ),
        &["water"],
    ),
    for_variants(
        opt(
            "decoration.blur.water.damping",
            Group::Blur,
            "Water: damping",
            Kind::Float,
            UNIT,
            "0.95",
            "",
        ),
        &["water"],
    ),
    for_variants(
        opt(
            "decoration.blur.water.duration",
            Group::Blur,
            "Water: longest ripple (seconds)",
            Kind::Float,
            (0.5, 60.0, 0.5),
            "12",
            "",
        ),
        &["water"],
    ),
    for_variants(
        opt(
            "decoration.blur.fluid_jar.color",
            Group::Blur,
            "Fluid jar: color",
            Kind::Color,
            NONE,
            r##""#ffcc3399""##,
            "",
        ),
        &["fluid_jar"],
    ),
    for_variants(
        opt(
            "decoration.blur.fluid_jar.fill_amount",
            Group::Blur,
            "Fluid jar: how full",
            Kind::Float,
            UNIT,
            "0.5",
            "",
        ),
        &["fluid_jar"],
    ),
    for_variants(
        opt(
            "decoration.blur.fluid_jar.speed",
            Group::Blur,
            "Fluid jar: speed",
            Kind::Float,
            (0.0, 10.0, 0.1),
            "3.7",
            "",
        ),
        &["fluid_jar"],
    ),
    for_variants(
        opt(
            "decoration.blur.fluid_jar.mass",
            Group::Blur,
            "Fluid jar: weight",
            Kind::Float,
            (0.1, 10.0, 0.1),
            "1.4",
            "How slowly the fluid answers a window moving.",
        ),
        &["fluid_jar"],
    ),
    for_variants(
        opt(
            "decoration.blur.fluid_jar.turbulence",
            Group::Blur,
            "Fluid jar: turbulence",
            Kind::Float,
            (0.0, 5.0, 0.1),
            "1.2",
            "",
        ),
        &["fluid_jar"],
    ),
    for_variants(
        opt(
            "decoration.blur.fluid_jar.distortion",
            Group::Blur,
            "Fluid jar: distortion",
            Kind::Float,
            (0.0, 10.0, 0.1),
            "8",
            "",
        ),
        &["fluid_jar"],
    ),
    for_variants(
        opt(
            "decoration.blur.fluid_jar.precision",
            Group::Blur,
            "Fluid jar: precision",
            Kind::Float,
            (0.5, 8.0, 0.5),
            "2",
            "2 is a good balance; 4 and up cost a lot of GPU time.",
        ),
        &["fluid_jar"],
    ),
    // --- wobble and motion blur ---
    opt(
        "decoration.wobble.enabled",
        Group::Movement,
        "Wobble",
        Kind::Bool,
        NONE,
        "false",
        "Windows bend like jelly as they move and resize.",
    ),
    opt(
        "decoration.wobble.intensity",
        Group::Movement,
        "Wobble strength",
        Kind::Float,
        (0.0, 2.0, 0.01),
        "0.2",
        "",
    ),
    opt(
        "decoration.wobble.stiffness",
        Group::Movement,
        "Stiffness",
        Kind::Float,
        (1.0, 1000.0, 1.0),
        "200",
        "Stiffer springs wobble faster and settle sooner.",
    ),
    opt(
        "decoration.wobble.damping",
        Group::Movement,
        "Damping",
        Kind::Float,
        (0.0, 100.0, 0.5),
        "12",
        "How quickly the wobbling dies down.",
    ),
    opt(
        "decoration.wobble.mass",
        Group::Movement,
        "Weight",
        Kind::Float,
        (0.1, 20.0, 0.1),
        "1",
        "Heavier windows swing wider and slower.",
    ),
    opt(
        "decoration.wobble.mesh",
        Group::Movement,
        "Smoothness",
        Kind::Int,
        (2.0, 32.0, 1.0),
        "12",
        "Points along each edge that bend. More is smoother and costs more.",
    ),
    opt(
        "decoration.wobble.value_epsilon",
        Group::Movement,
        "Settle: distance",
        Kind::Float,
        (0.0, 10.0, 0.05),
        "0.25",
        "Below this movement, in pixels, a window counts as still. Rarely worth changing.",
    ),
    opt(
        "decoration.wobble.velocity_epsilon",
        Group::Movement,
        "Settle: speed",
        Kind::Float,
        (0.0, 50.0, 0.5),
        "2",
        "Below this speed a window counts as still. Rarely worth changing.",
    ),
    opt(
        "decoration.motion_blur.enabled",
        Group::Movement,
        "Motion blur",
        Kind::Bool,
        NONE,
        "false",
        "Moving and resizing windows smear in the direction they travel.",
    ),
    opt(
        "decoration.motion_blur.samples",
        Group::Movement,
        "Motion blur samples",
        Kind::Int,
        (1.0, 64.0, 1.0),
        "7",
        "More is smoother and costs more GPU time.",
    ),
    // --- window groups ---
    opt(
        "group.col.border_active",
        Group::Groups,
        "Focused group",
        Kind::Gradient,
        NONE,
        r##"{"colors":["#66ffff00"],"angle":0}"##,
        "Windows in a group take these borders in place of the usual ones. A locked group takes no new windows.",
    ),
    opt(
        "group.col.border_inactive",
        Group::Groups,
        "Other groups",
        Kind::Gradient,
        NONE,
        r##"{"colors":["#66777700"],"angle":0}"##,
        "",
    ),
    opt(
        "group.col.border_locked_active",
        Group::Groups,
        "Focused, locked",
        Kind::Gradient,
        NONE,
        r##"{"colors":["#66775500"],"angle":0}"##,
        "",
    ),
    opt(
        "group.col.border_locked_inactive",
        Group::Groups,
        "Others, locked",
        Kind::Gradient,
        NONE,
        r##"{"colors":["#66ff5500"],"angle":0}"##,
        "",
    ),
    opt(
        "general.col.nogroup_border_active",
        Group::Groups,
        "Focused, no group",
        Kind::Gradient,
        NONE,
        r##"{"colors":["#ffff00ff"],"angle":0}"##,
        "A window set never to join a group, while it is focused or not.",
    ),
    opt(
        "general.col.nogroup_border",
        Group::Groups,
        "Others, no group",
        Kind::Gradient,
        NONE,
        r##"{"colors":["#ffffaaff"],"angle":0}"##,
        "",
    ),
    // --- group tab bar ---
    opt(
        "group.groupbar.enabled",
        Group::GroupBar,
        "Tab bar",
        Kind::Bool,
        NONE,
        "true",
        "A bar over each group, with a tab for every window in it.",
    ),
    opt(
            "group.groupbar.disable_when_only",
            Group::GroupBar,
            "Hide it for a group of one",
            Kind::Bool,
            NONE,
            "false",
            "",
        ),
    opt(
            "group.groupbar.stacked",
            Group::GroupBar,
            "Stack the tabs",
            Kind::Bool,
            NONE,
            "false",
            "One above another rather than side by side.",
        ),
    opt(
            "group.groupbar.height",
            Group::GroupBar,
            "Height",
            Kind::Int,
            (1.0, 64.0, 1.0),
            "14",
            "",
        ),
    opt(
            "group.groupbar.render_titles",
            Group::GroupBar,
            "Window titles",
            Kind::Bool,
            NONE,
            "true",
            "",
        ),
    following(opt(
                "group.groupbar.font_family",
                Group::GroupBar,
                "Font",
                Kind::Text,
                NONE,
                r#""Sans""#,
                "Unset, the one Hyprland uses for all its text.",
            ), "misc.font_family"),
    opt(
            "group.groupbar.font_size",
            Group::GroupBar,
            "Font size",
            Kind::Int,
            (2.0, 64.0, 1.0),
            "8",
            "",
        ),
    opt(
            "group.groupbar.font_weight_active",
            Group::GroupBar,
            "Focused weight",
            Kind::Text,
            NONE,
            r#""400""#,
            "100 to 1000, or a name: light, normal, medium, semibold, bold, heavy.",
        ),
    opt(
            "group.groupbar.font_weight_inactive",
            Group::GroupBar,
            "Other weight",
            Kind::Text,
            NONE,
            r#""400""#,
            "",
        ),
    opt(
            "group.groupbar.text_color",
            Group::GroupBar,
            "Title color",
            Kind::Color,
            NONE,
            r##""#ffffffff""##,
            "",
        ),
    following(opt(
                "group.groupbar.text_color_inactive",
                Group::GroupBar,
                "Other titles",
                Kind::Color,
                NONE,
                r##""#ffffffff""##,
                "",
            ), "group.groupbar.text_color"),
    following(opt(
                "group.groupbar.text_color_locked_active",
                Group::GroupBar,
                "Locked title",
                Kind::Color,
                NONE,
                r##""#ffffffff""##,
                "",
            ), "group.groupbar.text_color"),
    following(opt(
                "group.groupbar.text_color_locked_inactive",
                Group::GroupBar,
                "Locked others",
                Kind::Color,
                NONE,
                r##""#ffffffff""##,
                "",
            ), "group.groupbar.text_color_inactive"),
    opt(
            "group.groupbar.text_offset",
            Group::GroupBar,
            "Title offset",
            Kind::Int,
            (-20.0, 20.0, 1.0),
            "0",
            "Moves the titles up or down.",
        ),
    opt(
            "group.groupbar.text_padding",
            Group::GroupBar,
            "Title padding",
            Kind::Int,
            (0.0, 22.0, 1.0),
            "0",
            "Space either side of a title.",
        ),
    opt(
            "group.groupbar.col.active",
            Group::GroupBar,
            "Focused tab",
            Kind::Gradient,
            NONE,
            r##"{"colors":["#66ffff00"],"angle":0}"##,
            "The thin indicator under a tab, and its fill when filled tabs are on.",
        ),
    opt(
            "group.groupbar.col.inactive",
            Group::GroupBar,
            "Other tabs",
            Kind::Gradient,
            NONE,
            r##"{"colors":["#66777700"],"angle":0}"##,
            "",
        ),
    opt(
            "group.groupbar.col.locked_active",
            Group::GroupBar,
            "Focused, locked",
            Kind::Gradient,
            NONE,
            r##"{"colors":["#66ff5500"],"angle":0}"##,
            "",
        ),
    opt(
            "group.groupbar.col.locked_inactive",
            Group::GroupBar,
            "Others, locked",
            Kind::Gradient,
            NONE,
            r##"{"colors":["#66775500"],"angle":0}"##,
            "",
        ),
    opt(
            "group.groupbar.indicator_height",
            Group::GroupBar,
            "Indicator height",
            Kind::Int,
            (0.0, 64.0, 1.0),
            "3",
            "",
        ),
    opt(
            "group.groupbar.indicator_gap",
            Group::GroupBar,
            "Gap above the indicator",
            Kind::Int,
            (0.0, 64.0, 1.0),
            "0",
            "",
        ),
    opt(
            "group.groupbar.rounding",
            Group::GroupBar,
            "Indicator rounding",
            Kind::Int,
            (0.0, 40.0, 1.0),
            "1",
            "",
        ),
    opt(
            "group.groupbar.rounding_power",
            Group::GroupBar,
            "Indicator corner shape",
            Kind::Float,
            (1.0, 10.0, 0.1),
            "2",
            "2 is a circle; higher is squarer.",
        ),
    opt(
            "group.groupbar.round_only_edges",
            Group::GroupBar,
            "Round only the outer ends",
            Kind::Bool,
            NONE,
            "true",
            "",
        ),
    opt(
            "group.groupbar.gradients",
            Group::GroupBar,
            "Filled tabs",
            Kind::Bool,
            NONE,
            "false",
            "Each tab filled with its color, not just underlined.",
        ),
    opt(
            "group.groupbar.gradient_rounding",
            Group::GroupBar,
            "Filled tab rounding",
            Kind::Int,
            (0.0, 40.0, 1.0),
            "2",
            "",
        ),
    opt(
            "group.groupbar.gradient_rounding_power",
            Group::GroupBar,
            "Filled tab corner shape",
            Kind::Float,
            (1.0, 10.0, 0.1),
            "2",
            "",
        ),
    opt(
            "group.groupbar.gradient_round_only_edges",
            Group::GroupBar,
            "Round only the outer filled tabs' ends",
            Kind::Bool,
            NONE,
            "true",
            "",
        ),
    opt(
            "group.groupbar.gaps_in",
            Group::GroupBar,
            "Gap between tabs",
            Kind::Int,
            (0.0, 20.0, 1.0),
            "2",
            "",
        ),
    opt(
            "group.groupbar.gaps_out",
            Group::GroupBar,
            "Gap to the window",
            Kind::Int,
            (0.0, 20.0, 1.0),
            "2",
            "",
        ),
    opt(
            "group.groupbar.keep_upper_gap",
            Group::GroupBar,
            "Keep the gap above the tabs",
            Kind::Bool,
            NONE,
            "true",
            "",
        ),
    opt(
            "group.groupbar.blur",
            Group::GroupBar,
            "Blur behind it",
            Kind::Bool,
            NONE,
            "false",
            "",
        ),
    // --- desktop and cursor ---
    opt(
        "general.gaps_workspaces",
        Group::Desktop,
        "Gap between workspaces",
        Kind::Int,
        (0.0, 200.0, 1.0),
        "0",
        "Space between workspaces while one slides in for another.",
    ),
    opt(
        "misc.background_color",
        Group::Desktop,
        "Background color",
        Kind::Color,
        NONE,
        r##""#ff111111""##,
        "Behind the wallpaper — what shows when there is none.",
    ),
    opt(
        "misc.font_family",
        Group::Desktop,
        "Font",
        Kind::Text,
        NONE,
        r#""Sans""#,
        "Hyprland's own text: group bars, the splash and its notices. The Themes page's \
         Fonts card can keep it to the desktop's interface font.",
    ),
    opt(
        "misc.disable_hyprland_logo",
        Group::Desktop,
        "Hide the Hyprland logo",
        Kind::Bool,
        NONE,
        "false",
        "The default wallpaper's logo, when no wallpaper tool is running.",
    ),
    opt(
        "misc.disable_splash_rendering",
        Group::Desktop,
        "Hide the splash text",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "misc.col.splash",
        Group::Desktop,
        "Splash text color",
        Kind::Color,
        NONE,
        r##""#55ffffff""##,
        "",
    ),
    following(opt(
            "misc.splash_font_family",
            Group::Desktop,
            "Splash text font",
            Kind::Text,
            NONE,
            r#""Sans""#,
            "Unset, Hyprland's font above.",
        ), "misc.font_family"),
    opt(
        "misc.force_default_wallpaper",
        Group::Desktop,
        "Default wallpaper",
        Kind::Int,
        (-1.0, 2.0, 1.0),
        "-1",
        "With no wallpaper program: -1 picks one at random, 0 or 1 the plain ones, 2 the anime one.",
    ),
    opt(
        "misc.session_lock_xray",
        Group::Desktop,
        "Draw the desktop under the lock screen",
        Kind::Bool,
        NONE,
        "false",
        "For a see-through lock screen; costs a little while locked.",
    ),
    opt(
        "misc.session_lock_blur",
        Group::Desktop,
        "Blur under the lock screen",
        Kind::Bool,
        NONE,
        "false",
        "Needs the desktop drawn under it, above.",
    ),
    opt(
        "cursor.inactive_timeout",
        Group::Desktop,
        "Hide an idle cursor after",
        Kind::Float,
        (0.0, 30.0, 0.5),
        "0",
        "Seconds without moving; 0 never hides it.",
    ),
    opt(
        "cursor.hide_on_key_press",
        Group::Desktop,
        "Hide the cursor while typing",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "cursor.hotspot_padding",
        Group::Desktop,
        "Cursor padding at screen edges",
        Kind::Int,
        (0.0, 20.0, 1.0),
        "0",
        "How close to an edge the cursor's tip can go.",
    ),
    opt(
        "cursor.zoom_factor",
        Group::Desktop,
        "Zoom",
        Kind::Float,
        (1.0, 10.0, 0.1),
        "1",
        "Magnifies the screen around the cursor; 1 is no zoom.",
    ),
    opt(
        "cursor.zoom_rigid",
        Group::Desktop,
        "Zoom follows the cursor rigidly",
        Kind::Bool,
        NONE,
        "false",
        "Rather than loosely.",
    ),
    opt(
        "cursor.zoom_detached_camera",
        Group::Desktop,
        "Zoom only pans at the edges",
        Kind::Bool,
        NONE,
        "true",
        "The zoomed view stays put until the cursor nears its edge.",
    ),
    opt(
        "cursor.zoom_disable_aa",
        Group::Desktop,
        "Sharp pixels when zoomed",
        Kind::Bool,
        NONE,
        "false",
        "No smoothing, for reading pixels.",
    ),
    opt(
        "decoration.screen_shader",
        Group::Desktop,
        "Screen shader",
        Kind::Path,
        NONE,
        r#""""#,
        "A GLSL fragment shader drawn over the whole screen, after everything else. Empty for \
         none. Shaders for single windows are on the HyprWindowShade pages.",
    ),
    // --- animation ---
    opt(
        "animations.enabled",
        Group::Motion,
        "Animations",
        Kind::Bool,
        NONE,
        "true",
        "Every animation at once. Curves and speeds come later.",
    ),
    opt(
        "misc.animate_manual_resizes",
        Group::Motion,
        "Animate resizing by hand",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "misc.animate_mouse_windowdragging",
        Group::Motion,
        "Animate dragging windows",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "animations.workspace_wraparound",
        Group::Motion,
        "Wrap around between the last and first workspace",
        Kind::Bool,
        NONE,
        "false",
        "Going from the last workspace to the first slides onward, as if they were next to \
         each other, rather than back across all of them.",
    ),
    // --- behavior: layout and focus ---
    choice(opt(
            "general.layout",
            Group::Focus,
            "Layout",
            Kind::Choice,
            NONE,
            r#""dwindle""#,
            "How tiled windows are arranged. Each has its settings below while it is the one in use.",
        ), &["dwindle", "master", "scrolling", "monocle"]),
    opt(
        "misc.focus_on_activate",
        Group::Focus,
        "Focus a window that asks for it",
        Kind::Bool,
        NONE,
        "false",
        "An app asking to be focused, such as a browser opening a link, is given it.",
    ),
    opt(
        "misc.mouse_move_focuses_monitor",
        Group::Focus,
        "Moving the mouse focuses a monitor",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "general.no_focus_fallback",
        Group::Focus,
        "No focus past the last window",
        Kind::Bool,
        NONE,
        "false",
        "Moving focus in a direction with no window there does nothing, rather than going to the next one.",
    ),
    choice(opt(
            "misc.on_focus_under_fullscreen",
            Group::Focus,
            "Under fullscreen",
            Kind::Choice,
            NONE,
            r#""exit_fullscreen""#,
            "A window asking for focus while another is fullscreen. Ignore: it stays under. Take over: it takes the fullscreen. Exit fullscreen: the fullscreen one leaves it.",
        ), &["ignore", "take_over", "exit_fullscreen"]),
    choice(opt(
            "misc.exit_window_retains_fullscreen",
            Group::Focus,
            "Fullscreen stays",
            Kind::Choice,
            NONE,
            r#""disable""#,
            "Closing a fullscreen window makes the next one fullscreen: always, or only in or out of groups.",
        ), &["disable", "enable", "only_when_grouped", "only_when_nongrouped"]),
    opt(
        "general.modal_parent_blocking",
        Group::Focus,
        "A dialog blocks its window",
        Kind::Bool,
        NONE,
        "true",
        "The window behind a dialog takes no input until the dialog closes.",
    ),
    opt(
        "misc.close_special_on_empty",
        Group::Focus,
        "Close the special workspace when it empties",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "misc.initial_workspace_tracking",
        Group::Focus,
        "Open apps where they were started",
        Kind::Int,
        (0.0, 2.0, 1.0),
        "1",
        "0: wherever the focus is when they appear. 1: on the workspace they were started from, for the first window. 2: for every window.",
    ),
    opt(
        "misc.initial_workspace_token_timeout",
        Group::Focus,
        "For up to",
        Kind::Int,
        (1.0, 120.0, 1.0),
        "10",
        "Seconds an app has to open its window on that workspace.",
    ),
    // --- behavior: dwindle ---
    for_layout(choice(opt(
                "dwindle.force_split",
                Group::Dwindle,
                "Split to",
                Kind::Choice,
                NONE,
                r#""follow_mouse""#,
                "Where a new window goes: by where the mouse is, or always left or right.",
            ), &["follow_mouse", "left", "right"]), &["dwindle"]),
    for_layout(opt(
            "dwindle.preserve_split",
            Group::Dwindle,
            "Keep a split's direction",
            Kind::Bool,
            NONE,
            "false",
            "Rather than letting it change as the space changes shape.",
        ), &["dwindle"]),
    for_layout(opt(
            "dwindle.smart_split",
            Group::Dwindle,
            "Split by where the cursor is",
            Kind::Bool,
            NONE,
            "false",
            "The new window goes on the side of the window the cursor is nearest.",
        ), &["dwindle"]),
    for_layout(opt(
            "dwindle.smart_resizing",
            Group::Dwindle,
            "Resize by where the cursor is",
            Kind::Bool,
            NONE,
            "true",
            "",
        ), &["dwindle"]),
    for_layout(opt(
            "dwindle.permanent_direction_override",
            Group::Dwindle,
            "Keep a preselected direction",
            Kind::Bool,
            NONE,
            "false",
            "",
        ), &["dwindle"]),
    for_layout(opt(
            "dwindle.use_active_for_splits",
            Group::Dwindle,
            "Split the focused window",
            Kind::Bool,
            NONE,
            "true",
            "Rather than the one under the cursor.",
        ), &["dwindle"]),
    for_layout(opt(
            "dwindle.default_split_ratio",
            Group::Dwindle,
            "Split ratio",
            Kind::Float,
            (0.1, 1.9, 0.05),
            "1",
            "1 is an even split.",
        ), &["dwindle"]),
    for_layout(choice(opt(
                "dwindle.split_bias",
                Group::Dwindle,
                "Ratio goes to",
                Kind::Choice,
                NONE,
                r#""directional""#,
                "Directional: by the split's direction. Current: the focused window.",
            ), &["directional", "current"]), &["dwindle"]),
    for_layout(opt(
            "dwindle.split_width_multiplier",
            Group::Dwindle,
            "Width bias for splitting",
            Kind::Float,
            (0.1, 3.0, 0.05),
            "1",
            "Above 1, wide spaces split side by side sooner.",
        ), &["dwindle"]),
    for_layout(opt(
            "dwindle.special_scale_factor",
            Group::Dwindle,
            "Special workspace window scale",
            Kind::Float,
            UNIT,
            "1",
            "",
        ), &["dwindle"]),
    for_layout(opt(
            "dwindle.precise_mouse_move",
            Group::Dwindle,
            "Drop dragged windows where the cursor is",
            Kind::Bool,
            NONE,
            "false",
            "",
        ), &["dwindle"]),
    // --- behavior: master ---
    for_layout(opt(
            "master.mfact",
            Group::Master,
            "Master size",
            Kind::Float,
            UNIT,
            "0.55",
            "The master area's share of the screen.",
        ), &["master"]),
    for_layout(choice(opt(
                "master.orientation",
                Group::Master,
                "Master side",
                Kind::Choice,
                NONE,
                r#""left""#,
                "Where the master area is.",
            ), &["left", "right", "top", "bottom", "center"]), &["master"]),
    for_layout(choice(opt(
                "master.new_status",
                Group::Master,
                "New window is",
                Kind::Choice,
                NONE,
                r#""slave""#,
                "The master, one of the stack (Slave), or whatever the focused window is (Inherit).",
            ), &["master", "slave", "inherit"]), &["master"]),
    for_layout(opt(
            "master.new_on_top",
            Group::Master,
            "New windows go on top of the stack",
            Kind::Bool,
            NONE,
            "false",
            "",
        ), &["master"]),
    for_layout(choice(opt(
                "master.new_on_active",
                Group::Master,
                "New window goes",
                Kind::Choice,
                NONE,
                r#""none""#,
                "Before or after the focused window; None follows the switch above.",
            ), &["none", "before", "after"]), &["master"]),
    for_layout(opt(
            "master.allow_small_split",
            Group::Master,
            "More masters split side by side",
            Kind::Bool,
            NONE,
            "false",
            "",
        ), &["master"]),
    for_layout(opt(
            "master.slave_count_for_center_master",
            Group::Master,
            "Center the master from",
            Kind::Int,
            (0.0, 10.0, 1.0),
            "2",
            "Windows in the stack, with the master in the center.",
        ), &["master"]),
    for_layout(choice(opt(
                "master.center_master_fallback",
                Group::Master,
                "Until then",
                Kind::Choice,
                NONE,
                r#""left""#,
                "Where the master goes with fewer windows than that.",
            ), &["left", "right", "top", "bottom"]), &["master"]),
    for_layout(opt(
            "master.center_ignores_reserved",
            Group::Master,
            "Center it on the whole screen",
            Kind::Bool,
            NONE,
            "false",
            "Ignoring the space bars take up.",
        ), &["master"]),
    for_layout(opt(
            "master.smart_resizing",
            Group::Master,
            "Resize by where the cursor is",
            Kind::Bool,
            NONE,
            "true",
            "",
        ), &["master"]),
    for_layout(opt(
            "master.drop_at_cursor",
            Group::Master,
            "Drop dragged windows where the cursor is",
            Kind::Bool,
            NONE,
            "true",
            "",
        ), &["master"]),
    for_layout(opt(
            "master.always_keep_position",
            Group::Master,
            "Keep the master in place when alone",
            Kind::Bool,
            NONE,
            "false",
            "",
        ), &["master"]),
    for_layout(opt(
            "master.focus_master_on_close",
            Group::Master,
            "Closing a window focuses the master",
            Kind::Bool,
            NONE,
            "false",
            "",
        ), &["master"]),
    for_layout(opt(
            "master.special_scale_factor",
            Group::Master,
            "Special workspace window scale",
            Kind::Float,
            UNIT,
            "1",
            "",
        ), &["master"]),
    // --- behavior: scrolling ---
    for_layout(opt(
            "scrolling.column_width",
            Group::Scrolling,
            "Column width",
            Kind::Float,
            (0.1, 1.0, 0.01),
            "0.5",
            "A share of the screen.",
        ), &["scrolling"]),
    for_layout(opt(
            "scrolling.explicit_column_widths",
            Group::Scrolling,
            "Width steps",
            Kind::Text,
            NONE,
            r#""0.333, 0.5, 0.667, 1.0""#,
            "Widths to step through with the colresize +conf and -conf keys.",
        ), &["scrolling"]),
    for_layout(choice(opt(
                "scrolling.direction",
                Group::Scrolling,
                "New columns go",
                Kind::Choice,
                NONE,
                r#""right""#,
                "",
            ), &["right", "left", "down", "up"]), &["scrolling"]),
    for_layout(opt(
            "scrolling.fullscreen_on_one_column",
            Group::Scrolling,
            "A lone column fills the screen",
            Kind::Bool,
            NONE,
            "true",
            "",
        ), &["scrolling"]),
    for_layout(choice(opt(
                "scrolling.focus_fit_method",
                Group::Scrolling,
                "Into view by",
                Kind::Choice,
                NONE,
                r#""fit""#,
                "How a focused column is brought into view. Center: centering it. Fit: scrolling just enough.",
            ), &["center", "fit"]), &["scrolling"]),
    for_layout(opt(
            "scrolling.follow_focus",
            Group::Scrolling,
            "Scroll to the focused window",
            Kind::Int,
            (0.0, 1.0, 1.0),
            "1",
            "0: focus never scrolls. 1: it may.",
        ), &["scrolling"]),
    for_layout(opt(
            "scrolling.follow_min_visible",
            Group::Scrolling,
            "Unless this much of it shows",
            Kind::Float,
            UNIT,
            "0.4",
            "",
        ), &["scrolling"]),
    for_layout(opt(
            "scrolling.wrap_focus",
            Group::Scrolling,
            "Focus wraps around",
            Kind::Bool,
            NONE,
            "true",
            "",
        ), &["scrolling"]),
    for_layout(opt(
            "scrolling.wrap_swapcol",
            Group::Scrolling,
            "Moving columns wraps around",
            Kind::Bool,
            NONE,
            "true",
            "",
        ), &["scrolling"]),
    // --- behavior: moving and resizing ---
    // Not Hyprland's own: see [`crate::floats`].
    opt(
        crate::floats::KEY,
        Group::Moving,
        "Float windows at a usable size",
        Kind::Bool,
        NONE,
        "false",
        "A tiled window you float gets 85% of its tile, or the size you last gave it, and \
         stays on screen with its title bar. Off: the size it opened with, which can be larger \
         than the screen.",
    ),
    opt(
        "general.resize_on_border",
        Group::Moving,
        "Resize by dragging a border",
        Kind::Bool,
        NONE,
        "false",
        "Borders and the gaps around them.",
    ),
    opt(
        "general.extend_border_grab_area",
        Group::Moving,
        "Grab area past the border",
        Kind::Int,
        (0.0, 100.0, 1.0),
        "15",
        "In pixels.",
    ),
    opt(
        "general.hover_icon_on_border",
        Group::Moving,
        "Resize cursor over a border",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    choice(opt(
            "general.resize_corner",
            Group::Moving,
            "Resize from",
            Kind::Choice,
            NONE,
            r#""disable""#,
            "The corner floating windows resize from. Disable: whichever is nearest the cursor.",
        ), &["disable", "top_left", "top_right", "bottom_right", "bottom_left"]),
    opt(
        "binds.drag_threshold",
        Group::Moving,
        "Drag threshold",
        Kind::Int,
        (0.0, 100.0, 1.0),
        "0",
        "Pixels the mouse must move before a drag starts, so a click stays a click. 0 starts at once.",
    ),
    opt(
        "binds.drag_center_window",
        Group::Moving,
        "Center a window pulled out of tiling on the cursor",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "misc.new_float_force_onscreen",
        Group::Moving,
        "New floating windows on screen",
        Kind::Int,
        (0.0, 2.0, 1.0),
        "2",
        "0: anywhere. 1: at least partly on screen. 2: wholly.",
    ),
    opt(
        "misc.float_force_onscreen",
        Group::Moving,
        "Floating windows kept on screen",
        Kind::Int,
        (0.0, 2.0, 1.0),
        "0",
        "The same, for windows already open.",
    ),
    opt(
        "misc.size_limits_tiled",
        Group::Moving,
        "Size rules apply to tiled windows",
        Kind::Bool,
        NONE,
        "false",
        "min_size and max_size window rules, which otherwise only float.",
    ),
    // --- behavior: snapping ---
    opt(
        "general.snap.enabled",
        Group::Snap,
        "Snap floating windows",
        Kind::Bool,
        NONE,
        "false",
        "To each other and to the screen's edges as they are moved.",
    ),
    opt(
        "general.snap.window_gap",
        Group::Snap,
        "Snap to a window within",
        Kind::Int,
        (0.0, 100.0, 1.0),
        "10",
        "Pixels.",
    ),
    opt(
        "general.snap.monitor_gap",
        Group::Snap,
        "Snap to an edge within",
        Kind::Int,
        (0.0, 100.0, 1.0),
        "10",
        "Pixels.",
    ),
    opt(
        "general.snap.border_overlap",
        Group::Snap,
        "Snapped windows share a border",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "general.snap.respect_gaps",
        Group::Snap,
        "Keep the gaps when snapping",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    // --- behavior: window groups ---
    opt(
        "group.auto_group",
        Group::GroupRules,
        "New windows join the focused group",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "group.insert_after_current",
        Group::GroupRules,
        "After the focused tab",
        Kind::Bool,
        NONE,
        "true",
        "Rather than at the end.",
    ),
    opt(
        "group.focus_removed_window",
        Group::GroupRules,
        "Focus a window taken out of a group",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    choice(opt(
            "group.drag_into_group",
            Group::GroupRules,
            "Drag into group",
            Kind::Choice,
            NONE,
            r#""enabled""#,
            "Dragging a window onto a group adds it to the group. Only into groupbar: only when dropped on its tab bar.",
        ), &["disabled", "enabled", "only_into_groupbar"]),
    opt(
        "group.merge_groups_on_drag",
        Group::GroupRules,
        "Drag a group into another",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "group.merge_groups_on_groupbar",
        Group::GroupRules,
        "Drop a group on another's tab bar to merge",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "group.merge_floated_into_tiled_on_groupbar",
        Group::GroupRules,
        "A floating window can join a tiled group",
        Kind::Bool,
        NONE,
        "false",
        "By dropping it on the tab bar.",
    ),
    opt(
        "group.group_on_movetoworkspace",
        Group::GroupRules,
        "Moving to a workspace joins its group",
        Kind::Bool,
        NONE,
        "false",
        "When the workspace has a single unlocked group.",
    ),
    opt(
        "group.groupbar.scrolling",
        Group::GroupRules,
        "Scroll on the tab bar to switch tabs",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "group.groupbar.middle_click_close",
        Group::GroupRules,
        "Middle-click a tab to close it",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "binds.movefocus_cycles_groupfirst",
        Group::GroupRules,
        "Moving focus goes through a group's tabs first",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "binds.ignore_group_lock",
        Group::GroupRules,
        "Moving into a group ignores its lock",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    // --- behavior: swallowing ---
    opt(
        "misc.enable_swallow",
        Group::Swallow,
        "Swallow windows",
        Kind::Bool,
        NONE,
        "false",
        "A terminal hides while an app it started is open, and comes back when it closes.",
    ),
    opt(
        "misc.swallow_regex",
        Group::Swallow,
        "Swallow by class",
        Kind::Text,
        NONE,
        r#""""#,
        "A pattern for the class of the windows that swallow, such as terminals: ^(kitty|foot)$.",
    ),
    opt(
        "misc.swallow_exception_regex",
        Group::Swallow,
        "Except titles",
        Kind::Text,
        NONE,
        r#""""#,
        "A pattern for titles never swallowed, such as ^(wev)$.",
    ),
    // --- behavior: keys and workspaces ---
    choice(opt(
            "binds.workspace_back_and_forth",
            Group::Keys,
            "Back and forth",
            Kind::Choice,
            NONE,
            r#""disabled""#,
            "Going to the workspace you are on goes back to the previous one, remembered across all monitors or per monitor.",
        ), &["disabled", "all_monitors", "per_monitor"]),
    opt(
        "binds.allow_workspace_cycles",
        Group::Keys,
        "Workspaces remember their previous one",
        Kind::Bool,
        NONE,
        "false",
        "So going back can go back more than once.",
    ),
    opt(
        "binds.hide_special_on_workspace_change",
        Group::Keys,
        "Changing workspace hides the special one",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "binds.workspace_center_on",
        Group::Keys,
        "After changing workspace, the cursor goes to",
        Kind::Int,
        (0.0, 1.0, 1.0),
        "1",
        "0: the workspace's center. 1: its last focused window.",
    ),
    opt(
        "binds.focus_preferred_method",
        Group::Keys,
        "Moving focus in a direction picks by",
        Kind::Int,
        (0.0, 1.0, 1.0),
        "0",
        "0: the window focused most recently. 1: the one sharing the longest edge.",
    ),
    opt(
        "binds.window_direction_monitor_fallback",
        Group::Keys,
        "Moving past a screen's edge goes to the next",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "binds.movefocus_cycles_fullscreen",
        Group::Keys,
        "Moving focus on a fullscreen window cycles",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "binds.allow_pin_fullscreen",
        Group::Keys,
        "Pinned windows can go fullscreen",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "binds.client_requested_fs_uses_layout_handler",
        Group::Keys,
        "Apps going fullscreen go through the layout",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "binds.pass_mouse_when_bound",
        Group::Keys,
        "Pass the mouse to apps on a bound click",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "binds.scroll_event_delay",
        Group::Keys,
        "Between scroll binds",
        Kind::Int,
        (0.0, 2000.0, 10.0),
        "300",
        "Milliseconds a scroll bind waits before taking another.",
    ),
    opt(
        "binds.disable_keybind_grabbing",
        Group::Keys,
        "Apps cannot turn your binds off",
        Kind::Bool,
        NONE,
        "false",
        "Some apps, such as remote desktops, ask for every key.",
    ),
    // --- behavior: cursor ---
    opt(
        "cursor.no_warps",
        Group::Warps,
        "Never move the cursor",
        Kind::Bool,
        NONE,
        "false",
        "Hyprland otherwise moves it to a window it focuses.",
    ),
    opt(
        "cursor.persistent_warps",
        Group::Warps,
        "Back where it was in a window",
        Kind::Bool,
        NONE,
        "false",
        "Refocusing a window puts the cursor where it last was in it.",
    ),
    choice(opt(
            "cursor.warp_on_change_workspace",
            Group::Warps,
            "Workspace change",
            Kind::Choice,
            NONE,
            r#""disable""#,
            "Move the cursor to the last focused window on changing workspace. Force: even with Never move the cursor on.",
        ), &["disable", "enable", "force"]),
    opt(
        "cursor.warp_on_monitor_change",
        Group::Warps,
        "Move it on changing monitor",
        Kind::Int,
        (-1.0, 2.0, 1.0),
        "-1",
        "-1: as for workspaces. 0: no. 1: yes. 2: always.",
    ),
    choice(opt(
            "cursor.warp_on_toggle_special",
            Group::Warps,
            "Special workspace",
            Kind::Choice,
            NONE,
            r#""disable""#,
            "The same, on showing or hiding the special workspace.",
        ), &["disable", "enable", "force"]),
    opt(
        "cursor.warp_back_after_non_mouse_input",
        Group::Warps,
        "Back after keyboard focus moves",
        Kind::Bool,
        NONE,
        "false",
        "Moving focus with keys moves the cursor, then puts it back.",
    ),
    opt(
        "cursor.hide_on_touch",
        Group::Warps,
        "Hide it after a touch",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "cursor.hide_on_tablet",
        Group::Warps,
        "Hide it after a tablet pen",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    // --- behavior: gestures ---
    opt(
        "gestures.workspace_swipe_distance",
        Group::Gestures,
        "Swipe distance",
        Kind::Int,
        (0.0, 2000.0, 10.0),
        "300",
        "Pixels a touchpad swipe takes to change workspace.",
    ),
    opt(
        "gestures.workspace_swipe_cancel_ratio",
        Group::Gestures,
        "Swipe needed to change",
        Kind::Float,
        UNIT,
        "0.5",
        "How far along a swipe has to get.",
    ),
    opt(
        "gestures.workspace_swipe_min_speed_to_force",
        Group::Gestures,
        "A fast swipe changes anyway",
        Kind::Int,
        (0.0, 200.0, 1.0),
        "30",
        "Speed past which a short swipe still changes workspace.",
    ),
    opt(
        "gestures.workspace_swipe_invert",
        Group::Gestures,
        "Invert touchpad swipes",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "gestures.workspace_swipe_create_new",
        Group::Gestures,
        "Swiping past the last makes a new one",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "gestures.workspace_swipe_forever",
        Group::Gestures,
        "Swipe past the next workspace",
        Kind::Bool,
        NONE,
        "false",
        "Rather than stopping at the neighbors.",
    ),
    opt(
        "gestures.workspace_swipe_direction_lock",
        Group::Gestures,
        "Lock a swipe's direction",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "gestures.workspace_swipe_direction_lock_threshold",
        Group::Gestures,
        "After",
        Kind::Int,
        (0.0, 200.0, 1.0),
        "10",
        "Pixels.",
    ),
    opt(
        "gestures.workspace_swipe_use_r",
        Group::Gestures,
        "Swipe through every workspace",
        Kind::Bool,
        NONE,
        "false",
        "Including empty ones (the r prefix rather than m).",
    ),
    opt(
        "gestures.workspace_swipe_touch",
        Group::Gestures,
        "Swipe from a touchscreen's edge",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "gestures.workspace_swipe_touch_invert",
        Group::Gestures,
        "Invert touchscreen swipes",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "gestures.close_max_timeout",
        Group::Gestures,
        "Close gesture time limit",
        Kind::Int,
        (10.0, 2000.0, 10.0),
        "1000",
        "Milliseconds.",
    ),
    opt(
        "gestures.scrolling.move_snap_to_grid",
        Group::Gestures,
        "Scrolling layout: snap a moved column to the grid",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "gestures.scrolling.move_snap_cursor",
        Group::Gestures,
        "Scrolling layout: move the cursor with it",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    // --- behavior: screens and apps ---
    choice(opt(
            "misc.vrr",
            Group::Screens,
            "Adaptive sync",
            Kind::Choice,
            NONE,
            r#""off""#,
            "VRR, on screens that have it: always, only for fullscreen windows, or only for fullscreen games.",
        ), &["off", "on", "fullscreen", "fullscreen_game"]),
    opt(
        "general.allow_tearing",
        Group::Screens,
        "Allow tearing",
        Kind::Bool,
        NONE,
        "false",
        "Lets a window rule ask for it, for games: lower latency, torn frames.",
    ),
    opt(
        "misc.render_unfocused_fps",
        Group::Screens,
        "Frame rate of hidden windows",
        Kind::Int,
        (1.0, 120.0, 1.0),
        "15",
        "For windows a rule keeps drawing while out of sight.",
    ),
    opt(
        "misc.mouse_move_enables_dpms",
        Group::Screens,
        "Moving the mouse wakes the screens",
        Kind::Bool,
        NONE,
        "false",
        "After they are turned off.",
    ),
    opt(
        "misc.key_press_enables_dpms",
        Group::Screens,
        "A key press wakes the screens",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "misc.middle_click_paste",
        Group::Screens,
        "Middle-click pastes",
        Kind::Bool,
        NONE,
        "true",
        "What is selected, the old X way.",
    ),
    opt(
        "misc.enable_anr_dialog",
        Group::Screens,
        "Ask about apps not responding",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "misc.anr_missed_pings",
        Group::Screens,
        "After missing",
        Kind::Int,
        (1.0, 20.0, 1.0),
        "5",
        "Answers to Hyprland's pings.",
    ),
    opt(
        "misc.allow_session_lock_restore",
        Group::Screens,
        "A crashed lock screen can be restarted",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "layers.allow_new_top_layers_over_existing_fullscreen",
        Group::Screens,
        "New panels open over a fullscreen window",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "layers.layers_hog_keyboard_focus",
        Group::Screens,
        "Panels keep the keyboard when the mouse leaves",
        Kind::Bool,
        NONE,
        "true",
        "A launcher or menu that takes the keyboard.",
    ),
    // --- behavior: screens, the cursor and VRR ---
    when(
        choice(
            opt(
                "cursor.no_break_fs_vrr",
                Group::Screens,
                "Cursor keeps VRR going",
                Kind::Choice,
                NONE,
                r#""auto""#,
                "With adaptive sync on a fullscreen window, moving the cursor does not force \
                 extra frames, which would undo it. Auto: only for games.",
            ),
            &["disable", "enable", "auto"],
        ),
        "misc.vrr",
        &["on", "fullscreen", "fullscreen_game"],
    ),
    when(
        opt(
            "cursor.min_refresh_rate",
            Group::Screens,
            "Cursor updates at least",
            Kind::Int,
            (10.0, 500.0, 1.0),
            "24",
            "Times a second, while the setting above holds back frames.",
        ),
        "misc.vrr",
        &["on", "fullscreen", "fullscreen_game"],
    ),
    opt(
        "cursor.default_monitor",
        Group::Screens,
        "Cursor starts on",
        Kind::Text,
        NONE,
        r#""""#,
        "A monitor's name, such as DP-1, for the cursor at login. Empty: Hyprland picks.",
    ),
    // --- behavior: mouse focus ---
    choice(
        opt(
            "input.follow_mouse",
            Group::MouseFocus,
            "Focus follows the mouse",
            Kind::Choice,
            NONE,
            r#""follow""#,
            "Follow: the window under the pointer is focused. Detached: it takes the keyboard \
             only on a click, but scrolls and hovers reach any window. Separate: as detached, \
             but the keyboard stays where it was even after a click elsewhere. Disabled: only \
             a click focuses.",
        ),
        &["disabled", "follow", "detached", "separate"],
    ),
    when(
        opt(
            "input.follow_mouse_threshold",
            Group::MouseFocus,
            "Only after moving",
            Kind::Float,
            (0.0, 100.0, 1.0),
            "0",
            "Pixels the pointer has to travel before the window under it is focused, so a \
             nudge of the mouse does not take the focus away.",
        ),
        "input.follow_mouse",
        &["follow"],
    ),
    when(
        opt(
            "input.follow_mouse_shrink",
            Group::MouseFocus,
            "Dead zone at window edges",
            Kind::Int,
            (0.0, 100.0, 1.0),
            "0",
            "Pixels around each window where the pointer does not change the focus, so \
             crossing a gap is not a focus change.",
        ),
        "input.follow_mouse",
        &["follow"],
    ),
    when(
        opt(
            "input.mouse_refocus",
            Group::MouseFocus,
            "Refocus within a window",
            Kind::Bool,
            NONE,
            "true",
            "Off: the focus moves only when the pointer crosses into another window, not \
             when the window under a resting pointer changes.",
        ),
        "input.follow_mouse",
        &["follow"],
    ),
    choice(
        opt(
            "input.focus_on_close",
            Group::MouseFocus,
            "Closing a window focuses",
            Kind::Choice,
            NONE,
            r#""next""#,
            "Next: the next window over. Cursor: the window under the pointer. Mru: the one \
             used most recently.",
        ),
        &["next", "cursor", "mru"],
    ),
    opt(
        "input.float_switch_override_focus",
        Group::MouseFocus,
        "Focus on tiled–floating switch",
        Kind::Int,
        (0.0, 2.0, 1.0),
        "1",
        "0: off. 1: moving the pointer between a tiled and a floating window focuses the \
         one under it. 2: between two floating windows too.",
    ),
    opt(
        "input.special_fallthrough",
        Group::MouseFocus,
        "Reach past a floating special workspace",
        Kind::Bool,
        NONE,
        "false",
        "A special workspace with only floating windows does not block the pointer from \
         the windows under it.",
    ),
    opt(
        "input.swallow_focus_click",
        Group::MouseFocus,
        "Keep the focusing click",
        Kind::Bool,
        NONE,
        "false",
        "The click that focuses a window is not passed on to it, so it cannot press \
         something by accident.",
    ),
    choice(
        opt(
            "input.off_window_axis_events",
            Group::MouseFocus,
            "Scrolling beside a window",
            Kind::Choice,
            NONE,
            r#""send""#,
            "Scrolling with the pointer just outside the focused window, over its border or a \
             gap. Ignore: nothing. Send: to the window anyway. Clamp: to the window, as if at \
             its edge. Warp: the pointer moves onto the window.",
        ),
        &["ignore", "send", "clamp", "warp"],
    ),
    // --- input: keyboard ---
    on_own_card(opt(
        "input.kb_layout",
        Group::Keyboard,
        "Layouts",
        Kind::Text,
        NONE,
        r#""us""#,
        "",
    )),
    on_own_card(opt(
        "input.kb_variant",
        Group::Keyboard,
        "Variants",
        Kind::Text,
        NONE,
        r#""""#,
        "",
    )),
    on_own_card(opt(
        "input.kb_options",
        Group::Keyboard,
        "Options",
        Kind::Text,
        NONE,
        r#""""#,
        "",
    )),
    opt(
        "input.repeat_delay",
        Group::Keyboard,
        "Repeat after",
        Kind::Int,
        (150.0, 2000.0, 10.0),
        "600",
        "Milliseconds a key is held before it starts repeating.",
    ),
    opt(
        "input.repeat_rate",
        Group::Keyboard,
        "Repeat rate",
        Kind::Int,
        (1.0, 100.0, 1.0),
        "25",
        "Repeats a second while it is held.",
    ),
    opt(
        "input.numlock_by_default",
        Group::Keyboard,
        "Num Lock on at login",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "input.resolve_binds_by_sym",
        Group::Keyboard,
        "Shortcuts follow the layout in use",
        Kind::Bool,
        NONE,
        "false",
        "With more than one layout. Off: shortcuts always act as in the first layout. On: a \
         shortcut set by a letter fires on the key that types that letter now.",
    ),
    // --- input: mouse ---
    opt(
        "input.sensitivity",
        Group::Mouse,
        "Speed",
        Kind::Float,
        (-1.0, 1.0, 0.05),
        "0",
        "On top of the mouse's own: -1 is slowest, 1 fastest.",
    ),
    choice(
        opt(
            "input.accel_profile",
            Group::Mouse,
            "Acceleration",
            Kind::Choice,
            NONE,
            r#""""#,
            "Adaptive: a faster move goes further. Flat: the pointer moves as far as the mouse \
             does, at any speed, as many gamers like. Default: the device's own.",
        ),
        &["", "adaptive", "flat"],
    ),
    opt(
        "input.force_no_accel",
        Group::Mouse,
        "No acceleration at all",
        Kind::Bool,
        NONE,
        "false",
        "Bypasses the profile, and can make the pointer feel off. Flat is usually what you want.",
    ),
    opt(
        "input.left_handed",
        Group::Mouse,
        "Left-handed",
        Kind::Bool,
        NONE,
        "false",
        "Swaps the left and right buttons.",
    ),
    opt("input.natural_scroll", Group::Mouse, "Natural scrolling", Kind::Bool, NONE, "false", "Content moves the way the wheel turns, as on a phone."),
    opt(
        "input.scroll_factor",
        Group::Mouse,
        "Scroll distance",
        Kind::Float,
        (0.1, 5.0, 0.1),
        "1",
        "A multiplier for how far each turn of the wheel scrolls.",
    ),
    choice(
        opt(
            "input.emulate_discrete_scroll",
            Group::Mouse,
            "Wheel steps",
            Kind::Choice,
            NONE,
            r#""non_standard""#,
            "For smooth-scrolling wheels: whether apps are also told of whole steps. Non \
             standard: for wheels that do not send them. Force all: for every wheel.",
        ),
        &["disable", "non_standard", "force_all"],
    ),
    choice(
        opt(
            "input.scroll_method",
            Group::Mouse,
            "Scrolling by",
            Kind::Choice,
            NONE,
            r#""""#,
            "On button down: holding a button and moving the pointer scrolls, for trackballs. \
             Two fingers and edge are for touchpads. Default: the device's own.",
        ),
        &["", "2fg", "edge", "on_button_down", "no_scroll"],
    ),
    when(
        opt(
            "input.scroll_button",
            Group::Mouse,
            "Scroll button",
            Kind::Int,
            (0.0, 300.0, 1.0),
            "0",
            "The button held to scroll, as a Linux button code: 274 is the middle button, \
             275 and 276 the side buttons. 0: the device's own choice.",
        ),
        "input.scroll_method",
        &["on_button_down"],
    ),
    when(
        opt(
            "input.scroll_button_lock",
            Group::Mouse,
            "Click to start and stop",
            Kind::Bool,
            NONE,
            "false",
            "The scroll button is clicked once to start scrolling and again to stop, rather \
             than held.",
        ),
        "input.scroll_method",
        &["on_button_down"],
    ),
    opt(
        "input.rotation",
        Group::Mouse,
        "Rotation",
        Kind::Int,
        (0.0, 359.0, 1.0),
        "0",
        "Degrees clockwise, for a mouse or trackball held at an angle.",
    ),
    // --- input: touchpad ---
    opt("input.touchpad.tap_to_click", Group::Touchpad, "Tap to click", Kind::Bool, NONE, "true", "One, two or three fingers: a left, right or middle click."),
    opt("input.touchpad.disable_while_typing", Group::Touchpad, "Off while typing", Kind::Bool, NONE, "true", ""),
    opt("input.touchpad.natural_scroll", Group::Touchpad, "Natural scrolling", Kind::Bool, NONE, "false", "Content moves the way the fingers do, as on a phone."),
    opt(
        "input.touchpad.scroll_factor",
        Group::Touchpad,
        "Scroll distance",
        Kind::Float,
        (0.1, 5.0, 0.1),
        "1",
        "A multiplier for how far a swipe scrolls.",
    ),
    opt(
        "input.touchpad.clickfinger_behavior",
        Group::Touchpad,
        "Click by fingers",
        Kind::Bool,
        NONE,
        "false",
        "Pressing the pad with one, two or three fingers is a left, right or middle click, \
         rather than which part of it you press.",
    ),
    choice(
        opt(
            "input.touchpad.tap_button_map",
            Group::Touchpad,
            "Taps with 2 and 3 fingers",
            Kind::Choice,
            NONE,
            r#""""#,
            "Lrm: two fingers right-click, three middle-click. Lmr: the other way round.",
        ),
        &["", "lrm", "lmr"],
    ),
    opt("input.touchpad.tap_and_drag", Group::Touchpad, "Tap and drag", Kind::Bool, NONE, "true", "A tap then a touch that moves drags."),
    opt(
        "input.touchpad.drag_lock",
        Group::Touchpad,
        "Drag lock",
        Kind::Int,
        (0.0, 2.0, 1.0),
        "0",
        "0: lifting the finger drops what it drags. 1: it waits a moment for the finger to \
         come back. 2: it holds on until the next tap.",
    ),
    choice(
        opt(
            "input.touchpad.drag_3fg",
            Group::Touchpad,
            "Drag with several fingers",
            Kind::Choice,
            NONE,
            r#""disable""#,
            "Moving three or four fingers together drags, with no click.",
        ),
        &["disable", "3_finger", "4_finger"],
    ),
    opt(
        "input.touchpad.middle_button_emulation",
        Group::Touchpad,
        "Both buttons for a middle click",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt("input.touchpad.flip_x", Group::Touchpad, "Flip left and right", Kind::Bool, NONE, "false", ""),
    opt("input.touchpad.flip_y", Group::Touchpad, "Flip up and down", Kind::Bool, NONE, "false", ""),
    // --- input: touchscreen ---
    opt("input.touchdevice.enabled", Group::Touchscreen, "Touch input", Kind::Bool, NONE, "true", ""),
    opt(
        "input.touchdevice.output",
        Group::Touchscreen,
        "On monitor",
        Kind::Text,
        NONE,
        r#""""#,
        "The monitor the touchscreen is, by name, such as eDP-1. Empty: Hyprland works out \
         which one it is.",
    ),
    opt(
        "input.touchdevice.transform",
        Group::Touchscreen,
        "Rotation",
        Kind::Int,
        (0.0, 6.0, 1.0),
        "0",
        "As for a monitor: 1, 2 and 3 turn it by 90°, 180° and 270°; 4 to 6 flip it as well. \
         For a touchscreen that does not match its picture.",
    ),
    // --- input: drawing tablet ---
    opt("input.tablet.enabled", Group::Tablet, "Tablet input", Kind::Bool, NONE, "true", ""),
    opt(
        "input.tablet.output",
        Group::Tablet,
        "On monitor",
        Kind::Text,
        NONE,
        r#""""#,
        "A monitor's name, such as DP-1, or current for whichever has the focus. Empty: \
         across all of them.",
    ),
    opt(
        "input.tablet.transform",
        Group::Tablet,
        "Rotation",
        Kind::Int,
        (0.0, 6.0, 1.0),
        "0",
        "As for a monitor: 1, 2 and 3 turn it by 90°, 180° and 270°; 4 to 6 flip it as well.",
    ),
    opt("input.tablet.left_handed", Group::Tablet, "Left-handed", Kind::Bool, NONE, "false", "Turns the tablet half round."),
    opt(
        "input.tablet.relative_input",
        Group::Tablet,
        "Move like a mouse",
        Kind::Bool,
        NONE,
        "false",
        "The pen moves the pointer from where it is, rather than to the spot it points at.",
    ),
    opt(
        "input.tablet.region_size",
        Group::Tablet,
        "Mapped area size",
        Kind::Vec2,
        (1.0, 8000.0, 1.0),
        "[0,0]",
        "The part of the screen the tablet covers, in pixels. Unset, it is the whole \
         monitor: Reset to go back to that.",
    ),
    opt(
        "input.tablet.region_position",
        Group::Tablet,
        "Mapped area position",
        Kind::Vec2,
        (0.0, 8000.0, 1.0),
        "[0,0]",
        "Where that area starts, from the monitor's corner.",
    ),
    opt(
        "input.tablet.absolute_region_position",
        Group::Tablet,
        "Position across all monitors",
        Kind::Bool,
        NONE,
        "false",
        "The position above counts from the corner of the whole layout, not the monitor's.",
    ),
    opt(
        "input.tablet.active_area_size",
        Group::Tablet,
        "Active area size",
        Kind::Vec2,
        (0.0, 500.0, 1.0),
        "[0,0]",
        "The part of the tablet that is used, in millimeters. 0 × 0: all of it.",
    ),
    opt(
        "input.tablet.active_area_position",
        Group::Tablet,
        "Active area position",
        Kind::Vec2,
        (0.0, 500.0, 1.0),
        "[0,0]",
        "Where that part starts, from the tablet's top left, in millimeters.",
    ),
    opt(
        "input.tablettool.pressure_range_min",
        Group::Tablet,
        "Lightest pressure",
        Kind::Float,
        (-1.0, 1.0, 0.01),
        "-1",
        "Pressure below this counts as none, from 0 to 1. Below 0: the pen's own.",
    ),
    opt(
        "input.tablettool.pressure_range_max",
        Group::Tablet,
        "Full pressure",
        Kind::Float,
        (-1.0, 1.0, 0.01),
        "-1",
        "Pressure above this counts as full. Below 0: the pen's own.",
    ),
    opt(
        "input.tablettool.eraser_button_mode",
        Group::Tablet,
        "Eraser button as a button",
        Kind::Bool,
        NONE,
        "false",
        "The pen's eraser button sends a button press rather than switching to the eraser.",
    ),
    when(
        opt(
            "input.tablettool.eraser_button_override",
            Group::Tablet,
            "Which button",
            Kind::Int,
            (0.0, 1000.0, 1.0),
            "0",
            "As a Linux button code, such as 331 for BTN_STYLUS (wev shows them). 0: the \
             usual one.",
        ),
        "input.tablettool.eraser_button_mode",
        &["true"],
    ),
    // --- input: cursor problems ---
    choice(
        opt(
            "cursor.no_hardware_cursors",
            Group::CursorDrawing,
            "Software cursor",
            Kind::Choice,
            NONE,
            r#""Auto""#,
            "Enabled: the cursor is drawn with the rest of the screen, not on a plane of its \
             own, the usual fix for a cursor that is invisible, flickers or lags, mostly on \
             NVIDIA. Auto: Hyprland decides by the GPU.",
        ),
        &["Disabled", "Enabled", "Auto"],
    ),
    choice(
        opt(
            "cursor.use_cpu_buffer",
            Group::CursorDrawing,
            "CPU cursor buffer",
            Kind::Choice,
            NONE,
            r#""auto""#,
            "Another fix for a broken hardware cursor on some NVIDIA setups, keeping the \
             hardware cursor.",
        ),
        &["disable", "enable", "auto"],
    ),
    opt(
        "cursor.enable_hyprcursor",
        Group::CursorDrawing,
        "Hyprcursor themes",
        Kind::Bool,
        NONE,
        "true",
        "Reads a cursor theme in hyprcursor's format when it has one. Off: XCursor themes only.",
    ),
    opt(
        "cursor.sync_gsettings_theme",
        Group::CursorDrawing,
        "Tell GTK the cursor theme",
        Kind::Bool,
        NONE,
        "true",
        "Copies the cursor theme and size into GTK's settings, so GTK apps show the same one.",
    ),
    // --- title bars (the CustardBars plugin) ---
    //
    // Hyprland knows these keys only while the plugin is loaded, so the look
    // block writes them behind a test for it: see `config_call`.
    opt(
        "plugin.custardbars.enabled",
        Group::Bars,
        "Title bars",
        Kind::Bool,
        NONE,
        "true",
        "A bar across the top of a window, with its title and buttons.",
    ),
    opt(
        "plugin.custardbars.bar_height",
        Group::Bars,
        "Height",
        Kind::Int,
        (8.0, 64.0, 1.0),
        "30",
        "",
    ),
    opt(
        "plugin.custardbars.bar_color",
        Group::Bars,
        "Bar color",
        Kind::Color,
        NONE,
        r##""#ff2b2b2b""##,
        "Window rules can give an app a bar of its own color, or no bar at all.",
    ),
    opt(
        "plugin.custardbars.bar_blur",
        Group::Bars,
        "Blur behind it",
        Kind::Bool,
        NONE,
        "false",
        "Shows through a see-through color. Needs blur on, on the Look page.",
    ),
    opt(
        "plugin.custardbars.bar_padding",
        Group::Bars,
        "Space at the ends",
        Kind::Int,
        (0.0, 40.0, 1.0),
        "10",
        "",
    ),
    opt(
        "plugin.custardbars.bar_part_of_window",
        Group::Bars,
        "Part of the window",
        Kind::Bool,
        NONE,
        "true",
        "The shadow and rounding go around the bar and the window together.",
    ),
    opt(
        "plugin.custardbars.bar_precedence_over_border",
        Group::Bars,
        "Border goes around the bar",
        Kind::Bool,
        NONE,
        "true",
        "Off, the bar sits outside the window's border.",
    ),
    opt(
        "plugin.custardbars.on_double_click",
        Group::Bars,
        "Double-click runs",
        Kind::Text,
        NONE,
        r#""""#,
        "A command, run when the bar (not a button) is double-clicked. Empty: nothing.",
    ),
    opt(
        "plugin.custardbars.separator_size",
        Group::Bars,
        "Line under the bar",
        Kind::Int,
        (0.0, 8.0, 1.0),
        "0",
        "A rule between the bar and the window, this thick. 0: none.",
    ),
    opt(
        "plugin.custardbars.col.separator",
        Group::Bars,
        "Line color",
        Kind::Color,
        NONE,
        r##""#ff000000""##,
        "",
    ),
    opt(
        "plugin.custardbars.window_shadow_offset",
        Group::Bars,
        "Hard shadow under the window",
        Kind::Int,
        (0.0, 24.0, 1.0),
        "0",
        "A solid shadow this far down and to the right of a window with a bar, as \
         neubrutalism casts one. 0: none.",
    ),
    opt(
        "plugin.custardbars.col.window_shadow",
        Group::Bars,
        "Its color",
        Kind::Color,
        NONE,
        r##""#ff000000""##,
        "",
    ),
    opt(
        "plugin.custardbars.bar_title_enabled",
        Group::BarTitle,
        "Show the title",
        Kind::Bool,
        NONE,
        "true",
        "",
    ),
    opt(
        "plugin.custardbars.col.text",
        Group::BarTitle,
        "Title color",
        Kind::Color,
        NONE,
        r##""#ffffffff""##,
        "",
    ),
    opt(
        "plugin.custardbars.bar_text_font",
        Group::BarTitle,
        "Font",
        Kind::Text,
        NONE,
        r#""Sans""#,
        "A button's text icon is drawn in it too.",
    ),
    opt(
        "plugin.custardbars.bar_text_size",
        Group::BarTitle,
        "Size",
        Kind::Int,
        (4.0, 40.0, 1.0),
        "11",
        "",
    ),
    opt(
        "plugin.custardbars.bar_text_weight",
        Group::BarTitle,
        "Weight",
        Kind::Text,
        NONE,
        r#""400""#,
        "100 to 1000, or a name: light, normal, medium, semibold, bold, heavy.",
    ),
    choice(
        opt(
            "plugin.custardbars.bar_text_align",
            Group::BarTitle,
            "Alignment",
            Kind::Choice,
            NONE,
            r#""center""#,
            "",
        ),
        &["left", "center"],
    ),
    choice(
        opt(
            "plugin.custardbars.bar_buttons_alignment",
            Group::BarButtons,
            "Side",
            Kind::Choice,
            NONE,
            r#""right""#,
            "",
        ),
        &["right", "left"],
    ),
    opt(
        "plugin.custardbars.bar_button_padding",
        Group::BarButtons,
        "Space between them",
        Kind::Int,
        (0.0, 30.0, 1.0),
        "6",
        "",
    ),
    opt(
        "plugin.custardbars.inactive_button_color",
        Group::BarButtons,
        "On other windows",
        Kind::Color,
        NONE,
        r##""#00000000""##,
        "The buttons' color on windows that are not focused. Fully clear keeps their own.",
    ),
    opt(
        "plugin.custardbars.icon_on_hover",
        Group::BarButtons,
        "Icons only under the pointer",
        Kind::Bool,
        NONE,
        "false",
        "",
    ),
    opt(
        "plugin.custardbars.buttons_on_hover",
        Group::BarButtons,
        "Buttons only under the pointer",
        Kind::Bool,
        NONE,
        "false",
        "Hidden until the pointer is over the bar. The preview has no pointer, so it hides them.",
    ),
    opt(
        "plugin.custardbars.button_radius",
        Group::BarButtons,
        "Corner radius",
        Kind::Int,
        (-1.0, 32.0, 1.0),
        "-1",
        "-1: round buttons.",
    ),
    opt(
        "plugin.custardbars.button_border_size",
        Group::BarButtons,
        "Outline",
        Kind::Int,
        (0.0, 6.0, 1.0),
        "0",
        "",
    ),
    opt(
        "plugin.custardbars.col.button_border",
        Group::BarButtons,
        "Outline color",
        Kind::Color,
        NONE,
        r##""#ff000000""##,
        "",
    ),
    choice(
        opt(
            "plugin.custardbars.button_shadow",
            Group::BarButtons,
            "Shadow",
            Kind::Choice,
            NONE,
            r#""none""#,
            "Hard: a solid one, down and to the right. Soft: a dark one there and a lit \
             one up and to the left, as neumorphism raises a shape.",
        ),
        &["none", "hard", "soft"],
    ),
    opt(
        "plugin.custardbars.button_shadow_offset",
        Group::BarButtons,
        "Shadow distance",
        Kind::Int,
        (0.0, 10.0, 1.0),
        "2",
        "",
    ),
    opt(
        "plugin.custardbars.button_shadow_range",
        Group::BarButtons,
        "Soft shadow's blur",
        Kind::Int,
        (0.0, 20.0, 1.0),
        "4",
        "",
    ),
    opt(
        "plugin.custardbars.col.button_shadow",
        Group::BarButtons,
        "Shadow color",
        Kind::Color,
        NONE,
        r##""#ff000000""##,
        "A soft shadow's dark side.",
    ),
    opt(
        "plugin.custardbars.col.button_shadow_light",
        Group::BarButtons,
        "Lit side",
        Kind::Color,
        NONE,
        r##""#30ffffff""##,
        "A soft shadow's lit side.",
    ),
    opt(
        "plugin.custardbars.col.button_hover",
        Group::BarButtons,
        "Under the pointer",
        Kind::Color,
        NONE,
        r##""#00000000""##,
        "Laid over a button the pointer is on. Fully clear: nothing.",
    ),
    opt(
        "plugin.custardbars.col.button_pressed",
        Group::BarButtons,
        "Held down",
        Kind::Color,
        NONE,
        r##""#00000000""##,
        "Laid over a button while it is held. Fully clear: nothing.",
    ),
];

/// Whether a change to `key` could leave someone unable to undo it
/// themselves: a keyboard they cannot type on, a mouse or pen that goes
/// the wrong way or clicks the wrong button, a cursor they cannot see. The
/// app asks to keep each such change, and puts it back if no one answers.
pub fn guarded(key: &str) -> bool {
    const KEYS: &[&str] = &[
        "input.kb_layout",
        "input.kb_variant",
        "input.kb_options",
        "input.repeat_delay",
        "input.repeat_rate",
        "input.sensitivity",
        "input.accel_profile",
        "input.force_no_accel",
        "input.left_handed",
        "input.rotation",
        "input.scroll_method",
        "input.touchpad.tap_to_click",
        "input.touchpad.clickfinger_behavior",
        "input.touchpad.tap_button_map",
        "input.touchpad.flip_x",
        "input.touchpad.flip_y",
        "cursor.no_hardware_cursors",
        "cursor.use_cpu_buffer",
        "cursor.enable_hyprcursor",
    ];
    KEYS.contains(&key)
        || key.starts_with("input.touchdevice.")
        || key.starts_with("input.tablet.")
        || key.starts_with("input.tablettool.")
}

/// Whether Hyprland takes `value` for `key` back. It reports some values it
/// refuses to be given: a choice left to the device, `""`, and a tablet's
/// mapped area of 0 × 0, the whole monitor. Only reloading the config puts
/// one of those back.
pub fn writable(key: &str, value: &LookValue) -> bool {
    match (key, value) {
        ("input.tablet.region_size", LookValue::Vec2([x, y])) => *x >= 1.0 && *y >= 1.0,
        (_, LookValue::Text(t)) if t.is_empty() => find(key).is_none_or(|o| o.kind != Kind::Choice),
        _ => true,
    }
}

/// The page an option is on. A key this version does not offer — written
/// by an older or newer one — goes by its prefix: a plugin's own page, else
/// the Look page, so "Clear all" there still clears it.
pub fn page_of(key: &str) -> &'static str {
    if let Some(o) = find(key) {
        return o.group.page();
    }
    if key.starts_with("plugin.custardbars.") {
        "titlebars"
    } else if key.starts_with("input.") {
        "input"
    } else {
        "look"
    }
}

/// The option with this key, if the page offers it.
pub fn find(key: &str) -> Option<&'static Opt> {
    OPTIONS.iter().find(|o| o.key == key)
}

/// The option with this key, or an error naming it.
pub fn require(key: &str) -> Result<&'static Opt> {
    find(key).ok_or_else(|| Error::other(format!("{key} is not a look option")))
}

/// One option's value.
///
/// Colors are held as `#aarrggbb`, which is what QML reads directly; they are
/// turned into Hyprland's `rgba(rrggbbaa)` only on the way out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LookValue {
    /// A switch.
    Bool(bool),
    /// A whole number.
    Int(i64),
    /// A real number.
    Float(f64),
    /// One color.
    Color(String),
    /// Colors blended along an angle in degrees.
    Gradient {
        /// One to ten colors.
        colors: Vec<String>,
        /// Degrees.
        angle: f64,
    },
    /// Top, right, bottom, left.
    Sides([i64; 4]),
    /// x, y.
    Vec2([f64; 2]),
    /// A line of text.
    Text(String),
}

impl LookValue {
    /// The value as the UI handles it: a bare JSON value whose shape follows
    /// the option's [`Kind`].
    pub fn to_json(&self) -> Value {
        match self {
            LookValue::Bool(b) => json!(b),
            LookValue::Int(i) => json!(i),
            LookValue::Float(f) => json!(f),
            LookValue::Color(c) => json!(c),
            LookValue::Gradient { colors, angle } => json!({ "colors": colors, "angle": angle }),
            LookValue::Sides(s) => json!(s),
            LookValue::Vec2(v) => json!(v),
            LookValue::Text(t) => json!(t),
        }
    }

    /// The value as Lua, ready to sit on the right of `key =`.
    pub fn to_lua(&self) -> String {
        match self {
            LookValue::Bool(b) => b.to_string(),
            LookValue::Int(i) => i.to_string(),
            LookValue::Float(f) => lua_number(*f),
            LookValue::Color(c) => lua_quote(&hypr_color(c)),
            LookValue::Gradient { colors, angle } => {
                let list: Vec<String> = colors.iter().map(|c| lua_quote(&hypr_color(c))).collect();
                format!("{{ colors = {{ {} }}, angle = {} }}", list.join(", "), lua_number(*angle))
            }
            LookValue::Sides([t, r, b, l]) => {
                format!("{{ top = {t}, right = {r}, bottom = {b}, left = {l} }}")
            }
            LookValue::Vec2([x, y]) => format!("{{ {}, {} }}", lua_number(*x), lua_number(*y)),
            LookValue::Text(t) => lua_quote(t),
        }
    }

    /// Whether two values are the same as far as anyone could see.
    ///
    /// The compositor stores floats as `f32` and angles via radians, so what
    /// it reports back is never bit-for-bit what was set.
    pub fn same_as(&self, other: &LookValue) -> bool {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-3;
        match (self, other) {
            (LookValue::Float(a), LookValue::Float(b)) => close(*a, *b),
            (
                LookValue::Gradient { colors: a, angle: x },
                LookValue::Gradient { colors: b, angle: y },
            ) => a == b && close(*x, *y),
            (LookValue::Vec2([a, b]), LookValue::Vec2([c, d])) => close(*a, *c) && close(*b, *d),
            // A font weight set as a name is reported back as its number.
            (LookValue::Text(a), LookValue::Text(b)) => {
                a == b || font_weight(a).is_some_and(|w| font_weight(b) == Some(w))
            }
            _ => self == other,
        }
    }
}

/// A font weight, given as a number or as one of Pango's names, as its
/// number: what Hyprland reports for one however it was set.
fn font_weight(text: &str) -> Option<u32> {
    let t = text.trim().to_ascii_lowercase();
    if let Ok(n) = t.parse::<u32>() {
        return Some(n);
    }
    Some(match t.as_str() {
        "thin" => 100,
        "ultralight" => 200,
        "light" => 300,
        "semilight" => 350,
        "book" => 380,
        "normal" => 400,
        "medium" => 500,
        "semibold" => 600,
        "bold" => 700,
        "ultrabold" => 800,
        "heavy" => 900,
        "ultraheavy" => 1000,
        _ => return None,
    })
}

/// A float as Lua, without the noise of `0.30000001`.
pub(crate) fn lua_number(v: f64) -> String {
    let rounded = (v * 10_000.0).round() / 10_000.0;
    if rounded == rounded.trunc() && rounded.abs() < 1e15 {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded}")
    }
}

/// `#aarrggbb` as Hyprland's `rgba(rrggbbaa)`.
pub(crate) fn hypr_color(c: &str) -> String {
    let hex = c.trim_start_matches('#');
    if hex.len() == 8 {
        format!("rgba({}{})", &hex[2..], &hex[..2])
    } else {
        format!("rgba({hex}ff)")
    }
}

/// Read a color in any of the spellings a person or a toolkit might use, and
/// return it as `#aarrggbb`.
///
/// * `#rgb`, `#rrggbb`, `#aarrggbb` — Qt's order, alpha first.
/// * `rgba(rrggbbaa)`, `rgb(rrggbb)`, and bare `rrggbbaa` / `rrggbb` —
///   Hyprland's order, alpha last. A bare value is what the page's text field
///   shows, so it reads it back the same way.
/// * `0xaarrggbb` — how `hl.get_config` reports one.
pub fn parse_color(text: &str) -> Result<String> {
    let s = text.trim().to_ascii_lowercase();
    let bad = || Error::other(format!("{text:?} is not a color"));
    let is_hex = |h: &str| !h.is_empty() && h.chars().all(|c| c.is_ascii_hexdigit());

    let (argb, rgba): (Option<String>, Option<String>) = if let Some(h) = s.strip_prefix('#') {
        match h.len() {
            3 => (Some(format!("ff{}", h.chars().flat_map(|c| [c, c]).collect::<String>())), None),
            6 => (Some(format!("ff{h}")), None),
            8 => (Some(h.to_string()), None),
            _ => return Err(bad()),
        }
    } else if let Some(h) = s.strip_prefix("0x") {
        match h.len() {
            8 => (Some(h.to_string()), None),
            6 => (Some(format!("ff{h}")), None),
            _ => return Err(bad()),
        }
    } else {
        let inner = s
            .strip_prefix("rgba(")
            .or_else(|| s.strip_prefix("rgb("))
            .and_then(|r| r.strip_suffix(')'))
            .unwrap_or(&s);
        // Cut below by bytes: anything but hex digits is refused first.
        if !is_hex(inner) {
            return Err(bad());
        }
        match inner.len() {
            8 => (None, Some(inner.to_string())),
            6 => (None, Some(format!("{inner}ff"))),
            _ => return Err(bad()),
        }
    };

    let argb = match (argb, rgba) {
        (Some(a), _) => a,
        (None, Some(r)) => format!("{}{}", &r[6..], &r[..6]),
        (None, None) => return Err(bad()),
    };
    if !is_hex(&argb) {
        return Err(bad());
    }
    Ok(format!("#{argb}"))
}

/// Read a value from the UI (or from an option's default) for `opt`,
/// checking it fits and clamping numbers into the option's range.
pub fn parse(opt: &Opt, value: &Value) -> Result<LookValue> {
    // Empty text only where that is the option's own default, such as a
    // pattern that matches nothing until one is given. And a choice with ""
    // among its names, which leaves it to the device's own default.
    let empty_ok = match opt.kind {
        Kind::Text => opt.default == r#""""#,
        Kind::Choice => opt.choices.contains(&""),
        _ => false,
    };
    if empty_ok && value.as_str().map(str::trim) == Some("") {
        return Ok(LookValue::Text(String::new()));
    }
    let v = parse_as(opt.key, opt.kind, (opt.min, opt.max), value)?;
    if let (Kind::Choice, LookValue::Text(t)) = (opt.kind, &v) {
        if !opt.choices.contains(&t.as_str()) {
            return Err(Error::other(format!(
                "{} cannot be {t:?}; it takes {}",
                opt.key,
                opt.choices.join(", ")
            )));
        }
    }
    Ok(v)
}

/// [`parse`] for anything with a key, a kind and a range — a rule's fields
/// as well as the page's options.
pub fn parse_as(key: &str, kind: Kind, (min, max): (f64, f64), value: &Value) -> Result<LookValue> {
    let wrong = || Error::other(format!("{key} cannot be set to {value}"));
    let clamp = |v: f64| if max > min { v.clamp(min, max) } else { v };
    let int = |v: &Value| v.as_f64().map(|f| clamp(f.round()) as i64).ok_or_else(wrong);

    Ok(match kind {
        Kind::Bool => LookValue::Bool(value.as_bool().ok_or_else(wrong)?),
        Kind::Int => LookValue::Int(int(value)?),
        Kind::Float => LookValue::Float(clamp(value.as_f64().ok_or_else(wrong)?)),
        Kind::Color => LookValue::Color(parse_color(value.as_str().ok_or_else(wrong)?)?),
        Kind::Gradient => {
            let colors = value
                .get("colors")
                .and_then(Value::as_array)
                .ok_or_else(wrong)?
                .iter()
                .map(|c| c.as_str().ok_or_else(wrong).and_then(parse_color))
                .collect::<Result<Vec<_>>>()?;
            if colors.is_empty() || colors.len() > 10 {
                return Err(Error::other("a border takes between one and ten colors"));
            }
            let angle = value.get("angle").and_then(Value::as_f64).unwrap_or(0.0).rem_euclid(360.0);
            LookValue::Gradient { colors, angle }
        }
        Kind::Sides => {
            let v: Vec<i64> = match value {
                Value::Number(_) => vec![int(value)?],
                Value::Array(a) => a.iter().map(int).collect::<Result<_>>()?,
                _ => return Err(wrong()),
            };
            LookValue::Sides(match v[..] {
                [a] => [a; 4],
                [tb, rl] => [tb, rl, tb, rl],
                [t, rl, b] => [t, rl, b, rl],
                [t, r, b, l] => [t, r, b, l],
                _ => return Err(wrong()),
            })
        }
        Kind::Vec2 => {
            let a = value.as_array().filter(|a| a.len() == 2).ok_or_else(wrong)?;
            let x = a[0].as_f64().ok_or_else(wrong)?;
            let y = a[1].as_f64().ok_or_else(wrong)?;
            LookValue::Vec2([clamp(x), clamp(y)])
        }
        Kind::Path => {
            let t = value.as_str().map(str::trim).ok_or_else(wrong)?;
            if t.contains(['\n', '\r']) {
                return Err(wrong());
            }
            let t = if t.starts_with('~') {
                crate::paths::expand(t).to_string_lossy().into_owned()
            } else {
                t.to_string()
            };
            LookValue::Text(t)
        }
        Kind::Text | Kind::Choice => {
            let t = value.as_str().map(str::trim).ok_or_else(wrong)?;
            if t.is_empty() || t.contains(['\n', '\r']) {
                return Err(wrong());
            }
            LookValue::Text(t.to_string())
        }
    })
}

/// An option's default, as a value.
pub fn default_of(opt: &Opt) -> LookValue {
    let json: Value = serde_json::from_str(opt.default).expect("look defaults are valid JSON");
    parse(opt, &json).expect("look defaults fit their own options")
}

// ---------------------------------------------------------------------------
// Overrides, and the block they are written into
// ---------------------------------------------------------------------------

/// The options the user has set here, by key. Anything absent comes from
/// their own config.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Look {
    /// Schema version of this blob.
    #[serde(default = "one")]
    pub version: u32,
    /// The overrides.
    #[serde(default)]
    pub values: BTreeMap<String, LookValue>,
    /// Easing curves defined or redefined here, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub curves: BTreeMap<String, crate::motion::Points>,
    /// Animation leaves set here, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub animations: BTreeMap<String, crate::motion::AnimSetting>,
    /// Window, layer and workspace rules, in the order they are written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<crate::rules::Rule>,
    /// Options whose entry in the user's own `hl.config` they chose to keep,
    /// though this block sets them too. Any other such entry is commented
    /// out on save.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub keep_values: BTreeSet<String>,
    /// Animation leaves whose own `hl.animation` line the user chose to keep.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub keep_animations: BTreeSet<String>,
    /// The title bars' buttons (CustardBars), from the edge inward. `None`
    /// leaves buttons to the user's own config; a list, even an empty one,
    /// replaces theirs, which Save comments out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar_buttons: Option<Vec<crate::titlebars::Button>>,
    /// Settings of a device's own, by Hyprland's name for the device, then
    /// `hl.device`'s name for the field (see [`crate::input_devices`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub devices: BTreeMap<String, BTreeMap<String, LookValue>>,
    /// Run `hyprpm reload` at login, for a config with nothing else loading
    /// the plugins hyprpm has enabled. Offered on the Title bars page.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hyprpm_reload: bool,
    /// Title bars in the app's style: the style file's path, which the
    /// block loads ahead of its own settings (see
    /// [`crate::titlebars::STYLE_FILE`]). `None` leaves the bars to the
    /// settings made here and the user's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bars_style_file: Option<String>,
    /// Title bars on floating windows only, as a block written for hyprbars
    /// had it; read, and never written. CustardBars keeps bars to floating
    /// windows by itself, unless [`crate::titlebars::FLOATING_ONLY`] is
    /// turned off. See [`Look::migrate`].
    #[serde(default, skip_serializing)]
    pub bars_floating_only: bool,
    /// Set when [`Look::migrate`] changed what the block says: the file has
    /// the old Lua until the block is saved again.
    #[serde(skip)]
    pub migrated: bool,
}

/// The look block's schema version now. 2: title bars by CustardBars; a
/// block from before is moved over as it is read (see [`Look::migrate`]).
/// 3: floating windows at a usable size ([`crate::floats`]), on unless
/// turned off.
pub const LOOK_VERSION: u32 = 3;

fn one() -> u32 {
    1
}

impl Default for Look {
    fn default() -> Self {
        Look {
            version: LOOK_VERSION,
            values: BTreeMap::new(),
            curves: BTreeMap::new(),
            animations: BTreeMap::new(),
            rules: Vec::new(),
            keep_values: BTreeSet::new(),
            keep_animations: BTreeSet::new(),
            bar_buttons: None,
            devices: BTreeMap::new(),
            hyprpm_reload: false,
            bars_style_file: None,
            bars_floating_only: false,
            migrated: false,
        }
    }
}

impl Look {
    /// True when nothing is overridden, so there is no block to write.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
            && self.curves.is_empty()
            && self.animations.is_empty()
            && self.rules.is_empty()
            && self.bar_buttons.is_none()
            && !self.hyprpm_reload
            && self.bars_style_file.is_none()
            && self.devices.values().all(BTreeMap::is_empty)
    }

    /// How many things are set here, for the page to count.
    pub fn len(&self) -> usize {
        self.values.len()
            + self.curves.len()
            + self.animations.len()
            + self.rules.len()
            + usize::from(self.bar_buttons.is_some())
            + usize::from(self.hyprpm_reload)
            + usize::from(self.bars_style_file.is_some())
            + self.devices.values().map(BTreeMap::len).sum::<usize>()
    }

    /// Everything set here as Lua, as it goes into the file: the
    /// `hl.config` call, the curves and animations, then the rules. Empty
    /// when nothing is set.
    ///
    /// The title bars' buttons are only here, in the file: adding one is not
    /// something that can be taken back live, so they reach the desktop when
    /// the saved file is re-read.
    pub fn lua(&self) -> String {
        // The title bars' style first, so what is set here wins over it.
        let style = self.bars_style_file.as_ref().map_or_else(String::new, |f| {
            let everywhere =
                self.values.get(crate::titlebars::FLOATING_ONLY) == Some(&LookValue::Bool(false));
            let file = std::path::Path::new(f);
            crate::titlebars::style_line(file, self.bar_buttons.is_some(), everywhere)
        });
        let settings = self.settings_lua();
        let mut out = String::new();
        let rules = crate::rules::block_lua(&self.rules);
        let buttons = crate::titlebars::buttons_lua(self.bar_buttons.as_deref().unwrap_or(&[]));
        let loader =
            if self.hyprpm_reload { crate::titlebars::LOADER.to_string() } else { String::new() };
        for part in [style, settings, rules, buttons, loader] {
            if part.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&part);
        }
        out
    }

    /// Bring a block an older version wrote up to date. One from before
    /// [`crate::floats`] gets it turned on.
    pub fn migrate(&mut self) {
        if self.version >= LOOK_VERSION {
            return;
        }
        if self.version < 2 {
            self.migrate_bars();
        }
        self.version = LOOK_VERSION;
        if !self.is_empty() && !self.values.contains_key(crate::floats::KEY) {
            self.values.insert(crate::floats::KEY.to_string(), LookValue::Bool(true));
            self.migrated = true;
        }
    }

    /// Move a block written for hyprbars over to CustardBars, which took its
    /// place: its options, which CustardBars has under the same names, its
    /// rules' title bar effects, and "floating windows only", which was a
    /// rule and is the plugin's own default now. A block that drew bars on
    /// every window keeps doing so.
    fn migrate_bars(&mut self) {
        const OLD: &str = "plugin.hyprbars.";
        const NEW: &str = "plugin.custardbars.";
        let had_bars = self.values.keys().any(|k| k.starts_with(OLD))
            || self.bar_buttons.is_some()
            || self.bars_style_file.is_some();
        let had_rules =
            self.rules.iter().any(|r| r.effects.keys().any(|k| k.starts_with("hyprbars_")));
        self.migrated = had_bars || had_rules;
        let moved: Vec<String> =
            self.values.keys().filter(|k| k.starts_with(OLD)).cloned().collect();
        for old in moved {
            let new = format!("{NEW}{}", &old[OLD.len()..]);
            if let Some(v) = self.values.remove(&old) {
                self.values.entry(new.clone()).or_insert(v);
            }
            if self.keep_values.remove(&old) {
                self.keep_values.insert(new);
            }
        }
        for rule in &mut self.rules {
            rule.migrate();
        }
        let floating = crate::titlebars::FLOATING_ONLY;
        // Before, no rule meant bars on every window.
        if had_bars && !self.bars_floating_only && !self.values.contains_key(floating) {
            self.values.insert(floating.to_string(), LookValue::Bool(false));
        }
        self.bars_floating_only = false;
    }

    /// The options, curves, animations and devices as Lua — everything but the rules,
    /// which go on the desktop differently from how they go into the file.
    pub fn settings_lua(&self) -> String {
        let mut out = String::new();
        if !self.values.is_empty() {
            out.push_str(&config_call(&self.ordered()));
        }
        let motion = crate::motion::lua(&self.curves, &self.animations);
        let devices = crate::input_devices::lua(&self.devices);
        for part in [motion, devices] {
            if part.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&part);
        }
        out
    }

    /// Keys in page order, then any the page no longer offers (left by a
    /// newer or older version) alphabetically, so nothing written is lost.
    fn ordered(&self) -> Vec<(&str, &LookValue)> {
        let mut out: Vec<(&str, &LookValue)> =
            OPTIONS.iter().filter_map(|o| self.values.get(o.key).map(|v| (o.key, v))).collect();
        out.extend(
            self.values.iter().filter(|(k, _)| find(k).is_none()).map(|(k, v)| (k.as_str(), v)),
        );
        out
    }
}

/// `hl.config({...})` setting `values`, nested the way Hyprland's Lua config
/// expects: `decoration.blur.size` becomes
/// `decoration = { blur = { size = ... } }`.
///
/// A plugin's options (`plugin.<name>.*`) get a call of their own, behind a
/// test that the plugin is loaded. Until it is, Hyprland calls them unknown
/// keys and puts an error banner up — and plugins load after the config is
/// first read. A plugin re-reads the config as it loads, so they take
/// effect then. The same holds live: setting one while the plugin is not
/// loaded does nothing, rather than failing.
///
/// [`crate::floats`] is no option of Hyprland's, and is Lua of its own.
pub fn config_call(values: &[(&str, &LookValue)]) -> String {
    let (floats, values): (Vec<_>, Vec<_>) =
        values.iter().copied().partition(|(k, _)| *k == crate::floats::KEY);
    let (core, plugins): (Vec<_>, Vec<_>) =
        values.into_iter().partition(|(k, _)| plugin_of(k).is_none());
    let mut out = String::new();
    if !core.is_empty() {
        out.push_str(&plain_config_call(&core));
    }
    let mut names: Vec<&str> = Vec::new();
    for name in plugins.iter().filter_map(|(k, _)| plugin_of(k)) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    for name in names {
        let mine: Vec<_> =
            plugins.iter().copied().filter(|(k, _)| plugin_of(k) == Some(name)).collect();
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!("if hl.plugin and hl.plugin.{name} then\n"));
        for line in plain_config_call(&mine).lines() {
            out.push_str("    ");
            out.push_str(line);
            out.push('\n');
        }
        out.push_str("end\n");
    }
    for (_, value) in floats {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(crate::floats::lua(value));
    }
    out
}

/// The plugin an option belongs to: `custardbars` for `plugin.custardbars.x`.
fn plugin_of(key: &str) -> Option<&str> {
    key.strip_prefix("plugin.")?.split('.').next().filter(|n| !n.is_empty())
}

/// One `hl.config({...})` call setting `values`, whatever they are.
pub(crate) fn plain_config_call(values: &[(&str, &LookValue)]) -> String {
    enum Node {
        Leaf(String),
        Branch(Vec<(String, Node)>),
    }
    fn insert(into: &mut Vec<(String, Node)>, path: &[&str], lua: String) {
        let (head, rest) = (path[0], &path[1..]);
        if rest.is_empty() {
            into.push((head.to_string(), Node::Leaf(lua)));
            return;
        }
        let at = match into.iter().position(|(k, n)| k == head && matches!(n, Node::Branch(_))) {
            Some(i) => i,
            None => {
                into.push((head.to_string(), Node::Branch(Vec::new())));
                into.len() - 1
            }
        };
        if let Node::Branch(children) = &mut into[at].1 {
            insert(children, rest, lua);
        }
    }
    fn render(out: &mut String, nodes: &[(String, Node)], depth: usize) {
        let pad = "    ".repeat(depth);
        for (key, node) in nodes {
            match node {
                Node::Leaf(lua) => out.push_str(&format!("{pad}{key} = {lua},\n")),
                Node::Branch(children) => {
                    out.push_str(&format!("{pad}{key} = {{\n"));
                    render(out, children, depth + 1);
                    out.push_str(&format!("{pad}}},\n"));
                }
            }
        }
    }

    let mut root = Vec::new();
    for (key, value) in values {
        let path: Vec<&str> = key.split('.').collect();
        insert(&mut root, &path, lua_value(key, value));
    }
    let mut out = String::from("hl.config({\n");
    render(&mut out, &root, 1);
    out.push_str("})\n");
    out
}

/// The option [`lua_value`] spells out.
const AUTO_OUTPUT: &str = "input.touchdevice.output";

/// A value as Lua, for `key`. A touchscreen's monitor is the one place an
/// empty field does not mean empty: the page shows Hyprland's automatic
/// choice as no monitor, and Hyprland calls that `[[Auto]]`; an empty name
/// would bind the touchscreen to no monitor at all.
fn lua_value(key: &str, value: &LookValue) -> String {
    match (key, value) {
        (AUTO_OUTPUT, LookValue::Text(t)) if t.trim().is_empty() => lua_quote("[[Auto]]"),
        _ => value.to_lua(),
    }
}

/// The body of the look block: a header, the state line, and the call.
pub fn emit(look: &Look) -> Result<String> {
    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S %:z");
    let mut out = format!(
        "-- Generated by hyprcustard {} on {stamp}.\n\
         -- Only what was changed in the app is here; everything else still comes\n\
         -- from your own hl.config above. This block has to stay below it to win.\n\
         -- Edits inside this block are replaced the next time the app saves.\n",
        env!("CARGO_PKG_VERSION")
    );
    out.push_str(STATE_PREFIX);
    out.push_str(&serde_json::to_string(look)?);
    out.push_str("\n\n");
    out.push_str(&look.lua());
    Ok(out)
}

/// Read the overrides back out of a look block body.
pub fn extract(inner: &str) -> Result<Look> {
    for line in inner.lines() {
        if let Some(json) = line.trim().strip_prefix(STATE_PREFIX) {
            let mut look: Look = serde_json::from_str(json.trim())?;
            look.migrate();
            return Ok(look);
        }
    }
    Ok(Look::default())
}

/// The overrides in a whole `hyprland.lua`, or none when it has no look block.
pub fn read(document: &str) -> Result<Look> {
    match crate::block::split_with(document, &MARKERS)? {
        Some(s) => extract(&s.inner),
        None => Ok(Look::default()),
    }
}

// ---------------------------------------------------------------------------
// The running compositor
// ---------------------------------------------------------------------------

/// Run a Lua string in the compositor with `hyprctl eval` / `repl`.
///
/// Errors come back on stdout with exit status 7, so stdout is the message.
fn hyprctl_lua(verb: &str, code: &str) -> Result<String> {
    let out =
        crate::hyprctl::command()?.args([verb, code]).output().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => {
                Error::Hyprctl("hyprctl is not on PATH — is Hyprland installed?".into())
            }
            _ => Error::Hyprctl(e.to_string()),
        })?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() && !stdout.starts_with("error:") {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let msg = if !stdout.is_empty() { stdout } else { stderr };
    Err(Error::Hyprctl(clean_lua_error(&msg)))
}

/// Strip the echo of the whole chunk out of a Lua error, which otherwise
/// repeats the entire `hl.config({...})` back at the user.
fn clean_lua_error(msg: &str) -> String {
    let msg = msg.trim().trim_start_matches("error:").trim();
    match msg.find(":1: ") {
        Some(i) => msg[i + 4..].to_string(),
        None => msg.to_string(),
    }
}

/// Set options on the running compositor without touching any file.
pub fn apply_live(values: &[(&str, &LookValue)]) -> Result<()> {
    if values.is_empty() {
        return Ok(());
    }
    hyprctl_lua("eval", config_call(values).trim_end()).map(|_| ())
}

/// Every override at once — what the desktop should look like according to
/// the app, on top of whatever the files say.
///
/// `theirs` is the user's own workspace rules sharing a workspace with one
/// of the app's, run again so switching the app's off does not take theirs
/// with it (see [`crate::rules`]).
pub fn apply_all_live(look: &Look, theirs: &[String]) -> Result<()> {
    eval(look.settings_lua().trim_end())?;
    eval(&crate::rules::live_all(&look.rules, theirs))
}

/// Run Lua in the compositor. Empty code is a no-op.
pub fn eval(code: &str) -> Result<()> {
    if code.trim().is_empty() {
        return Ok(());
    }
    hyprctl_lua("eval", code).map(|_| ())
}

/// Read every option the page offers from the running compositor.
///
/// An option the compositor does not know (an older Hyprland) is simply
/// missing from the result.
pub fn read_live() -> Result<BTreeMap<String, LookValue>> {
    live_from(&crate::hyprctl::ask(&live_questions())?)
}

/// What [`read_live`] asks, for [`crate::hyprctl::ask`]: one piece of Lua,
/// answering a line per option, then whether each option that follows
/// another was set.
pub fn live_questions() -> Vec<String> {
    let keys: Vec<String> = OPTIONS.iter().map(|o| lua_quote(o.key)).collect();
    let code = format!(
        "repl local function n(x) return string.format('%.6g', x) end \
         local function hex(s) return string.format('%08x', tonumber(s)) end \
         local out = {{}} \
         for _, k in ipairs({{ {keys} }}) do \
           local v \
           if k == {floats} then v = {running} else v = hl.get_config(k) end \
           local t = type(v) local s = nil \
           if t == 'boolean' then s = 'b ' .. tostring(v) \
           elseif t == 'number' then \
             if math.type(v) == 'integer' then s = 'i ' .. v else s = 'f ' .. n(v) end \
           elseif t == 'table' then \
             if v.colors then \
               local c = {{}} for i, x in ipairs(v.colors) do c[i] = hex(x) end \
               s = 'g ' .. n(v.angle or 0) .. ' ' .. table.concat(c, ' ') \
             elseif v.top then s = 's ' .. v.top .. ' ' .. v.right .. ' ' .. v.bottom .. ' ' .. v.left \
             elseif v.x then s = 'v ' .. n(v.x) .. ' ' .. n(v.y) end \
           elseif t == 'string' and tonumber(v) then s = 'g 0 ' .. hex(v) \
           elseif t == 'string' then s = 't ' .. v \
           end \
           if s then out[#out + 1] = k .. ' ' .. s end \
         end \
         return table.concat(out, '\\n')",
        keys = keys.join(", "),
        floats = lua_quote(crate::floats::KEY),
        running = crate::floats::RUNNING,
    );
    let follows = follow_keys().map(|k| format!("getoption {}", k.replace('.', ":")));
    std::iter::once(code).chain(follows).collect()
}

/// The options that show another's value until they are set.
fn follow_keys() -> impl Iterator<Item = &'static str> {
    OPTIONS.iter().filter(|o| !o.follows.is_empty()).map(|o| o.key)
}

/// The look, from the replies to [`live_questions`].
pub fn live_from(replies: &[String]) -> Result<BTreeMap<String, LookValue>> {
    let (values, follows) =
        replies.split_first().ok_or_else(|| Error::Hyprctl("no reply".into()))?;
    if values.starts_with("error:") {
        return Err(Error::Hyprctl(clean_lua_error(values)));
    }
    let mut live = parse_live(values);

    // An unset "follows" option reads back as white, not as the value it is
    // actually using. Only `getoption` says whether it was set.
    for (key, reply) in follow_keys().zip(follows) {
        if crate::hyprctl::option_is_set_in(reply) == Some(false) {
            live.remove(key);
        }
    }
    Ok(live)
}

/// Turn [`read_live`]'s answer into values, coercing each to its option's
/// kind. Lines that do not fit are skipped rather than failing the lot.
fn parse_live(text: &str) -> BTreeMap<String, LookValue> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let mut bits = line.split_whitespace();
        let (Some(key), Some(tag)) = (bits.next(), bits.next()) else { continue };
        let Some(opt) = find(key) else { continue };
        let rest: Vec<&str> = bits.collect();
        let num = |i: usize| rest.get(i).and_then(|s| s.parse::<f64>().ok());
        // A text as it is, after `key t `: a path may hold runs of spaces.
        let text = line.splitn(3, ' ').nth(2).unwrap_or_default();

        let value = match (tag, opt.kind) {
            ("b", Kind::Bool) => rest.first().map(|s| LookValue::Bool(*s == "true")),
            ("i" | "f", Kind::Bool) => num(0).map(|v| LookValue::Bool(v != 0.0)),
            ("i" | "f", Kind::Int) => num(0).map(|v| LookValue::Int(v.round() as i64)),
            ("i" | "f", Kind::Float) => num(0).map(LookValue::Float),
            ("i" | "f", Kind::Sides) => num(0).map(|v| LookValue::Sides([v as i64; 4])),
            // `[[EMPTY]]` is how Hyprland reports a text it was never given.
            ("t", Kind::Path) => {
                if !text.is_empty() && text != "[[EMPTY]]" {
                    Some(LookValue::Text(text.to_string()))
                } else if opt.default == r#""""# {
                    Some(LookValue::Text(String::new()))
                } else {
                    None
                }
            }
            ("t", Kind::Text) => {
                let t = text.to_string();
                // `[[Auto]]`: a touchscreen's monitor, worked out.
                if !t.is_empty() && t != "[[EMPTY]]" && t != "[[Auto]]" {
                    Some(LookValue::Text(t))
                } else if opt.default == r#""""# {
                    // Unset, and nothing is what it is by default.
                    Some(LookValue::Text(String::new()))
                } else {
                    None
                }
            }
            // A font weight, set as a name or a number, is reported as its
            // number.
            ("i", Kind::Text) => rest.first().map(|n| LookValue::Text(n.to_string())),
            // A name, or nothing given: the device's own default.
            ("t", Kind::Choice) => Some(rest.join(" "))
                .map(|t| if t == "[[EMPTY]]" { String::new() } else { t })
                .filter(|t| opt.choices.contains(&t.as_str()))
                .map(LookValue::Text),
            ("i" | "f", Kind::Choice) => num(0)
                .and_then(|v| opt.choices.get(v as usize))
                .map(|name| LookValue::Text(name.to_string())),
            ("g", Kind::Gradient) => {
                let colors: Option<Vec<String>> =
                    rest[1..].iter().map(|c| parse_color(&format!("0x{c}")).ok()).collect();
                match (num(0), colors) {
                    (Some(angle), Some(colors)) if !colors.is_empty() => {
                        Some(LookValue::Gradient { colors, angle })
                    }
                    _ => None,
                }
            }
            ("g", Kind::Color) => {
                rest.get(1).and_then(|c| parse_color(&format!("0x{c}")).ok()).map(LookValue::Color)
            }
            ("s", Kind::Sides) => match (num(0), num(1), num(2), num(3)) {
                (Some(t), Some(r), Some(b), Some(l)) => {
                    Some(LookValue::Sides([t as i64, r as i64, b as i64, l as i64]))
                }
                _ => None,
            },
            ("v", Kind::Vec2) => match (num(0), num(1)) {
                (Some(x), Some(y)) => Some(LookValue::Vec2([x, y])),
                _ => None,
            },
            _ => None,
        };
        if let Some(v) = value {
            out.insert(key.to_string(), v);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// The view
// ---------------------------------------------------------------------------

/// The Look page's state: every option with the value to show, and where
/// that value comes from.
///
/// `live` is what the compositor reported, `saved` what the file's look block
/// holds. The shown value is the unsaved override if there is one, then the
/// compositor's, then Hyprland's default.
///
/// `theirs` is the user's own `hl.config` entries.
pub fn view(
    look: &Look,
    saved: &Look,
    live: &BTreeMap<String, LookValue>,
    running: bool,
    theirs: &[crate::theirs::HandValue],
    present: &crate::devices::Present,
) -> Value {
    let options: Vec<Value> = OPTIONS
        .iter()
        .map(|o| {
            let set_here = look.values.contains_key(o.key);
            let mine: Vec<Value> = theirs
                .iter()
                .filter(|h| h.key == o.key)
                .map(|h| h.view(set_here && h.alone && !look.keep_values.contains(o.key)))
                .collect();
            let own = look.values.get(o.key);
            let reported = live.get(o.key);
            // Unset, and so showing whatever it follows.
            let following = !o.follows.is_empty() && own.is_none() && reported.is_none();
            let shown = |key: &str| look.values.get(key).or_else(|| live.get(key)).cloned();
            // Whether its condition holds, on what is shown for that option.
            // A touchpad's settings with no touchpad: not shown, whatever
            // else holds.
            let device_absent = o.group.device().is_some_and(|d| !present.has(d));
            let visible = !device_absent
                && match o.shown_when {
                    ("", _) => true,
                    (OWN_CARD, _) => false,
                    (key, values) => {
                        let current = shown(key).or_else(|| find(key).map(default_of));
                        match current {
                            Some(LookValue::Text(t)) => values.contains(&t.as_str()),
                            Some(LookValue::Bool(b)) => {
                                values.contains(&if b { "true" } else { "false" })
                            }
                            _ => false,
                        }
                    }
                };
            let value = if following {
                // Down the chain: a locked tab's title follows the other
                // titles' color, which may itself be unset and follow the
                // focused one's.
                let mut key = o.follows;
                let mut hops = 0;
                loop {
                    if let Some(v) = shown(key) {
                        break Some(v);
                    }
                    match find(key) {
                        Some(t) if !t.follows.is_empty() && hops < OPTIONS.len() => {
                            key = t.follows;
                            hops += 1;
                        }
                        Some(t) => break Some(default_of(t)),
                        None => break None,
                    }
                }
            } else {
                own.or(reported).cloned()
            }
            .unwrap_or_else(|| default_of(o));
            json!({
                "key": o.key,
                "group": o.group,
                "label": o.label,
                "hint": o.hint,
                "kind": o.kind,
                "min": o.min,
                "max": o.max,
                "step": o.step,
                "value": value.to_json(),
                // Set here, whether saved yet or not.
                "overridden": own.is_some(),
                // Differs from what the file says.
                "changed": own != saved.values.get(o.key),
                // Hyprland did not answer for it: running an older version,
                // or not running at all.
                "unknown": reported.is_none() && !following,
                // Not set anywhere, so it takes another option's value.
                "following": following,
                "follows": o.follows,
                "choices": o.choices,
                "shown": visible,
                // The user's own entries for it, and what Save does to them.
                "theirs": mine,
                "keepMine": look.keep_values.contains(o.key),
                // Asks to be kept once changed; tried only when let go.
                "guarded": guarded(o.key),
            })
        })
        .collect();

    json!({
        "running": running,
        "dirty": look != saved,
        "count": look.values.len(),
        "groups": Group::ALL
            .iter()
            .map(|g| json!({ "id": g, "label": g.label(), "page": g.page() }))
            .collect::<Vec<_>>(),
        "options": options,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_plugins_options_wait_for_the_plugin() {
        let r = LookValue::Int(4);
        let h = LookValue::Int(20);
        let c = LookValue::Color("#ffffffff".into());
        let lua = config_call(&[
            ("plugin.custardbars.bar_height", &h),
            ("decoration.rounding", &r),
            ("plugin.custardbars.col.text", &c),
        ]);
        let (core, guarded) =
            lua.split_once("if hl.plugin and hl.plugin.custardbars then\n").unwrap();
        assert!(core.contains("rounding = 4") && !core.contains("custardbars"), "{lua}");
        assert!(
            guarded.contains("    hl.config({\n        plugin = {\n            custardbars = {"),
            "{lua}"
        );
        assert!(guarded.contains("col = {"), "{lua}");
        assert!(guarded.trim_end().ends_with("end"), "{lua}");
        assert_eq!(lua.matches("if hl.plugin").count(), 1, "one guard per plugin: {lua}");
    }

    #[test]
    fn a_devices_settings_show_only_while_one_is_connected() {
        let look = Look::default();
        let shown = |present: &crate::devices::Present, key: &str| {
            let v = view(&look, &look, &BTreeMap::new(), false, &[], present);
            v["options"].as_array().unwrap().iter().find(|o| o["key"] == key).unwrap()["shown"]
                .as_bool()
                .unwrap()
        };
        let none = crate::devices::Present::default();
        let all = crate::devices::Present::all();
        for key in
            ["input.touchpad.tap_to_click", "input.touchdevice.enabled", "input.tablet.enabled"]
        {
            assert!(!shown(&none, key), "{key} with no device");
            assert!(shown(&all, key), "{key} with one");
        }
        // The eraser's button only while the eraser is a button, as before.
        assert!(!shown(&all, "input.tablettool.eraser_button_override"));
        assert!(shown(&none, "input.sensitivity"));
    }

    #[test]
    fn an_empty_touchscreen_monitor_is_written_as_hyprlands_auto() {
        let empty = LookValue::Text(String::new());
        let lua = config_call(&[("input.touchdevice.output", &empty)]);
        assert!(lua.contains(r#"output = "[[Auto]]""#), "{lua}");
        // A tablet's empty monitor is all of them, and stays empty.
        let lua = config_call(&[("input.tablet.output", &empty)]);
        assert!(lua.contains(r#"output = """#), "{lua}");
        let named = LookValue::Text("eDP-1".into());
        assert!(config_call(&[("input.touchdevice.output", &named)]).contains(r#""eDP-1""#));
    }

    #[test]
    fn a_block_written_for_hyprbars_moves_over_to_custardbars() {
        let old = |json: &str| extract(&format!("{STATE_PREFIX}{json}\n")).unwrap();
        // Bars on every window, as no rule meant before.
        let look = old(
            r#"{"version":1,"values":{"plugin.hyprbars.bar_height":{"int":24},"decoration.rounding":{"int":4}},"keep_values":["plugin.hyprbars.bar_height"],"rules":[{"id":"r1","kind":"window","effects":{"hyprbars_no_bar":{"bool":true}}}]}"#,
        );
        assert_eq!(look.values.get("plugin.custardbars.bar_height"), Some(&LookValue::Int(24)));
        assert!(!look.values.keys().any(|k| k.contains("hyprbars")), "{look:?}");
        assert!(look.keep_values.contains("plugin.custardbars.bar_height"));
        assert_eq!(
            look.values.get(crate::titlebars::FLOATING_ONLY),
            Some(&LookValue::Bool(false)),
            "bars stay on every window"
        );
        assert!(look.rules[0].effects.contains_key("custardbars_no_bar"));
        assert!(look.migrated, "to be saved again");
        assert_eq!(look.rules[0].plugin(), Some("custardbars"));
        // Floating windows only: the plugin's default, so nothing to write.
        let look = old(
            r#"{"version":1,"bars_style_file":"/c/hyprcustard-titlebars.lua","bars_floating_only":true}"#,
        );
        assert!(!look.values.contains_key(crate::titlebars::FLOATING_ONLY));
        assert!(!serde_json::to_string(&look).unwrap().contains("bars_floating_only"));
        // No bars at all: nothing about them.
        let look = old(r#"{"version":1,"values":{"decoration.rounding":{"int":4}}}"#);
        assert!(!look.values.keys().any(|k| k.starts_with("plugin.")), "{look:?}");
        // Past hyprbars already: bars kept to floating windows stay there.
        let look = old(r#"{"version":2,"values":{"plugin.custardbars.bar_height":{"int":24}}}"#);
        assert!(!look.values.contains_key(crate::titlebars::FLOATING_ONLY));
        // A block this version wrote is left alone: there, no option means
        // the plugin's default.
        let mut new = Look::default();
        new.values.insert("plugin.custardbars.bar_height".into(), LookValue::Int(24));
        let json = serde_json::to_string(&new).unwrap();
        assert_eq!(old(&json), new);
    }

    #[test]
    fn a_block_from_before_usable_floats_gets_them() {
        let old = |json: &str| extract(&format!("{STATE_PREFIX}{json}\n")).unwrap();
        let on = Some(&LookValue::Bool(true));
        let look = old(r#"{"version":2,"values":{"decoration.rounding":{"int":4}}}"#);
        assert_eq!(look.values.get(crate::floats::KEY), on);
        assert!(look.migrated, "to be saved again");
        // Turned off, or reset, in a block that knows of them: left so.
        for json in [
            r#"{"version":3,"values":{"hyprcustard.usable_floats":{"bool":false}}}"#,
            r#"{"version":3,"values":{"decoration.rounding":{"int":4}}}"#,
        ] {
            let look = old(json);
            assert_ne!(look.values.get(crate::floats::KEY), on);
            assert!(!look.migrated);
        }
        // Nothing set: no block to put them in.
        assert!(old(r#"{"version":2}"#).is_empty());
    }

    #[test]
    fn usable_floats_are_lua_of_their_own() {
        let (on, off, r) = (LookValue::Bool(true), LookValue::Bool(false), LookValue::Int(4));
        let lua = config_call(&[(crate::floats::KEY, &on), ("decoration.rounding", &r)]);
        let (config, floats) = lua.split_once("})\n\n").unwrap();
        assert!(config.contains("rounding = 4") && !config.contains("usable_floats"), "{lua}");
        assert!(floats.contains("hl.on(") && floats.ends_with("end\n"), "{lua}");
        let lua = config_call(&[(crate::floats::KEY, &off)]);
        assert!(lua.contains("stop()") && !lua.contains("hl."), "{lua}");
        // A theme is a look, and leaves them alone.
        assert!(!crate::preset::themed(crate::floats::KEY));
    }

    #[test]
    fn a_key_this_version_does_not_offer_still_has_a_page() {
        assert_eq!(page_of("decoration.rounding"), "look");
        assert_eq!(page_of("plugin.custardbars.bar_height"), "titlebars");
        assert_eq!(page_of("decoration.some_future_option"), "look");
        assert_eq!(page_of("plugin.custardbars.some_future_option"), "titlebars");
        assert_eq!(page_of("input.touchpad.some_future_option"), "input");
        assert_eq!(page_of("input.follow_mouse"), "behavior");
    }

    #[test]
    fn title_bar_options_are_on_their_own_page() {
        let bars: Vec<_> =
            OPTIONS.iter().filter(|o| o.key.starts_with("plugin.custardbars.")).collect();
        assert!(bars.len() >= 18);
        assert!(bars.iter().all(|o| o.group.page() == "titlebars"));
    }

    use super::*;

    #[test]
    fn every_default_parses_for_its_own_option() {
        for o in OPTIONS {
            let _ = default_of(o);
        }
    }

    #[test]
    fn keys_are_unique() {
        let mut keys: Vec<&str> = OPTIONS.iter().map(|o| o.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), OPTIONS.len());
    }

    #[test]
    fn the_blur_variant_is_a_name_written_as_text() {
        let o = find("decoration.blur.variant").unwrap();
        assert_eq!(parse(o, &json!("acrylic")).unwrap(), LookValue::Text("acrylic".into()));
        assert_eq!(parse(o, &json!("acrylic")).unwrap().to_lua(), "\"acrylic\"");
        assert!(parse(o, &json!("nonsense")).is_err());
        // Hyprland reports the variant's number.
        let live = parse_live("decoration.blur.variant i 8\ndecoration.blur.size i 6");
        assert_eq!(live["decoration.blur.variant"], LookValue::Text("acrylic".into()));
        assert!(parse_live("decoration.blur.variant i 99").is_empty());
    }

    #[test]
    fn a_path_may_be_empty_and_has_its_home_expanded() {
        let o = find("decoration.screen_shader").unwrap();
        assert_eq!(parse(o, &json!("")).unwrap(), LookValue::Text(String::new()));
        let home = dirs::home_dir().unwrap();
        let v = parse(o, &json!("~/shaders/crt.frag")).unwrap();
        assert_eq!(v, LookValue::Text(home.join("shaders/crt.frag").to_string_lossy().into()));
        assert!(parse(o, &json!("a\nb")).is_err());
        // Read back as written; an empty one reads back empty.
        let live =
            parse_live("decoration.screen_shader t /tmp/a b.frag\ndecoration.dim_modal b true");
        assert_eq!(live["decoration.screen_shader"], LookValue::Text("/tmp/a b.frag".into()));
        let live = parse_live("decoration.screen_shader t ");
        assert_eq!(live["decoration.screen_shader"], LookValue::Text(String::new()));
        // Never set: Hyprland's word for nothing is not a path.
        let live = parse_live("decoration.screen_shader t [[EMPTY]]");
        assert_eq!(live["decoration.screen_shader"], LookValue::Text(String::new()));
        let live = parse_live("decoration.screen_shader t /tmp/two  spaces.frag");
        assert_eq!(
            live["decoration.screen_shader"],
            LookValue::Text("/tmp/two  spaces.frag".into())
        );
    }

    #[test]
    fn a_color_with_letters_beyond_hex_is_refused_not_a_crash() {
        for bad in ["a\u{e9}\u{e9}\u{e9}b", "rgba(a\u{e9}\u{e9}\u{e9}b)", "rgb(\u{e9}\u{e9}\u{e9})"]
        {
            assert!(parse_color(bad).is_err(), "{bad}");
        }
        assert_eq!(parse_color("rgba(11223344)").unwrap(), "#44112233");
    }

    #[test]
    fn a_variants_settings_show_only_while_it_is_chosen() {
        let shown = |look: &Look, key: &str| {
            view(look, look, &BTreeMap::new(), false, &[], &crate::devices::Present::all())
                ["options"]
                .as_array()
                .unwrap()
                .iter()
                .find(|o| o["key"] == key)
                .unwrap()["shown"]
                .clone()
        };
        let mut look = Look::default();
        // Kawase, the default, has none.
        assert_eq!(shown(&look, "decoration.blur.acrylic.tint"), json!(false));
        assert_eq!(shown(&look, "decoration.blur.size"), json!(true));
        look.values.insert("decoration.blur.variant".into(), LookValue::Text("acrylic".into()));
        assert_eq!(shown(&look, "decoration.blur.acrylic.tint"), json!(true));
        assert_eq!(shown(&look, "decoration.blur.glass.size"), json!(false));
        look.values.insert("decoration.blur.variant".into(), LookValue::Text("prism".into()));
        assert_eq!(shown(&look, "decoration.blur.glass.size"), json!(true));
        assert_eq!(shown(&look, "decoration.blur.acrylic.tint"), json!(false));
    }

    #[test]
    fn an_unset_option_follows_down_a_chain_of_unset_ones() {
        let mut look = Look::default();
        let red = LookValue::Color("#ffff0000".into());
        look.values.insert("group.groupbar.text_color".into(), red.clone());
        let options =
            view(&look, &look, &BTreeMap::new(), false, &[], &crate::devices::Present::all())
                ["options"]
                .clone();
        let value = |key: &str| {
            options.as_array().unwrap().iter().find(|o| o["key"] == key).unwrap()["value"].clone()
        };
        // Locked others follow the other titles, which follow the focused one.
        assert_eq!(value("group.groupbar.text_color_locked_inactive"), red.to_json());
        assert_eq!(value("group.groupbar.text_color_inactive"), red.to_json());
    }

    #[test]
    fn colors_read_in_every_spelling() {
        assert_eq!(parse_color("#abc").unwrap(), "#ffaabbcc");
        assert_eq!(parse_color("#33ccff").unwrap(), "#ff33ccff");
        assert_eq!(parse_color("#ee33ccff").unwrap(), "#ee33ccff");
        assert_eq!(parse_color("rgba(33ccffee)").unwrap(), "#ee33ccff");
        assert_eq!(parse_color("rgb(33ccff)").unwrap(), "#ff33ccff");
        assert_eq!(parse_color("33CCFFEE").unwrap(), "#ee33ccff");
        assert_eq!(parse_color("0xFFEBDBB2").unwrap(), "#ffebdbb2");
        assert!(parse_color("#12345").is_err());
        assert!(parse_color("rgba(zzzzzzzz)").is_err());
        assert!(parse_color("").is_err());
    }

    #[test]
    fn colors_go_out_in_hyprlands_order() {
        assert_eq!(hypr_color("#ee33ccff"), "rgba(33ccffee)");
    }

    #[test]
    fn numbers_are_clamped_to_the_option() {
        let o = find("decoration.rounding").unwrap();
        assert_eq!(parse(o, &json!(999)).unwrap(), LookValue::Int(40));
        assert_eq!(parse(o, &json!(3.6)).unwrap(), LookValue::Int(4));
        let o = find("decoration.active_opacity").unwrap();
        assert_eq!(parse(o, &json!(-1)).unwrap(), LookValue::Float(0.0));
    }

    #[test]
    fn sides_take_css_shorthand() {
        let o = find("general.gaps_out").unwrap();
        assert_eq!(parse(o, &json!(4)).unwrap(), LookValue::Sides([4; 4]));
        assert_eq!(parse(o, &json!([1, 4])).unwrap(), LookValue::Sides([1, 4, 1, 4]));
        assert_eq!(parse(o, &json!([1, 4, 4, 4])).unwrap(), LookValue::Sides([1, 4, 4, 4]));
        assert!(parse(o, &json!([1, 2, 3, 4, 5])).is_err());
    }

    #[test]
    fn a_gradient_needs_one_to_ten_colors() {
        let o = find("general.col.active_border").unwrap();
        assert!(parse(o, &json!({ "colors": [], "angle": 0 })).is_err());
        let v = parse(o, &json!({ "colors": ["#ff33ccff", "00ff99ee"], "angle": 405 })).unwrap();
        assert_eq!(
            v,
            LookValue::Gradient {
                colors: vec!["#ff33ccff".into(), "#ee00ff99".into()],
                angle: 45.0
            }
        );
    }

    #[test]
    fn the_wrong_shape_is_refused() {
        let o = find("decoration.blur.enabled").unwrap();
        assert!(parse(o, &json!(1)).is_err());
        assert!(require("decoration.nope").is_err());
    }

    #[test]
    fn the_call_nests_dotted_keys() {
        let mut look = Look::default();
        look.values.insert("decoration.blur.size".into(), LookValue::Int(6));
        look.values.insert("decoration.rounding".into(), LookValue::Int(8));
        look.values.insert(
            "general.col.active_border".into(),
            LookValue::Gradient {
                colors: vec!["#ee33ccff".into(), "#ee00ff99".into()],
                angle: 45.0,
            },
        );
        look.values.insert("decoration.blur.noise".into(), LookValue::Float(0.30000001));
        look.values.insert("general.gaps_out".into(), LookValue::Sides([1, 4, 4, 4]));
        assert_eq!(
            config_call(&look.ordered()),
            "hl.config({\n\
             \x20   general = {\n\
             \x20       gaps_out = { top = 1, right = 4, bottom = 4, left = 4 },\n\
             \x20       col = {\n\
             \x20           active_border = { colors = { \"rgba(33ccffee)\", \"rgba(00ff99ee)\" }, angle = 45 },\n\
             \x20       },\n\
             \x20   },\n\
             \x20   decoration = {\n\
             \x20       rounding = 8,\n\
             \x20       blur = {\n\
             \x20           size = 6,\n\
             \x20           noise = 0.3,\n\
             \x20       },\n\
             \x20   },\n\
             })\n"
        );
    }

    #[test]
    fn the_block_round_trips_through_its_state_line() {
        let mut look = Look::default();
        look.values.insert("decoration.shadow.color".into(), LookValue::Color("#661d1d1d".into()));
        look.values.insert("decoration.shadow.offset".into(), LookValue::Vec2([2.0, -3.5]));
        let body = emit(&look).unwrap();
        assert!(body.contains(r#""version":3"#));
        assert!(body.contains(r#"color = "rgba(1d1d1d66)","#));
        assert!(body.contains("offset = { 2, -3.5 },"));
        let doc = crate::block::splice_with("-- mine\n", &body, &MARKERS).unwrap();
        assert!(doc.starts_with("-- mine\n\n-- >>> HyprCustard look"));
        assert_eq!(read(&doc).unwrap(), look);
    }

    #[test]
    fn the_look_block_and_the_shade_block_do_not_disturb_each_other() {
        let doc = crate::block::splice("-- mine\n", "-- shade body\n").unwrap();
        let doc = crate::block::splice_with(&doc, "-- look body\n", &MARKERS).unwrap();
        let doc = crate::block::splice(&doc, "-- shade body 2\n").unwrap();
        assert!(doc.contains("-- shade body 2\n"));
        assert!(doc.contains("-- look body\n"));
        let doc = crate::block::remove_with(&doc, &MARKERS).unwrap();
        assert!(!doc.contains("look body"));
        assert!(doc.contains("-- shade body 2\n"));
        assert_eq!(read(&doc).unwrap(), Look::default());
    }

    #[test]
    fn live_answers_are_coerced_to_each_kind() {
        let text = "general.gaps_in s 2 2 2 2\n\
                    general.border_size i 0\n\
                    general.col.active_border g 0 ffebdbb2\n\
                    decoration.rounding_power f 3\n\
                    decoration.rounding i 6\n\
                    decoration.dim_inactive b true\n\
                    decoration.shadow.color g 0 661d1d1d\n\
                    decoration.shadow.offset v 0 0\n\
                    decoration.blur.noise f 0.08\n\
                    not.an.option i 3\n\
                    decoration.blur.size g nonsense";
        let live = parse_live(text);
        assert_eq!(live["general.gaps_in"], LookValue::Sides([2; 4]));
        assert_eq!(live["general.border_size"], LookValue::Int(0));
        assert_eq!(
            live["general.col.active_border"],
            LookValue::Gradient { colors: vec!["#ffebdbb2".into()], angle: 0.0 }
        );
        assert_eq!(live["decoration.rounding_power"], LookValue::Float(3.0));
        assert_eq!(live["decoration.dim_inactive"], LookValue::Bool(true));
        assert_eq!(live["decoration.shadow.color"], LookValue::Color("#661d1d1d".into()));
        assert_eq!(live["decoration.shadow.offset"], LookValue::Vec2([0.0, 0.0]));
        assert!(!live.contains_key("not.an.option"));
        assert!(!live.contains_key("decoration.blur.size"));
    }

    #[test]
    fn lua_errors_lose_the_echoed_chunk() {
        let raw = "error: return hl.config({ decoration = { nope = 1 } });:1: unknown config key \
                   'decoration.nope'";
        assert_eq!(clean_lua_error(raw), "unknown config key 'decoration.nope'");
    }

    #[test]
    fn reported_floats_count_as_the_same() {
        assert!(LookValue::Float(0.08).same_as(&LookValue::Float(0.079999998)));
        assert!(!LookValue::Float(0.08).same_as(&LookValue::Float(0.09)));
        // A weight set by name comes back as its number.
        assert!(LookValue::Text("bold".into()).same_as(&LookValue::Text("700".into())));
        assert!(!LookValue::Text("bold".into()).same_as(&LookValue::Text("400".into())));
        assert!(!LookValue::Text("Sans".into()).same_as(&LookValue::Text("Serif".into())));
    }
}
