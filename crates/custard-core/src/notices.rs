//! Things worth saying once, above the pages, when the app opens: a
//! Hyprland newer than the one the app was tested with, and a config that
//! comes from a pre-built setup with its own tools for Hyprland's look.
//!
//! Each has an id. Closed, it is remembered in the settings and not shown
//! again; the Hyprland one's id holds the version, so the next one is said
//! once too.

use serde::Serialize;

/// The newest Hyprland this hyprcustard was tested against, live. Raise it
/// after running the live tests (`make live`) against a newer one.
pub const TESTED: (u32, u32) = (0, 57);

/// One thing to say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    /// What closing it remembers.
    pub id: String,
    /// Its heading.
    pub title: String,
    /// What it says.
    pub text: String,
}

/// Pre-built setups that set up and theme Hyprland themselves: a word
/// their configs use throughout, their name, and the notice's id.
const PREBUILT: [(&str, &str, &str); 6] = [
    ("omarchy", "Omarchy", "omarchy"),
    ("hyde-shell", "HyDE", "hyde"),
    ("illogical-impulse", "end-4's dots (illogical-impulse)", "end-4"),
    ("ml4w", "ML4W", "ml4w"),
    ("caelestia", "Caelestia", "caelestia"),
    ("jakoolit", "JaKooLit's dots", "jakoolit"),
];

/// The notices for a Hyprland at `version` (when one is running) and a
/// config whose files hold `config`, all of them together.
pub fn find(version: Option<(u32, u32)>, config: &str) -> Vec<Notice> {
    let mut out = Vec::new();
    if let Some((major, minor)) = version.filter(|v| *v > TESTED) {
        let (tm, tn) = TESTED;
        out.push(Notice {
            id: format!("hyprland-{major}.{minor}"),
            title: format!("Hyprland {major}.{minor} is newer than this app knows"),
            text: format!(
                "This hyprcustard was tested with Hyprland {tm}.{tn}. Hyprland often renames or \
                 drops settings between versions, so a setting here may not take effect, or \
                 Hyprland may report a config error after a save. An update of hyprcustard may \
                 already be out. If something is wrong, Settings has the details to send in a \
                 report, and Take hyprcustard out there undoes everything it wrote."
            ),
        });
    }
    if let Some((name, id)) = prebuilt(config) {
        out.push(Notice {
            id: format!("prebuilt-{id}"),
            title: format!("Your config comes from {name}"),
            text: format!(
                "{name} sets up and themes Hyprland itself, with tools of its own for it. \
                 hyprcustard can still change things here, but {name}'s tools may set them back, \
                 and the two can disagree about a setting. hyprcustard is made for Hyprland set \
                 up by hand: from Hyprland's example config, or your own Lua."
            ),
        });
    }
    out
}

/// The pre-built setup `config` comes from, if its word is in it more than
/// once: a single mention may be a credit in a comment.
fn prebuilt(config: &str) -> Option<(&'static str, &'static str)> {
    let lower = config.to_lowercase();
    PREBUILT
        .iter()
        .find(|(word, ..)| lower.matches(word).count() >= 2)
        .map(|(_, name, id)| (*name, *id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_hyprland_is_said_once_per_version() {
        assert!(find(Some(TESTED), "").is_empty());
        assert!(find(Some((0, 56)), "").is_empty(), "older is the setup note's to say");
        assert!(find(None, "").is_empty());
        let n = find(Some((TESTED.0, TESTED.1 + 1)), "");
        assert_eq!(n.len(), 1);
        assert_eq!(n[0].id, format!("hyprland-{}.{}", TESTED.0, TESTED.1 + 1));
        assert!(n[0].text.contains(&format!("{}.{}", TESTED.0, TESTED.1)));
    }

    #[test]
    fn a_prebuilt_setup_is_named_and_a_passing_credit_is_not() {
        let omarchy = "local omarchy_path = os.getenv(\"HOME\") .. \"/.local/share/omarchy\"\n\
                       dofile(omarchy_path .. \"/default/hypr/look.lua\")\n";
        let n = find(None, omarchy);
        assert_eq!(n.len(), 1, "{n:?}");
        assert_eq!(
            (n[0].id.as_str(), n[0].title.as_str()),
            ("prebuilt-omarchy", "Your config comes from Omarchy")
        );
        assert!(find(None, "-- colors borrowed from HyDE's\n").is_empty());
        assert!(find(None, "hl.config({ general = { gaps_in = 5 } })\n").is_empty());
        let end4 = "-- illogical-impulse\nrequire(\"illogical-impulse.keys\")\n";
        assert_eq!(find(None, end4)[0].id, "prebuilt-end-4");
    }
}
