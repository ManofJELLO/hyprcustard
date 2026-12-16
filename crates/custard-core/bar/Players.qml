pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Services.Mpris

// The player the bar shows and its keys work: the one the Bar page names,
// else one that is playing, else any.
Singleton {
    readonly property var current: {
        const all = Mpris.players.values;
        const want = Config.player.toLowerCase();
        if (want !== "") {
            const named = all.find(p => (p.identity ?? "").toLowerCase().includes(want)
                                        || (p.dbusName ?? "").toLowerCase().includes(want));
            if (named) return named;
        }
        return all.find(p => p.isPlaying) ?? all[0] ?? null;
    }
}
