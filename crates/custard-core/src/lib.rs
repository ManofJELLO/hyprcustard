//! The engine behind hyprcustard.
//!
//! This crate knows nothing about Qt or any other toolkit. It reads and writes
//! the managed block in `hyprland.lua`, reads and edits `.glsl` files, talks to
//! `hyprctl`, and exposes the whole thing as [`session::Session`] — one JSON
//! state document and one command entry point.
//!
//! ```no_run
//! use custard_core::session::Session;
//! use serde_json::json;
//!
//! let mut s = Session::load();
//! s.command("rule.add", &json!({ "class": "kitty" })).unwrap();
//! let id = s.config.rules[0].id.clone();
//! s.command("rule.setTag", &json!({
//!     "id": id, "slot": "shader_inactive", "path": "/path/crt.glsl"
//! })).unwrap();
//! println!("{}", s.save().unwrap());
//! ```

#![deny(missing_docs)]
#![forbid(unsafe_code)]

pub mod autostart;
pub mod bar;
pub mod bar_keys;
pub mod block;
pub mod colors;
pub mod config_tree;
pub mod datetime;
pub mod default_apps;
pub mod desktop;
pub mod desktop_keys;
pub mod devices;
pub mod displays;
pub mod emit;
pub mod error;
pub mod floats;
pub mod fonts;
pub mod fsc;
pub mod hotkeys;
pub mod hypr_conf;
pub mod hyprctl;
pub mod hyprpm;
pub mod icons;
pub mod idle;
pub mod import;
pub mod input_devices;
pub mod keyring;
pub mod lock;
pub mod login_apps;
pub mod look;
pub mod marks;
pub mod model;
pub mod motion;
pub mod night_light;
pub mod notices;
pub mod notify;
pub mod paths;
pub mod preset;
pub mod preview;
pub mod procs;
pub mod rules;
pub mod session;
pub mod settings;
pub mod setup;
pub mod shader;
pub mod sound;
pub mod theirs;
pub mod theme;
pub mod titlebars;
pub mod toolkit_themes;
pub mod uninstall;
pub mod uwsm;
pub mod walls;
pub mod xkb;

// Holds the styles' numbers the same in the window, the bar and Qt; written
// by `make style-spec`.
#[cfg(test)]
mod style_spec;
// Run by `make upstream-check` before a release.
#[cfg(test)]
mod upstream;

pub use error::{Error, Result};
pub use session::Session;

/// The app's version, as the UI should show it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
