//! Which kinds of input device are connected, so the Input page shows the
//! touchpad, touchscreen and tablet settings only to someone who has one.
//!
//! Hyprland lists tablets and touchscreens itself, but files a touchpad
//! with the mice. udev says what each is: its database under
//! `/run/udev/data` holds an `ID_INPUT_TOUCHPAD=1` line for a touchpad's
//! event device, readable by anyone. Both are asked; either is enough.

use std::path::Path;

/// The kinds of device found.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Present {
    /// A touchpad.
    pub touchpad: bool,
    /// A drawing tablet.
    pub tablet: bool,
    /// A touchscreen.
    pub touch: bool,
}

impl Present {
    /// Whether a kind is there, by [`crate::look::Group::device`]'s names.
    pub fn has(&self, kind: &str) -> bool {
        match kind {
            "touchpad" => self.touchpad,
            "tablet" => self.tablet,
            "touch" => self.touch,
            _ => true,
        }
    }

    /// Every kind, for a preview or a test.
    pub fn all() -> Self {
        Present { touchpad: true, tablet: true, touch: true }
    }
}

/// What is connected now: udev's database, and Hyprland's list when it is
/// running.
///
/// `hyprland` is what `hyprctl -j devices` says, or nothing when it is not
/// running.
pub fn detect(hyprland: &str) -> Present {
    let mut p = from_udev(Path::new("/run/udev/data"));
    let found = from_hyprland(hyprland);
    p.tablet |= found.tablet;
    p.touch |= found.touch;
    p
}

/// From udev's database: the `c13:*` entries are input devices.
pub fn from_udev(dir: &Path) -> Present {
    let mut p = Present::default();
    let Ok(entries) = std::fs::read_dir(dir) else { return p };
    for e in entries.flatten() {
        if !e.file_name().to_string_lossy().starts_with("c13:") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(e.path()) else { continue };
        for line in text.lines() {
            match line {
                "E:ID_INPUT_TOUCHPAD=1" => p.touchpad = true,
                "E:ID_INPUT_TABLET=1" => p.tablet = true,
                "E:ID_INPUT_TOUCHSCREEN=1" => p.touch = true,
                _ => {}
            }
        }
    }
    p
}

/// From `hyprctl -j devices`: its `tablets` and `touch` lists.
pub fn from_hyprland(json: &str) -> Present {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let any = |k: &str| v.get(k).and_then(|l| l.as_array()).is_some_and(|l| !l.is_empty());
    Present { touchpad: false, tablet: any("tablets"), touch: any("touch") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn udev_says_which_is_a_touchpad() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("c13:64"), "E:ID_INPUT=1\nE:ID_INPUT_MOUSE=1\n").unwrap();
        assert_eq!(from_udev(dir.path()), Present::default());
        std::fs::write(dir.path().join("c13:70"), "E:ID_INPUT=1\nE:ID_INPUT_TOUCHPAD=1\n").unwrap();
        // Not an input device: ignored whatever it says.
        std::fs::write(dir.path().join("c189:3"), "E:ID_INPUT_TABLET=1\n").unwrap();
        assert_eq!(from_udev(dir.path()), Present { touchpad: true, ..Present::default() });
        assert_eq!(from_udev(&dir.path().join("missing")), Present::default());
    }

    #[test]
    fn hyprland_lists_tablets_and_touchscreens() {
        let none =
            r#"{"mice":[{"name":"m"}],"keyboards":[],"tablets":[],"touch":[],"switches":[]}"#;
        assert_eq!(from_hyprland(none), Present::default());
        let some = r#"{"tablets":[{"name":"wacom"}],"touch":[{"name":"elan"}]}"#;
        assert_eq!(from_hyprland(some), Present { touchpad: false, tablet: true, touch: true });
        assert_eq!(from_hyprland("not json"), Present::default());
    }
}
