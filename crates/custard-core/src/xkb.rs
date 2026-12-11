//! Keyboard layouts, as the system's XKB rules list them, and the three
//! keyboard settings Hyprland takes them in.
//!
//! Nothing is built in: the list is `/usr/share/X11/xkb/rules/evdev.lst`,
//! the one xkbcommon itself reads, so it holds exactly the layouts this
//! machine can load. Without it the page falls back to plain text.
//!
//! Hyprland takes several layouts as parallel comma lists, `kb_layout =
//! "us,de"` with `kb_variant = ",nodeadkeys"`, and every option in one more
//! list, `kb_options = "grp:alt_shift_toggle,caps:escape"`. The page edits
//! those options as three choices — the key that switches layouts, what Caps
//! Lock does, and the Compose key — and keeps any others as they were.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Where the list is.
const LISTS: [&str; 2] =
    ["/usr/share/X11/xkb/rules/evdev.lst", "/usr/share/X11/xkb/rules/base.lst"];

/// Where each layout's keymap is, by its code.
const SYMBOLS: &str = "/usr/share/X11/xkb/symbols";

/// One entry: what goes in the config, and what it is called.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    /// `us`, `nodeadkeys`, `caps:escape`.
    pub code: String,
    /// "English (US)".
    pub name: String,
}

/// Everything the page offers.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Catalog {
    /// Every layout, by name.
    pub layouts: Vec<Entry>,
    /// Each layout's variants, by name.
    pub variants: BTreeMap<String, Vec<Entry>>,
    /// The options for a key that switches layouts.
    pub switch: Vec<Entry>,
    /// The options for what Caps Lock does.
    pub caps: Vec<Entry>,
    /// The options for the Compose key.
    pub compose: Vec<Entry>,
}

/// The system's list, read once.
pub fn catalog() -> &'static Catalog {
    static C: std::sync::OnceLock<Catalog> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        let mut c = LISTS
            .iter()
            .find_map(|p| std::fs::read_to_string(Path::new(p)).ok())
            .map(|t| parse(&t))
            .unwrap_or_default();
        // Only layouts there is a keymap for: the list can name one with no
        // file behind it, which would fail to load.
        let symbols = Path::new(SYMBOLS);
        if symbols.is_dir() {
            c.layouts.retain(|l| symbols.join(&l.code).is_file());
        }
        c
    })
}

/// Read an `.lst` file: sections headed `! layout`, `! variant`, `! option`,
/// each line a code, spaces, and a name. A variant's name starts with its
/// layout, `de: German (no dead keys)`.
pub fn parse(text: &str) -> Catalog {
    let mut c = Catalog::default();
    let mut section = "";
    for line in text.lines() {
        if let Some(s) = line.strip_prefix('!') {
            section = match s.trim() {
                "layout" => "layout",
                "variant" => "variant",
                "option" => "option",
                _ => "",
            };
            continue;
        }
        let line = line.trim();
        let Some((code, name)) = line.split_once(char::is_whitespace) else { continue };
        let (code, name) = (code.to_string(), name.trim().to_string());
        match section {
            // `custom`, "A user-defined custom Layout", is a slot for one's
            // own keymap, usually empty.
            "layout" if code == "custom" => {}
            "layout" => c.layouts.push(Entry { code, name }),
            "variant" => {
                if let Some((layout, name)) = name.split_once(": ") {
                    c.variants
                        .entry(layout.to_string())
                        .or_default()
                        .push(Entry { code, name: name.to_string() });
                }
            }
            "option" => {
                let list = if code.starts_with("grp:") && code.contains("toggle") {
                    &mut c.switch
                } else if is_caps(&code) {
                    &mut c.caps
                } else if code.starts_with("compose:") {
                    &mut c.compose
                } else {
                    continue;
                };
                list.push(Entry { code, name });
            }
            _ => {}
        }
    }
    c.layouts.sort_by_key(|e| e.name.to_lowercase());
    for v in c.variants.values_mut() {
        v.sort_by_key(|e| e.name.to_lowercase());
    }
    c
}

fn is_caps(code: &str) -> bool {
    code.starts_with("caps:") || matches!(code, "ctrl:nocaps" | "ctrl:swapcaps")
}

/// One layout in use, and its variant ("" for the standard one).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// `us`.
    pub layout: String,
    /// `intl`, or "".
    #[serde(default)]
    pub variant: String,
}

/// The keyboard as the page shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Keyboard {
    /// In order: the first is the one at login.
    pub layouts: Vec<Layout>,
    /// The option switching layouts, or "".
    #[serde(default)]
    pub switch: String,
    /// The option for Caps Lock, or "".
    #[serde(default)]
    pub caps: String,
    /// The option for Compose, or "".
    #[serde(default)]
    pub compose: String,
    /// Any other options, as they were.
    #[serde(default)]
    pub other: Vec<String>,
}

fn list(s: &str) -> Vec<String> {
    s.split(',').map(|x| x.trim().to_string()).collect()
}

impl Keyboard {
    /// From Hyprland's three settings.
    pub fn from_settings(layout: &str, variant: &str, options: &str) -> Self {
        let variants = list(variant);
        let layouts = list(layout)
            .into_iter()
            .enumerate()
            .filter(|(_, l)| !l.is_empty())
            .map(|(i, l)| Layout {
                layout: l,
                variant: variants.get(i).cloned().unwrap_or_default(),
            })
            .collect();
        let mut k = Keyboard {
            layouts,
            switch: String::new(),
            caps: String::new(),
            compose: String::new(),
            other: Vec::new(),
        };
        for o in list(options).into_iter().filter(|o| !o.is_empty()) {
            if o.starts_with("grp:") && o.contains("toggle") && k.switch.is_empty() {
                k.switch = o;
            } else if is_caps(&o) && k.caps.is_empty() {
                k.caps = o;
            } else if o.starts_with("compose:") && k.compose.is_empty() {
                k.compose = o;
            } else {
                k.other.push(o);
            }
        }
        k
    }

    /// Back into the three: `kb_layout`, `kb_variant`, `kb_options`, the
    /// options as a fresh list. Changing a config the user wrote, the page
    /// uses [`Keyboard::options_after`] instead, which keeps theirs.
    pub fn settings(&self) -> (String, String, String) {
        let layout = self.layouts.iter().map(|l| l.layout.as_str()).collect::<Vec<_>>().join(",");
        let variant = if self.layouts.iter().all(|l| l.variant.is_empty()) {
            String::new()
        } else {
            self.layouts.iter().map(|l| l.variant.as_str()).collect::<Vec<_>>().join(",")
        };
        let mut options: Vec<&str> = Vec::new();
        // Switching means nothing with one layout.
        if self.layouts.len() > 1 && !self.switch.is_empty() {
            options.push(&self.switch);
        }
        for o in [&self.caps, &self.compose] {
            if !o.is_empty() {
                options.push(o);
            }
        }
        options.extend(self.other.iter().map(String::as_str));
        (layout, variant, options.join(","))
    }

    /// `kb_options` after the page changed `before` into `self`, from the
    /// text `original` it read `before` from: unchanged, it is `original`
    /// as written, and otherwise only the switch, Caps Lock or Compose entry
    /// that changed is replaced, removed or added, the rest kept in place.
    pub fn options_after(&self, original: &str, before: &Keyboard) -> String {
        let pairs = [
            (&before.switch, &self.switch),
            (&before.caps, &self.caps),
            (&before.compose, &self.compose),
        ];
        if pairs.iter().all(|(a, b)| a == b) {
            return original.to_string();
        }
        let mut list: Vec<String> = list(original).into_iter().filter(|o| !o.is_empty()).collect();
        for (old, new) in pairs {
            if old == new {
                continue;
            }
            match list.iter().position(|o| o == old).filter(|_| !old.is_empty()) {
                Some(i) if new.is_empty() => {
                    list.remove(i);
                }
                Some(i) => list[i] = new.clone(),
                None if !new.is_empty() => list.push(new.clone()),
                None => {}
            }
        }
        list.join(",")
    }

    /// Whether every part is a name, so nothing odd reaches the config, and
    /// each layout and variant is one the system has, when it has a list.
    pub fn check(&self, catalog: &Catalog) -> Result<(), String> {
        if self.layouts.is_empty() {
            return Err("a keyboard needs at least one layout".into());
        }
        let plain = |s: &str| {
            s.chars().all(|c| {
                c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '+' | '(' | ')')
            })
        };
        for l in &self.layouts {
            if l.layout.is_empty() || !plain(&l.layout) || !plain(&l.variant) {
                return Err(format!("{:?} is not a layout name", l.layout));
            }
            if catalog.layouts.is_empty() {
                continue;
            }
            if !catalog.layouts.iter().any(|e| e.code == l.layout) {
                return Err(format!("this system has no keyboard layout {:?}", l.layout));
            }
            let known = catalog
                .variants
                .get(&l.layout)
                .is_some_and(|v| v.iter().any(|e| e.code == l.variant));
            if !l.variant.is_empty() && !known {
                return Err(format!("{} has no variant {:?}", l.layout, l.variant));
            }
        }
        for o in [&self.switch, &self.caps, &self.compose].into_iter().chain(&self.other) {
            if !plain(o) {
                return Err(format!("{o:?} is not a keyboard option"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LST: &str = "! model\n  pc105  Generic 105-key PC\n\n! layout\n  us  English (US)\n  de  German\n\n\
                       ! variant\n  intl  us: English (US, intl., with dead keys)\n  nodeadkeys  de: German (no dead keys)\n\n\
                       ! layout\n  custom  A user-defined custom Layout\n\n! option\n  grp                  Switching to another layout\n  grp:alt_shift_toggle Alt+Shift\n  \
                       grp:switch           Right Alt (while pressed)\n  caps:escape          Make Caps Lock an additional Esc\n  \
                       ctrl:nocaps          Caps Lock as Ctrl\n  compose:ralt         Right Alt\n  lv3:ralt_switch      Right Alt\n";

    #[test]
    fn the_list_is_read_by_section() {
        let c = parse(LST);
        // Sorted by name, and no `custom`.
        assert_eq!(c.layouts.iter().map(|e| e.code.as_str()).collect::<Vec<_>>(), ["us", "de"]);
        assert_eq!(
            c.variants["de"][0],
            Entry { code: "nodeadkeys".into(), name: "German (no dead keys)".into() }
        );
        assert_eq!(c.switch.len(), 1, "only the toggles: {:?}", c.switch);
        assert_eq!(
            c.caps.iter().map(|e| e.code.as_str()).collect::<Vec<_>>(),
            ["caps:escape", "ctrl:nocaps"]
        );
        assert_eq!(c.compose.len(), 1);
    }

    #[test]
    fn the_three_settings_round_trip() {
        let k = Keyboard::from_settings(
            "us,de",
            ",nodeadkeys",
            "grp:alt_shift_toggle,caps:escape,lv3:ralt_switch",
        );
        assert_eq!(k.layouts[1], Layout { layout: "de".into(), variant: "nodeadkeys".into() });
        assert_eq!(k.switch, "grp:alt_shift_toggle");
        assert_eq!(k.caps, "caps:escape");
        assert_eq!(k.other, ["lv3:ralt_switch"]);
        assert_eq!(
            k.settings(),
            (
                "us,de".into(),
                ",nodeadkeys".into(),
                "grp:alt_shift_toggle,caps:escape,lv3:ralt_switch".into()
            )
        );
        // One layout: no variants written, and no switching key.
        let one = Keyboard { layouts: vec![k.layouts[0].clone()], ..k.clone() };
        assert_eq!(one.settings(), ("us".into(), "".into(), "caps:escape,lv3:ralt_switch".into()));
        assert_eq!(Keyboard::from_settings("", "", "").layouts, []);
    }

    #[test]
    fn options_change_only_where_the_page_changed_them() {
        let original = "caps:escape, grp:alt_shift_toggle, lv3:ralt_switch";
        let before = Keyboard::from_settings("us", "", original);
        // One layout, nothing on the options changed: as written.
        let mut k = before.clone();
        k.layouts[0].variant = "intl".into();
        assert_eq!(k.options_after(original, &before), original);
        // Caps changed: in its place, the rest as they were.
        k.caps = "ctrl:nocaps".into();
        assert_eq!(
            k.options_after(original, &before),
            "ctrl:nocaps,grp:alt_shift_toggle,lv3:ralt_switch"
        );
        // Compose added at the end; the switch taken away.
        let mut k = before.clone();
        k.compose = "compose:ralt".into();
        k.switch = String::new();
        assert_eq!(k.options_after(original, &before), "caps:escape,lv3:ralt_switch,compose:ralt");
    }

    #[test]
    fn only_what_the_system_has_is_taken() {
        let c = parse(LST);
        let k = |l: &str, v: &str| Keyboard::from_settings(l, v, "");
        assert!(k("us,de", ",nodeadkeys").check(&c).is_ok());
        assert!(k("zz", "").check(&c).is_err());
        assert!(k("de", "intl").check(&c).is_err());
        assert!(k("us\"", "").check(&c).is_err());
        assert!(k("", "").check(&c).is_err());
        // With no list on the system, any plain name.
        assert!(k("zz", "").check(&Catalog::default()).is_ok());
    }
}
