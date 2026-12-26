pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Hyprland
import Quickshell.Io

// The bar's settings, from bar.json, which hyprcustard's Bar page writes.
// The bar follows a change at once, without restarting.
Singleton {
    id: root

    property var values: ({})

    FileView {
        path: Quickshell.shellPath("bar.json")
        // Read before the first frame, so the bar never shows with defaults
        // and then jumps to its settings.
        blockLoading: true
        watchChanges: true
        onFileChanged: reload()
        onLoaded: {
            try {
                root.values = JSON.parse(text());
            } catch (e) {
                console.warn("bar.json could not be read: " + e);
            }
        }
    }

    function get(key, fallback) {
        const v = root.values[key];
        return v === undefined || v === null ? fallback : v;
    }

    readonly property var monitors: get("monitors", [])
    readonly property bool bottom: get("position", "top") === "bottom"
    readonly property int height: get("height", 36)
    readonly property int edgeMargin: get("edge_margin", 4)
    readonly property int sideMargin: get("side_margin", 0)
    readonly property int windowGap: get("window_gap", 0)
    readonly property real opacity: get("opacity", 1.0)
    readonly property string font: get("font", "")
    readonly property int fontSize: get("font_size", 11)
    readonly property bool glyphs: get("glyphs", true)
    // Neumorphic: raised and pressed-in shapes, like hyprcustard's window.
    readonly property bool neumorphic: get("style", "flat") === "neumorphic"
    // Neubrutalism: thick outlines and hard, offset shadows.
    readonly property bool brutal: get("style", "flat") === "neubrutalism"
    // Frosted acrylic: see-through sheets over the blurred desktop, with a
    // shadow cast straight down and a lit rim, like hyprcustard's window in
    // its acrylic style. The bar's opacity is how frosted a sheet is.
    readonly property bool acrylic: get("style", "flat") === "acrylic"
    // The launcher's caret drawn in the style (Caret.qml), as hyprcustard's
    // Settings asks for every text field.
    readonly property bool caret: get("caret", false)
    // Whether a Hyprland rule blurs behind the bar's layer
    // ("hyprcustard-bar", its tray menus and tooltips with it), behind the
    // launcher's, the power menu's and the panels' ("quickshell"), and
    // behind the notifications' ("notifications"). Then each window
    // names the region to blur, its cards, so their shadows are not blurred
    // whatever the rule's ignore_alpha. Without such a rule the region is
    // left empty: a region turns blur on by itself, and that is the rule's
    // to ask for.
    readonly property bool blur: get("blur", false)
    readonly property bool menuBlur: get("menu_blur", false)
    readonly property bool notifyBlur: get("notify_blur", false)
    // The styles that draw their shapes with Neu.qml.
    readonly property bool shaped: root.neumorphic || root.brutal || root.acrylic
    // "auto" keeps the color scheme's own light or dark; "light" and "dark"
    // ask for that one, which colors.json carries as well.
    readonly property string mode: get("mode", "auto")
    // Where the launcher and power menu open, and on which monitor ("" is
    // the focused one).
    readonly property string menuPosition: get("menu_position", "center")
    readonly property int menuMargin: get("menu_margin", 12)
    readonly property string menuMonitor: get("menu_monitor", "")
    readonly property int launcherWidth: get("launcher_width", 600)
    readonly property int launcherRows: get("launcher_rows", 8)
    readonly property bool launcherIcons: get("launcher_icons", true)
    // A grid of icons with their names under them, instead of a list.
    readonly property bool launcherGrid: get("launcher_layout", "list") === "grid"
    readonly property int launcherGridRows: get("launcher_grid_rows", 4)
    readonly property int launcherIconSize: get("launcher_icon_size", 48)
    readonly property var powerItems: get("power_items", ["lock", "logout", "suspend", "reboot", "shutdown"])
    readonly property bool powerColumn: get("power_layout", "row") === "column"
    readonly property bool powerIcons: get("power_icons", true)
    // The volume's drawing: the tiger, "orange" or "mono" (black and white),
    // or "boombox" or "boombox-mono".
    readonly property string volumeMark: get("volume_tiger", "orange")
    // The reading beside the notification mark: "cpu_temp", "gpu_temp",
    // "cpu", "memory", or "none".
    readonly property string stat: get("stat", "none")
    // Whether the volume and the brightness pop up when a key changes them.
    readonly property bool levelPopup: get("level_popup", true)
    // The screen edges a menu is held to: none is the middle of the screen,
    // one is the middle of that side, two a corner.
    readonly property bool menuTop: root.menuPosition.startsWith("top")
    readonly property bool menuBottom: root.menuPosition.startsWith("bottom")
    readonly property bool menuLeft: root.menuPosition.endsWith("left")
    readonly property bool menuRight: root.menuPosition.endsWith("right")

    // The screen a menu opens on: the one the Bar page names while it is
    // plugged in, else the focused one.
    function menuScreen() {
        const want = root.menuMonitor !== "" ? root.menuMonitor
                   : Hyprland.focusedMonitor ? Hyprland.focusedMonitor.name : "";
        return Quickshell.screens.find(s => s.name === want)
            ?? Quickshell.screens.find(s => Hyprland.focusedMonitor && s.name === Hyprland.focusedMonitor.name)
            ?? Quickshell.screens[0] ?? null;
    }
    readonly property var modules: get("modules", ["launcher", "clock", "workspaces", "window", "media",
                                                   "tray", "keyboard", "volume", "wireless", "battery",
                                                   "notifications"])
    readonly property string clockFormat: get("clock_format", "ddd MM/dd  h:mm AP")
    // Where recordings go, with ~ already expanded, and whether they have the
    // sound the computer plays.
    readonly property string recordings: get("recordings", (Quickshell.env("HOME") || "") + "/Videos/Recordings")
    readonly property bool recordAudio: get("record_audio", false)
    readonly property bool workspacesPerMonitor: get("workspaces_per_monitor", false)
    readonly property var workspaceLabels: get("workspace_labels", [])
    readonly property string player: get("player", "")
    readonly property string mixer: get("mixer", "")
    // Right-click on the volume opens the bar's sound panel; off, the mixer.
    readonly property bool soundPanel: get("sound_panel", true)
    // pw-dump and wpctl, for the sound panel's headphones or headset switch.
    readonly property bool profileTools: get("profile_tools", false)
    // pw-metadata and pw-dump, for its choice of device for each app.
    readonly property bool routeTools: get("route_tools", false)
    readonly property string bluetoothApp: get("bluetooth", "")
    // A Wi-Fi app the machine has (nm-connection-editor, iwgtk, nmtui…), for
    // what the wireless panel does not do itself.
    readonly property string wifiApp: get("wifi_app", "")
    // hyprcustard itself, which a right-click on the launcher opens.
    readonly property string app: get("app", "") || "hyprcustard"
    // The app's own small program, which joins a new network through iwd.
    readonly property string watcher: get("watcher", "") || ""
    // custard-watch with `args`: the one bar.json names, or the one on PATH
    // when that is gone (a build folder cleaned, say).
    function watch(args) {
        return ["sh", "-c", '[ -x "$1" ] && w="$1" || w=custard-watch; shift; exec "$w" "$@"',
                "sh", root.watcher].concat(args);
    }
    // Whether the bar serves notifications, where they pop up, for how long
    // when the app does not say, how wide, and how many at once.
    readonly property bool notifications: get("notifications", false)
    readonly property string notifyPosition: get("notify_position", "top-right")
    readonly property int notifyTimeout: get("notify_timeout", 6)
    readonly property int notifyWidth: get("notify_width", 380)
    readonly property int notifyMax: get("notify_max", 4)
    // Whether a notification plays the bar's click, and what plays it
    // (pw-play or paplay, found by hyprcustard; empty when neither is).
    readonly property bool notifySound: get("notify_sound", false)
    // Print jobs on the notification mark and in its list, and whether a
    // notification says when one is printed.
    readonly property bool printStatus: get("print_status", true)
    readonly property bool printDone: get("print_done", false)
    // The low battery warning, and UPower's levels it goes by.
    readonly property bool batteryWarning: get("battery_warning", true)
    readonly property var batteryPolicy: get("battery_policy", ({}))
    // Drives in the notification panel, where udisks is installed and the
    // bar has the panel (the notifications module), and whether one plugged
    // in is mounted by itself.
    readonly property bool drives: get("drives", true) && get("drives_tools", false)
                                   && root.modules.includes("notifications")
    readonly property bool driveAutomount: get("drive_automount", true)
    readonly property string notifyPlayer: get("notify_player", "")
    // The night light's warmth, in kelvin.
    readonly property int nightLightTemperature: get("night_light_temperature", 4000)
    // Put before the command of an app that runs in a terminal, e.g. "kitty -e".
    readonly property string terminal: get("terminal", "")
    // The power menu's commands; an empty one leaves its button out.
    readonly property var power: get("power", ({
        lock: "loginctl lock-session",
        // `uwsm stop` under uwsm, Hyprland's exit otherwise.
        logout: "custard-watch --logout",
        suspend: "systemctl suspend",
        reboot: "systemctl reboot",
        shutdown: "systemctl poweroff"
    }))

    function has(id) { return root.modules.indexOf(id) >= 0; }
    // An app the bar opens, as a shell command.
    function run(command) { if (command !== "") Quickshell.execDetached(inUnit(["sh", "-c", command])); }
    // One of the power menu's commands, as the program and arguments to run.
    // The usual Log out goes to the custard-watch bar.json names, which may
    // not be on PATH; without any, it ends the session as that would.
    function powerArgv(command) {
        if (command !== "custard-watch --logout")
            return ["sh", "-c", command];
        return ["sh", "-c",
                '[ -x "$1" ] && exec "$1" --logout; command -v custard-watch >/dev/null && exec custard-watch --logout; '
                + (root.uwsm ? "exec uwsm stop" : "hyprctl dispatch 'hl.dsp.exit()' || hyprctl dispatch exit"),
                "sh", root.watcher];
    }

    // Whether the session runs under uwsm: Hyprland runs in uwsm's
    // compositor service, wayland-wm@<id>.service. uwsm asks that apps start
    // in units of their own rather than in the compositor's, where everything
    // the bar starts would otherwise stay. Asked once, when the bar starts.
    property bool uwsm: false
    Process {
        running: true
        command: ["sh", "-c", 'grep -qs /wayland-wm@ "/proc/$(head -n 1 "$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/hyprland.lock")/cgroup"']
        onExited: code => root.uwsm = code === 0
    }
    // `argv`, for a program that keeps running, started in a unit of its own
    // under uwsm, named `name` if given.
    function inUnit(argv, name) {
        if (!root.uwsm)
            return argv;
        return ["uwsm", "app"].concat(name ? ["-a", name] : [], ["--"], argv);
    }
}
