//! Windows floating at a size that can be worked with.
//!
//! Hyprland floats a window at the size it opened with. For one that opened
//! tiled that is its tile's size, ten pixels larger so the switch shows: a
//! lone window comes out larger than the screen, its title bar and corners
//! behind the bar or past the edge, with only the keyboard's drag to get at
//! it. No option of Hyprland's changes that size.
//!
//! So the look block can carry a little Lua that answers Hyprland's own
//! events, whichever way a window is floated: a key, the title bar's button,
//! or an app. The first time, a window gets 85% of its tile, in the same
//! place; after that the size it was last given, and a new window of the
//! same app gets that one too. Either way it is kept on screen, with room
//! for its title bar. A size set along with the floating, as a key can do,
//! is left alone, and so is a window being dragged out of the tiles.
//!
//! It keeps the sizes itself, not by Hyprland's `persistent_size` rule,
//! which goes by the title too and takes a fullscreen window's size for its
//! floating one. They last until logging out: a file in the session's
//! runtime folder carries them over a reload, which starts Lua afresh.
//!
//! It is an option like the others in [`crate::look::OPTIONS`], but not one
//! Hyprland knows, so it is written and read here.

use crate::look::LookValue;

/// The option's key in the look block.
pub const KEY: &str = "hyprcustard.usable_floats";

/// Lua answering whether it is running.
pub const RUNNING: &str = "hyprcustard_floats ~= nil";

/// The Lua that puts it to work. Run again, it starts over. Not a comment
/// first: `hyprctl eval` takes one for an option of its own.
const START: &str = include_str!("floats.lua");

/// And the Lua that stops it.
const STOP: &str = "if hyprcustard_floats then hyprcustard_floats.stop() end\n";

/// The option set to `value`, as Lua.
pub fn lua(value: &LookValue) -> &'static str {
    if *value == LookValue::Bool(true) {
        START
    } else {
        STOP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hyprctl_does_not_take_it_for_an_option() {
        for on in [true, false] {
            assert!(!lua(&LookValue::Bool(on)).trim_start().starts_with('-'));
        }
    }
}
