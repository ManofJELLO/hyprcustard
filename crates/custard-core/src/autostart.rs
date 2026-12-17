//! The start at login older versions offered, which opened hyprcustard hidden
//! in the tray.
//!
//! Up to 0.35 the Settings page could add a managed block to the Hyprland
//! config that ran `hyprcustard --tray`. There is no tray icon any more, so
//! the block is only recognized, to be taken out again.

use crate::block::{self, Markers};
use crate::error::Result;

/// The block's markers.
pub const MARKERS: Markers = Markers {
    begin: "-- >>> HyprCustard autostart (managed by hyprcustard) >>>",
    end: "-- <<< HyprCustard autostart (managed by hyprcustard) <<<",
    name: "HyprCustard autostart",
};

/// Whether the config still has the block.
pub fn present(text: &str) -> bool {
    matches!(block::split_with(text, &MARKERS), Ok(Some(_)))
}

/// The config without the block, the rest of it as it was.
pub fn remove(text: &str) -> Result<String> {
    block::remove_with(text, &MARKERS)
}

/// `text` with the block as older versions wrote it.
#[cfg(test)]
pub(crate) fn old_block(text: &str) -> String {
    const BODY: &str = "\
-- Starts hyprcustard in the tray at login. Turn it off on hyprcustard's
-- Settings page.
hl.on(\"hyprland.start\", function()
    hl.exec_cmd(\"hyprcustard --tray\")
end)
";
    block::splice_with(text, BODY, &MARKERS).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_the_block_out_leaves_the_config_as_it_was() {
        let mine = "hl.config({ general = { gaps_in = 4 } })\n";
        let old = old_block(mine);
        assert!(present(&old) && !present(mine));
        assert_eq!(remove(&old).unwrap(), mine);
        assert_eq!(remove(mine).unwrap(), mine);
    }
}
