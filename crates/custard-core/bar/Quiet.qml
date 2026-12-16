pragma Singleton

import QtQuick
import Quickshell

// For a moment after the volume is changed on the bar itself: the mark and
// its tooltip show the new level there, so the popup (LevelPopup) stays away.
Singleton {
    property double until: 0
    function now() { until = Date.now() + 500; }
}
