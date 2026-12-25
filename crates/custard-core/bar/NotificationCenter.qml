import QtQuick
import Quickshell
import Quickshell.Services.Notifications

// The bar's notifications: the server apps send them to, the popups, and
// the list of what has come in. Turned on on hyprcustard's Bar page; only
// one program can serve notifications, so the page hands them over from
// dunst, mako and the like.
//
// Nothing moves under the pointer. A popup keeps its place until it goes:
// new ones take the first free place or go after the last, and one that
// goes leaves its place empty while any after it is still up. While the
// pointer is over the popups, none of them times out.
Scope {
    id: center

    readonly property bool on: Config.notifications
    readonly property var server: loader.item
    // What has come in and not been dismissed, newest first.
    readonly property var history: server ? server.trackedNotifications.values.slice().reverse() : []
    readonly property int count: history.length
    property bool dnd: false
    // When each came in, by id.
    property var times: ({})
    // The popups: a notification and when it goes, or null for a free place.
    property var stack: []
    property bool hovered: false
    // The screen the popups are on, kept while any is up.
    property var popupScreen: null

    signal arrived()

    // The popups' card: its inner height is the same for every one, so a
    // free place fits the next.
    readonly property int line: Math.round(Theme.fontSize * 1.45)
    readonly property int cardPad: 12
    readonly property int cardHeight: cardPad * 2 + Math.round(Theme.fontSize * 1.35) + line + 3 * line + 6

    LazyLoader {
        id: loader
        active: center.on
        component: NotificationServer {
            keepOnReload: true
            // Another daemon may serve by now: the bus starts dunst for a
            // notification sent before the bar is up. This server takes over
            // once that one is stopped.
            Component.onCompleted: Quickshell.execDetached(Config.watch(["--take-notifications"]))
            bodySupported: true
            bodyMarkupSupported: true
            bodyHyperlinksSupported: true
            actionsSupported: true
            imageSupported: true
            persistenceSupported: true
            onNotification: n => {
                n.tracked = true;
                // One sent again in place of an earlier one, such as a
                // progress or volume update, makes no sound.
                const fresh = center.times[n.id] === undefined;
                center.show(n);
                center.arrived();
                if (fresh)
                    center.sound(n);
            }
        }
    }

    // How long a popup stays, in ms; Infinity for until it is dismissed.
    function lifetime(n) {
        if (n.urgency === NotificationUrgency.Critical)
            return Infinity;
        let t = n.expireTimeout;
        if (t > 0) {
            // Seconds, as Quickshell gives it; a value in the thousands
            // is milliseconds after all.
            return t >= 1000 ? t : t * 1000;
        }
        return t === 0 ? Infinity : Config.notifyTimeout * 1000;
    }

    // When the click last played, so a burst plays it once.
    property real soundAt: 0

    // The bar's click, if it is on, unless do not disturb holds the
    // notification back or its app asks for quiet.
    function sound(n) {
        if (!Config.notifySound || Config.notifyPlayer === "")
            return;
        if (center.dnd && n.urgency !== NotificationUrgency.Critical)
            return;
        const hints = n.hints || {};
        if (hints["suppress-sound"] === true)
            return;
        const now = Date.now();
        if (now - center.soundAt < 250)
            return;
        center.soundAt = now;
        Quickshell.execDetached([Config.notifyPlayer, Quickshell.shellPath("notify-click.wav")]);
    }

    function show(n) {
        const times = Object.assign({}, center.times);
        times[n.id] = Date.now();
        center.times = times;
        if (center.dnd && n.urgency !== NotificationUrgency.Critical)
            return;
        const stack = center.stack.slice();
        const until = Date.now() + lifetime(n);
        // Sent again in place of an earlier one: it stays where it is.
        const at = stack.findIndex(s => s && s.n === n);
        if (at >= 0) {
            stack[at] = { n: n, until: until };
        } else {
            if (stack.every(s => s === null))
                center.popupScreen = Config.menuScreen();
            const free = stack.indexOf(null);
            if (free >= 0)
                stack[free] = { n: n, until: until };
            else if (stack.length < Config.notifyMax)
                stack.push({ n: n, until: until });
            else
                return; // the list has it
        }
        center.stack = stack;
    }

    // `stack` without the free places after its last popup.
    function trimmed(stack) {
        const out = stack.slice();
        while (out.length > 0 && out[out.length - 1] === null)
            out.pop();
        return out;
    }

    // Take `n`'s popup down; it stays in the list. A popup whose
    // notification is gone (closed by its app) goes too.
    function hide(n) {
        center.stack = trimmed(center.stack.map(s => s && s.n && s.n !== n ? s : null));
    }

    function dismiss(n) {
        hide(n);
        if (n)
            n.dismiss();
    }

    function clear() {
        center.stack = [];
        for (const n of center.history)
            n.dismiss();
    }

    function toggleDnd() {
        center.dnd = !center.dnd;
        if (center.dnd)
            center.stack = trimmed(center.stack.map(s => s && s.n && s.n.urgency === NotificationUrgency.Critical
                                                         ? s : null));
    }

    function tick() {
        if (center.hovered)
            return;
        const now = Date.now();
        for (const s of center.stack) {
            if (s && !s.n) {
                center.hide(null);
            } else if (s && s.until <= now) {
                // A transient one is not kept in the list.
                if (s.n.transient)
                    s.n.expire();
                center.hide(s.n);
            }
        }
    }

    // The pointer has left the popups: each gets at least two more seconds.
    onHoveredChanged: {
        if (center.hovered)
            return;
        const soon = Date.now() + 2000;
        center.stack = center.stack.map(s => s && s.until < soon ? { n: s.n, until: soon } : s);
    }

    Timer {
        interval: 250
        repeat: true
        running: center.stack.some(s => s && s.until !== Infinity)
        onTriggered: center.tick()
    }

    NotificationPopups { center: center }
    NotificationPanel { id: panel; center: center }

    function togglePanel() {
        panel.toggle();
    }
    function openPanel() {
        panel.show();
    }
    function closePanel() {
        panel.hide();
    }
    // The panel with its hotkeys unfolded.
    function toggleHotkeys() {
        if (panel.open && panel.keysShown)
            panel.hide();
        else
            panel.showKeys();
    }
    function openHotkeys() {
        panel.showKeys();
    }
}
