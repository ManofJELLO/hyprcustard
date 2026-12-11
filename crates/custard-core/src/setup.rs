//! Whether the user's Hyprland setup is one this app can write to.
//!
//! Hyprland 0.57 reads only `hyprland.lua`: a `hyprland.conf` is read as
//! Lua, fails on its first setting, and Hyprland runs on its defaults.
//! Before 0.57 it reads only `hyprland.conf`. So the app must never create
//! `hyprland.lua` from nothing: a file holding only the app's blocks would be
//! the whole config the day Hyprland finds it, with no keybinds, no
//! terminal, no way out. Writing into a file that exists is fine; a missing
//! one is something to explain, and to offer Hyprland's own example for.

use std::path::Path;

use serde_json::{json, Value};

use crate::error::{Error, Result};

/// The first Hyprland that reads a Lua config.
pub const FIRST_LUA: (u32, u32) = (0, 57);

/// The example config Hyprland ships, with its keybinds: a start for someone
/// with no `hyprland.lua` yet.
pub const EXAMPLE: &str = "/usr/share/hypr/hyprland.lua";

/// What the app found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setup {
    /// The config is there, and the Hyprland running (if any) reads Lua.
    Ready,
    /// The Hyprland running is older than 0.57, so it reads `hyprland.conf`
    /// and nothing the app writes.
    Old,
    /// No `hyprland.lua`, but a `hyprland.conf` beside it: a config from
    /// before 0.57, not rewritten in Lua yet.
    ConfOnly,
    /// No config at all where the app looks.
    Missing,
    /// The config is there but cannot be written: in the Nix store (Home
    /// Manager or NixOS), or read-only to this user. Changes still show
    /// live; nothing is saved into it.
    ReadOnly,
}

impl Setup {
    /// Its name for the page.
    pub fn name(self) -> &'static str {
        match self {
            Setup::Ready => "ready",
            Setup::Old => "old",
            Setup::ConfOnly => "conf",
            Setup::Missing => "missing",
            Setup::ReadOnly => "readonly",
        }
    }
}

/// `major.minor` out of `hyprctl version -j`.
pub fn version_of(json: &str) -> Option<(u32, u32)> {
    let v: Value = serde_json::from_str(json).ok()?;
    let text = v["version"].as_str().or_else(|| v["tag"].as_str())?;
    let mut parts = text.trim_start_matches('v').split(['.', '-']);
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    Some((major, minor))
}

/// The running Hyprland's version, when one is running and says.
pub fn running_version() -> Option<(u32, u32)> {
    crate::hyprctl::run_args(&["version", "-j"]).ok().and_then(|j| version_of(&j))
}

/// Judge the config at `path`, with the running Hyprland's version if known.
pub fn check(path: &Path, version: Option<(u32, u32)>) -> Setup {
    if version.is_some_and(|v| v < FIRST_LUA) {
        Setup::Old
    } else if path.exists() && crate::paths::unwritable(path).is_some() {
        Setup::ReadOnly
    } else if path.exists() {
        Setup::Ready
    } else if path.with_file_name("hyprland.conf").exists() {
        Setup::ConfOnly
    } else {
        Setup::Missing
    }
}

/// The page's view of it.
pub fn view(path: &Path, version: Option<(u32, u32)>) -> Value {
    let state = check(path, version);
    json!({
        "state": state.name(),
        "path": crate::paths::contract(path),
        "version": version.map(|(a, b)| format!("{a}.{b}")),
        "nix": crate::paths::unwritable(path) == Some(crate::paths::Unwritable::Nix),
        // Only where it would be read: not under an older Hyprland.
        "example": matches!(state, Setup::ConfOnly | Setup::Missing) && Path::new(EXAMPLE).is_file(),
    })
}

/// An error unless there is a config at `path` to write into: the app adds
/// to a config, it never makes one up.
pub fn require(path: &Path) -> Result<()> {
    if path.exists() {
        // A read-only config is refused here, before anything else is
        // written, with the same words as a refused write.
        if let Some(why) = crate::paths::unwritable(path) {
            return Err(crate::paths::refused(path, why));
        }
        Ok(())
    } else {
        Err(Error::other(format!(
            "There is no Hyprland config at {} yet, so nothing was written: a file with only \
             this app's settings in it would leave Hyprland without your keybinds. See the note \
             at the top of the window",
            crate::paths::contract(path)
        )))
    }
}

/// Start a config from Hyprland's example, at `path`, which must not exist.
pub fn start_from_example(path: &Path, example: &Path) -> Result<()> {
    if path.exists() {
        return Err(Error::other(format!(
            "{} is already there; it was left alone",
            crate::paths::contract(path)
        )));
    }
    let text = crate::paths::read_to_string(example)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    crate::paths::write_atomic(path, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_read_from_hyprctl() {
        assert_eq!(version_of(r#"{"version": "0.57.2", "tag": "v0.57.2"}"#), Some((0, 57)));
        // Older ones may only have the tag, with a suffix.
        assert_eq!(version_of(r#"{"tag": "v0.45.2-b"}"#), Some((0, 45)));
        assert_eq!(version_of("not json"), None);
    }

    #[test]
    fn a_missing_lua_config_is_told_apart_from_an_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let lua = dir.path().join("hyprland.lua");
        assert_eq!(check(&lua, Some((0, 57))), Setup::Missing);
        assert_eq!(check(&lua, None), Setup::Missing);
        std::fs::write(dir.path().join("hyprland.conf"), "general {}\n").unwrap();
        assert_eq!(check(&lua, Some((0, 57))), Setup::ConfOnly);
        // Before 0.57, the conf is right and nothing the app writes is read.
        assert_eq!(check(&lua, Some((0, 54))), Setup::Old);
        std::fs::write(&lua, "-- mine\n").unwrap();
        assert_eq!(check(&lua, Some((0, 58))), Setup::Ready);
        assert_eq!(check(&lua, Some((1, 0))), Setup::Ready);
    }

    #[test]
    fn a_read_only_config_is_its_own_state_and_refused_plainly() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let lua = dir.path().join("hyprland.lua");
        std::fs::write(&lua, "-- mine\n").unwrap();
        std::fs::set_permissions(&lua, std::fs::Permissions::from_mode(0o444)).unwrap();
        assert_eq!(check(&lua, Some((0, 57))), Setup::ReadOnly);
        assert_eq!(view(&lua, None)["state"], "readonly");
        assert_eq!(view(&lua, None)["example"], false);
        let e = require(&lua).unwrap_err().to_string();
        assert!(e.contains("is read-only"), "{e}");
        assert_eq!(std::fs::read_to_string(&lua).unwrap(), "-- mine\n");
    }

    #[test]
    fn nothing_is_written_where_there_is_no_config() {
        let dir = tempfile::tempdir().unwrap();
        let lua = dir.path().join("hypr/hyprland.lua");
        assert!(require(&lua).is_err());
        let example = dir.path().join("example.lua");
        std::fs::write(&example, "hl.bind('SUPER + Q', hl.dsp.exec_cmd('kitty'))\n").unwrap();
        start_from_example(&lua, &example).unwrap();
        assert!(require(&lua).is_ok());
        assert!(std::fs::read_to_string(&lua).unwrap().contains("kitty"));
        // A second time leaves the config alone.
        std::fs::write(&lua, "-- theirs now\n").unwrap();
        assert!(start_from_example(&lua, &example).is_err());
        assert_eq!(std::fs::read_to_string(&lua).unwrap(), "-- theirs now\n");
    }
}
