//! Desktop keys: the keys a desktop is expected to have, such as volume,
//! screenshots and the lock screen, set from the Keys page.
//!
//! Each action is bound to a key in a managed block ([`MARKERS`]), to a
//! command worked out from what the machine has: a program that is
//! installed, or hyprcustard's own bar. Nothing is bound until it is turned
//! on, and a key of the user's own that does the same is named rather than
//! touched. It is not an editor for every key binding: those stay in the
//! config.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::bar_keys::{self, Kind};
use crate::block::{self, Markers};
use crate::default_apps::{self, Opener};
use crate::error::{Error, Result};
use crate::hotkeys::{self, Live};
use crate::model::lua_quote;
use crate::walls::startup::{has_word, quote};
use crate::{bar, paths};

/// The block's markers.
pub const MARKERS: Markers = Markers {
    begin: "-- >>> HyprCustard hotkeys (managed by hyprcustard) >>>",
    end: "-- <<< HyprCustard hotkeys (managed by hyprcustard) <<<",
    name: "HyprCustard hotkeys",
};

/// The page's groups, in order.
pub const GROUPS: &[(&str, &str)] = &[
    ("sound", "Sound and playback"),
    ("screen", "Screen brightness"),
    ("shots", "Screenshots and recordings"),
    ("apps", "Your default apps"),
    ("desktop", "Desktop"),
];

/// Something a desktop key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)] // Each is its label, below.
pub enum Action {
    VolumeUp,
    VolumeDown,
    Mute,
    MicMute,
    PlayPause,
    NextTrack,
    PreviousTrack,
    BrightnessUp,
    BrightnessDown,
    ShotArea,
    ShotScreen,
    ShotWindow,
    RecordScreen,
    RecordArea,
    OpenTerminal,
    OpenBrowser,
    OpenFiles,
    OpenEditor,
    OpenMail,
    Lock,
    Launcher,
    Clipboard,
    PowerMenu,
    Notifications,
    DoNotDisturb,
    SystemPanel,
    SoundPanel,
    WirelessPanel,
    WindowSwitcher,
    WorkspaceOverview,
}

impl Action {
    /// Every action, in the page's order.
    pub const ALL: [Action; 30] = [
        Action::VolumeUp,
        Action::VolumeDown,
        Action::Mute,
        Action::MicMute,
        Action::PlayPause,
        Action::NextTrack,
        Action::PreviousTrack,
        Action::BrightnessUp,
        Action::BrightnessDown,
        Action::ShotArea,
        Action::ShotScreen,
        Action::ShotWindow,
        Action::RecordScreen,
        Action::RecordArea,
        Action::OpenTerminal,
        Action::OpenBrowser,
        Action::OpenFiles,
        Action::OpenEditor,
        Action::OpenMail,
        Action::Lock,
        Action::Launcher,
        Action::Clipboard,
        Action::PowerMenu,
        Action::Notifications,
        Action::DoNotDisturb,
        Action::SystemPanel,
        Action::SoundPanel,
        Action::WirelessPanel,
        Action::WindowSwitcher,
        Action::WorkspaceOverview,
    ];

    /// What the page and the bar's hotkey list call it.
    pub fn label(self) -> &'static str {
        match self {
            Action::VolumeUp => "Volume up",
            Action::VolumeDown => "Volume down",
            Action::Mute => "Mute",
            Action::MicMute => "Mute the microphone",
            Action::PlayPause => "Play or pause",
            Action::NextTrack => "Next track",
            Action::PreviousTrack => "Previous track",
            Action::BrightnessUp => "Brighter",
            Action::BrightnessDown => "Dimmer",
            Action::ShotArea => "Screenshot of an area",
            Action::ShotScreen => "Screenshot of the screen",
            Action::ShotWindow => "Screenshot of the window",
            Action::RecordScreen => "Record the screen",
            Action::RecordArea => "Record an area",
            Action::OpenTerminal => "Terminal",
            Action::OpenBrowser => "Web browser",
            Action::OpenFiles => "File manager",
            Action::OpenEditor => "Text editor",
            Action::OpenMail => "Email",
            Action::Lock => "Lock the screen",
            Action::Launcher => "Launcher",
            Action::Clipboard => "Clipboard history",
            Action::PowerMenu => "Power menu",
            Action::Notifications => "Notification list",
            Action::DoNotDisturb => "Do not disturb",
            Action::SystemPanel => "System stats and hotkeys",
            Action::SoundPanel => "Sound panel",
            Action::WirelessPanel => "Wi-Fi and Bluetooth",
            Action::WindowSwitcher => "Window switcher",
            Action::WorkspaceOverview => "Workspace overview",
        }
    }

    /// Which of [`GROUPS`] it is in.
    pub fn group(self) -> &'static str {
        match self {
            Action::VolumeUp
            | Action::VolumeDown
            | Action::Mute
            | Action::MicMute
            | Action::PlayPause
            | Action::NextTrack
            | Action::PreviousTrack => "sound",
            Action::BrightnessUp | Action::BrightnessDown => "screen",
            Action::ShotArea
            | Action::ShotScreen
            | Action::ShotWindow
            | Action::RecordScreen
            | Action::RecordArea => "shots",
            a if a.opens().is_some() => "apps",
            _ => "desktop",
        }
    }

    /// The default app it starts, as [`default_apps`] calls it.
    pub fn opens(self) -> Option<&'static str> {
        match self {
            Action::OpenTerminal => Some(default_apps::TERMINAL),
            Action::OpenBrowser => Some("browser"),
            Action::OpenFiles => Some("files"),
            Action::OpenEditor => Some("editor"),
            Action::OpenMail => Some("mail"),
            _ => None,
        }
    }

    /// The key suggested for it; empty for none. The media keys are the
    /// ones keyboards have for this, Print is what desktops use.
    pub fn suggested(self) -> &'static str {
        match self {
            Action::VolumeUp => "XF86AudioRaiseVolume",
            Action::VolumeDown => "XF86AudioLowerVolume",
            Action::Mute => "XF86AudioMute",
            Action::MicMute => "XF86AudioMicMute",
            Action::PlayPause => "XF86AudioPlay",
            Action::NextTrack => "XF86AudioNext",
            Action::PreviousTrack => "XF86AudioPrev",
            Action::BrightnessUp => "XF86MonBrightnessUp",
            Action::BrightnessDown => "XF86MonBrightnessDown",
            Action::ShotArea => "Print",
            Action::ShotScreen => "SHIFT + Print",
            Action::ShotWindow => "ALT + Print",
            Action::RecordScreen => "CTRL + SHIFT + Print",
            Action::RecordArea => "CTRL + Print",
            Action::OpenTerminal => "SUPER + Return",
            Action::OpenBrowser => "SUPER + B",
            Action::OpenFiles => "SUPER + E",
            Action::OpenEditor => "SUPER + T",
            Action::OpenMail => "XF86Mail",
            Action::Lock => "SUPER + L",
            Action::Launcher => "SUPER + Space",
            Action::Clipboard => "SUPER + V",
            Action::PowerMenu => "SUPER + BackSpace",
            Action::Notifications => "SUPER + N",
            Action::SystemPanel => "SUPER + slash",
            Action::WindowSwitcher => "ALT + Tab",
            Action::WorkspaceOverview => "SUPER + Tab",
            Action::DoNotDisturb | Action::SoundPanel | Action::WirelessPanel => "",
        }
    }

    /// Whether holding the key repeats it.
    fn repeats(self) -> bool {
        matches!(
            self,
            Action::VolumeUp | Action::VolumeDown | Action::BrightnessUp | Action::BrightnessDown
        )
    }

    /// Whether it works over the lock screen too.
    fn when_locked(self) -> bool {
        matches!(self.group(), "sound" | "screen")
    }
}

/// One key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    /// What it does.
    pub action: Action,
    /// The combination, in `hl.bind` syntax: `SUPER + SHIFT + S`.
    pub key: String,
    /// Off keeps the key here without binding it.
    pub enabled: bool,
}

/// The page's choices, kept in hyprcustard's settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeySettings {
    /// One per [`Action`], in [`Action::ALL`]'s order.
    pub keys: Vec<Key>,
    /// The folder screenshots are saved in; `~` is the home folder.
    pub shots: String,
}

/// Where screenshots go unless the page says otherwise.
pub const SHOTS: &str = "~/Pictures/Screenshots";

impl Default for KeySettings {
    fn default() -> Self {
        Self {
            keys: Action::ALL
                .iter()
                .map(|&action| Key { action, key: action.suggested().into(), enabled: false })
                .collect(),
            shots: SHOTS.into(),
        }
    }
}

impl KeySettings {
    /// Every action once, in order, with what was there kept.
    pub fn sanitized(mut self) -> Self {
        let before = std::mem::take(&mut self.keys);
        self.keys = Action::ALL
            .iter()
            .map(|&action| {
                let mut k = before.iter().find(|k| k.action == action).cloned().unwrap_or(Key {
                    action,
                    key: action.suggested().into(),
                    enabled: false,
                });
                k.key = k.key.trim().to_string();
                k.enabled &= !k.key.is_empty();
                k
            })
            .collect();
        self.shots = self.shots.trim().to_string();
        if self.shots.is_empty() {
            self.shots = SHOTS.into();
        }
        self
    }

    /// Whether any key is on.
    pub fn any(&self) -> bool {
        self.keys.iter().any(|k| k.enabled)
    }
}

/// What the machine has to run the actions with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tools {
    /// The start of a call to hyprcustard's bar, `qs ipc -p <folder> call`,
    /// when the bar is set up.
    pub bar: Option<String>,
    /// The bar shows notifications, so it has a list of them.
    pub bar_notifies: bool,
    /// Programs on `PATH`, of the ones this module uses.
    pub programs: HashSet<&'static str>,
    /// A screen backlight.
    pub backlight: bool,
    /// What the bar's power menu and the page lock with; empty for nothing.
    pub lock: String,
    /// What starts the default apps: `custard-watch`, with its folder.
    pub watcher: Option<String>,
    /// The apps it would start now, for those there are.
    pub apps: HashMap<Action, Opener>,
}

/// The programs [`Tools`] looks for.
const PROGRAMS: &[&str] = &[
    "wpctl",
    "pactl",
    "playerctl",
    "brightnessctl",
    "hyprshot",
    "grimblast",
    "grim",
    "slurp",
    "wl-copy",
    "cliphist",
    "wf-recorder",
];

impl Tools {
    /// Look.
    pub fn read(settings: &bar::BarSettings, machine: &bar::Machine, config_home: &Path) -> Tools {
        let found = default_apps::Scan::read(&default_apps::Places::session());
        let lock =
            bar::power_commands(settings, machine)["lock"].as_str().unwrap_or("").to_string();
        // With no locker found the power menu asks logind, which does
        // nothing unless a program listens.
        let lock = if machine.lock.is_none() && settings.power_lock.trim().is_empty() {
            String::new()
        } else {
            lock
        };
        Tools {
            bar: bar::installed(config_home).then(|| {
                let program = bar::program();
                bar_call(program.as_deref().unwrap_or(Path::new("qs")), config_home)
            }),
            bar_notifies: settings.notifications,
            programs: if cfg!(test) {
                HashSet::new()
            } else {
                PROGRAMS.iter().copied().filter(|p| paths::which(p).is_some()).collect()
            },
            backlight: machine.laptop.backlight,
            lock,
            watcher: crate::colors::follow::binary().map(|p| quote(&p.to_string_lossy())),
            apps: Action::ALL
                .iter()
                .filter_map(|a| Some((*a, found.opener(a.opens()?)?)))
                .collect(),
        }
    }

    fn has(&self, program: &str) -> bool {
        self.programs.contains(program)
    }
}

/// `qs ipc -p <the bar's folder> call`.
pub fn bar_call(program: &Path, config_home: &Path) -> String {
    let name = program.file_name().map(|n| n.to_string_lossy().into_owned());
    format!(
        "{} ipc -p {} call",
        name.as_deref().unwrap_or("qs"),
        quote(&bar::dir(config_home).to_string_lossy())
    )
}

/// The command an action runs on this machine, or what it needs first.
pub fn command(
    action: Action,
    tools: &Tools,
    shots: &str,
) -> std::result::Result<String, &'static str> {
    const BAR: &str = "Needs hyprcustard's bar";
    let bar = |target: &str, function: &str| {
        tools.bar.as_ref().map(|c| format!("{c} {target} {function}"))
    };
    // The bar does it, and a program while the bar is not running.
    let either = |ours: Option<String>, program: &str, command: &str, needs: &'static str| {
        let theirs = tools.has(program).then(|| command.to_string());
        match (ours, theirs) {
            (Some(a), Some(b)) => Ok(format!("{a} || {b}")),
            (Some(one), None) | (None, Some(one)) => Ok(one),
            (None, None) => Err(needs),
        }
    };
    let sound = |wpctl: &str, pactl: &str| {
        if tools.has("wpctl") {
            Ok(wpctl.to_string())
        } else if tools.has("pactl") {
            Ok(pactl.to_string())
        } else {
            Err("Needs wpctl (wireplumber) or pactl (libpulse)")
        }
    };
    if let Some(id) = action.opens() {
        let Some(watcher) = &tools.watcher else {
            return Err("Needs custard-watch, which comes with hyprcustard");
        };
        return match tools.apps.contains_key(&action) {
            true => Ok(format!("{watcher} {} {id}", default_apps::OPEN)),
            false if action == Action::OpenTerminal => Err("Needs a terminal, such as kitty"),
            false if action == Action::OpenMail => Err("No email app is installed"),
            false => Err("No installed app can be this one"),
        };
    }
    const PLAYER: &str = "Needs hyprcustard's bar or playerctl";
    const LIGHT: &str = "Needs hyprcustard's bar or brightnessctl";
    match action {
        Action::VolumeUp => sound(
            "wpctl set-volume -l 1 @DEFAULT_AUDIO_SINK@ 5%+",
            "pactl set-sink-volume @DEFAULT_SINK@ +5%",
        ),
        Action::VolumeDown => sound(
            "wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%-",
            "pactl set-sink-volume @DEFAULT_SINK@ -5%",
        ),
        Action::Mute => sound(
            "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle",
            "pactl set-sink-mute @DEFAULT_SINK@ toggle",
        ),
        Action::MicMute => sound(
            "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle",
            "pactl set-source-mute @DEFAULT_SOURCE@ toggle",
        ),
        Action::PlayPause => {
            either(bar("media", "toggle"), "playerctl", "playerctl play-pause", PLAYER)
        }
        Action::NextTrack => either(bar("media", "next"), "playerctl", "playerctl next", PLAYER),
        Action::PreviousTrack => {
            either(bar("media", "previous"), "playerctl", "playerctl previous", PLAYER)
        }
        Action::BrightnessUp | Action::BrightnessDown if !tools.backlight => {
            Err("This machine has no backlight to set")
        }
        Action::BrightnessUp => {
            either(bar("brightness", "up"), "brightnessctl", "brightnessctl -q set 5%+", LIGHT)
        }
        Action::BrightnessDown => either(
            bar("brightness", "down"),
            "brightnessctl",
            "brightnessctl -q -n1 set 5%-",
            LIGHT,
        ),
        Action::ShotArea | Action::ShotScreen | Action::ShotWindow => {
            screenshot(action, tools, shots)
        }
        Action::RecordScreen | Action::RecordArea if !tools.has("wf-recorder") => {
            Err("Needs wf-recorder")
        }
        Action::RecordArea if !tools.has("slurp") => Err("Needs slurp to pick an area"),
        Action::RecordScreen => bar("recorder", "screen").ok_or(BAR),
        Action::RecordArea => bar("recorder", "area").ok_or(BAR),
        Action::Lock if tools.lock.is_empty() => Err("Needs a lock screen, such as hyprlock"),
        Action::Lock => Ok(tools.lock.clone()),
        Action::Launcher => bar("launcher", "toggle").ok_or(BAR),
        Action::Clipboard if !tools.has("cliphist") || !tools.has("wl-copy") => {
            Err("Needs cliphist and wl-clipboard")
        }
        Action::Clipboard => bar("clipboard", "toggle").ok_or(BAR),
        Action::PowerMenu => bar("power", "toggle").ok_or(BAR),
        Action::Notifications | Action::DoNotDisturb
            if tools.bar.is_some() && !tools.bar_notifies =>
        {
            Err("Needs the bar to show notifications")
        }
        Action::Notifications => bar("notifications", "toggle").ok_or(BAR),
        Action::DoNotDisturb => bar("notifications", "dnd").ok_or(BAR),
        Action::SystemPanel => bar("system", "toggle").ok_or(BAR),
        Action::SoundPanel => bar("sound", "toggle").ok_or(BAR),
        Action::WirelessPanel => bar("wireless", "toggle").ok_or(BAR),
        // What a script would run; the key itself goes through Hyprland's
        // globals (see `switcher`).
        Action::WindowSwitcher => bar("switcher", "next").ok_or(BAR),
        Action::WorkspaceOverview => bar("overview", "toggle").ok_or(BAR),
        // Those that start an app were all answered above.
        _ => Err("Nothing does this"),
    }
}

/// A screenshot saved in `folder` and copied, by what is installed.
fn screenshot(
    action: Action,
    tools: &Tools,
    folder: &str,
) -> std::result::Result<String, &'static str> {
    let dir = paths::expand(folder).to_string_lossy().into_owned();
    let dir = quote(&dir);
    let name = "$(date +%Y-%m-%d_%H-%M-%S).png";
    if tools.has("hyprshot") {
        let mode = match action {
            Action::ShotArea => "-m region",
            Action::ShotWindow => "-m window -m active",
            _ => "-m output -m active",
        };
        return Ok(format!("mkdir -p {dir} && hyprshot {mode} -o {dir}"));
    }
    if tools.has("grimblast") {
        let what = match action {
            Action::ShotArea => "area",
            Action::ShotWindow => "active",
            _ => "output",
        };
        return Ok(format!(
            "mkdir -p {dir} && grimblast --notify copysave {what} {dir}/\"{name}\""
        ));
    }
    if !tools.has("grim") {
        return Err("Needs hyprshot, grimblast or grim");
    }
    let copy = if tools.has("wl-copy") { " && wl-copy < \"$f\"" } else { "" };
    match action {
        Action::ShotArea if tools.has("slurp") => Ok(format!(
            "mkdir -p {dir} && f={dir}/\"{name}\" && a=$(slurp) && grim -g \"$a\" \"$f\"{copy}"
        )),
        Action::ShotArea => Err("Needs slurp to pick an area, or hyprshot"),
        Action::ShotWindow => Err("Needs hyprshot or grimblast"),
        _ => Ok(format!("mkdir -p {dir} && f={dir}/\"{name}\" && grim \"$f\"{copy}")),
    }
}

/// The managed block's body. A key whose action this machine cannot do is
/// left out of it, and stays on in the settings for when it can.
pub fn body(s: &KeySettings, tools: &Tools) -> String {
    let mut out = String::from(
        "-- Desktop keys, set on hyprcustard's Keys page. Change them there; edits made\n\
         -- here are replaced.\n",
    );
    for k in s.keys.iter().filter(|k| k.enabled && !k.key.is_empty()) {
        let Ok(command) = command(k.action, tools, &s.shots) else { continue };
        if k.action == Action::WindowSwitcher {
            out.extend(switcher(&k.key));
            continue;
        }
        let mut options = format!("description = {}", lua_quote(k.action.label()));
        if k.action.when_locked() {
            options.push_str(", locked = true");
        }
        if k.action.repeats() {
            options.push_str(", repeating = true");
        }
        out.push_str(&format!(
            "hl.bind({}, hl.dsp.exec_cmd({}), {{ {options} }})\n",
            lua_quote(&k.key),
            lua_quote(&command)
        ));
    }
    out
}

/// The submap the window switcher's keys are in while it is open.
pub const SWITCH_SUBMAP: &str = "hyprcustard-switch";

/// The keys of a modifier in the window switcher's combination, left and
/// right: let go of either, and the switcher switches. None for Shift, which
/// only turns it backwards, and for what is no modifier.
fn held(modifier: &str) -> Option<[&'static str; 2]> {
    Some(match modifier.to_uppercase().as_str() {
        "ALT" | "MOD1" => ["Alt_L", "Alt_R"],
        "SUPER" | "MOD4" | "WIN" | "LOGO" => ["Super_L", "Super_R"],
        "CTRL" | "CONTROL" => ["Control_L", "Control_R"],
        _ => return None,
    })
}

/// The combinations the window switcher's `key` binds: the key, and the
/// same with Shift to go back when it has no Shift already. None for a key
/// with no modifier to hold.
pub fn switcher_keys(key: &str) -> Option<Vec<String>> {
    let parts: Vec<&str> = key.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    let (last, mods) = parts.split_last()?;
    mods.iter().find(|m| held(m).is_some())?;
    let mods = mods.join(" + ");
    let shifted = mods.to_uppercase().split(" + ").any(|m| m == "SHIFT");
    let mut out = vec![format!("{mods} + {last}")];
    if !shifted {
        out.push(format!("{mods} + SHIFT + {last}"));
    }
    Some(out)
}

/// The window switcher's lines for `key`, such as `ALT + Tab`: the key, and
/// with Shift added, open the bar's switcher and put Hyprland in a submap of
/// its own, where they go on and back, letting go of a modifier switches,
/// and Escape leaves things as they were. None for a key with no modifier
/// to hold.
///
/// Letting go and Escape ignore the modifiers still down: Shift, the other
/// hand's key, or a second modifier let go of first all still switch.
pub fn switcher(key: &str) -> Option<String> {
    let combos = switcher_keys(key)?;
    let parts: Vec<&str> = key.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    let (last, mods) = parts.split_last()?;
    let held: Vec<&str> = mods.iter().filter_map(|m| held(m)).flatten().collect();
    let global = |name: &str| format!("hl.dsp.global(\"hyprcustard:switch-{name}\")");
    let then = |name: &str, submap: &str, indent: &str| {
        format!(
            "function()\n{indent}    hl.dispatch({})\n{indent}    hl.dispatch(hl.dsp.submap({}))\n{indent}end",
            global(name),
            lua_quote(submap)
        )
    };
    let mods = mods.join(" + ");
    let mut out = format!(
        "-- The window switcher in hyprcustard's bar: hold {mods}, press {last} to go on{}, and\n\
         -- let go to switch. Escape leaves things as they were.\n",
        if combos.len() > 1 { " (with Shift to go back)" } else { "" }
    );
    let labels = [Action::WindowSwitcher.label(), "Window switcher, backwards"];
    for ((combo, name), label) in combos.iter().zip(["next", "prev"]).zip(labels) {
        out.push_str(&format!(
            "hl.bind({}, {}, {{ description = {} }})\n",
            lua_quote(combo),
            then(name, SWITCH_SUBMAP, ""),
            lua_quote(label)
        ));
    }
    out.push_str(&format!("hl.define_submap({}, function()\n", lua_quote(SWITCH_SUBMAP)));
    for (combo, name) in combos.iter().zip(["next", "prev"]) {
        out.push_str(&format!("    hl.bind({}, {})\n", lua_quote(combo), global(name)));
    }
    for k in held {
        out.push_str(&format!(
            "    hl.bind({}, {}, {{ release = true, transparent = true, ignore_mods = true }})\n",
            lua_quote(k),
            then("commit", "reset", "    ")
        ));
    }
    out.push_str(&format!(
        "    hl.bind(\"Escape\", {}, {{ ignore_mods = true }})\n",
        then("cancel", "reset", "    ")
    ));
    out.push_str("end)\n");
    Some(out)
}

/// The config with the block written from `s`, or taken out when no key is
/// on.
pub fn apply(text: &str, s: &KeySettings, tools: &Tools) -> Result<String> {
    if s.any() {
        block::splice_with(text, &body(s, tools), &MARKERS)
    } else {
        block::remove_with(text, &MARKERS)
    }
}

/// The block as it is in the config: the line its opening marker is on and
/// what is between the markers.
pub fn block_text(text: &str) -> Option<(usize, String)> {
    let split = block::split_with(text, &MARKERS).ok()??;
    let line = split.before.lines().count() + 1;
    Some((line, split.inner.trim_end().to_string()))
}

// ---------------------------------------------------------------------------
// Key names
// ---------------------------------------------------------------------------

/// Every key name in the system's keymaps, in lower case: what Hyprland can
/// know. Empty where there are none to read.
fn keysyms() -> &'static HashSet<String> {
    static K: OnceLock<HashSet<String>> = OnceLock::new();
    K.get_or_init(|| {
        let mut out = HashSet::new();
        let Ok(rd) = std::fs::read_dir("/usr/share/X11/xkb/symbols") else { return out };
        for file in rd.flatten().map(|e| e.path()).filter(|p| p.is_file()) {
            let Ok(text) = std::fs::read_to_string(file) else { continue };
            for line in text.lines() {
                let line = line.split("//").next().unwrap_or("");
                // `key <AC01> { [ a, A ] };`, and the comments and names
                // around them, which do no harm.
                if !line.contains('[') {
                    continue;
                }
                out.extend(
                    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                        .filter(|w| !w.is_empty())
                        .map(str::to_ascii_lowercase),
                );
            }
        }
        out
    })
}

/// Why Hyprland would not take `key`, if it would not: an unknown key shows
/// its red error bar over the screen until the config is right again.
pub fn check_key(key: &str) -> Result<()> {
    let (mut named, mut mods) = (Vec::new(), 0);
    for part in key.split('+').map(str::trim) {
        if part.is_empty() {
            return Err(Error::other(format!(
                "\u{201c}{key}\u{201d} is not a key: write it like SUPER + SHIFT + S, and the \
                 plus key itself as plus"
            )));
        }
        match hotkeys::modifier(part) {
            Some(_) => mods += 1,
            None => named.push(part),
        }
    }
    let name = match named.as_slice() {
        [] if mods > 0 => {
            return Err(Error::other(format!("{key} needs a key as well, like {key} + S")))
        }
        [one] => *one,
        [first, ..] => {
            return Err(Error::other(format!(
                "{first} is not one of the keys to hold (SUPER, CTRL, ALT, SHIFT), and only one \
                 other key can be in a combination"
            )))
        }
        [] => return Err(Error::other("type a key first")),
    };
    let lower = name.to_ascii_lowercase();
    let special = lower
        .strip_prefix("mouse:")
        .or_else(|| lower.strip_prefix("code:"))
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        || ["mouse_up", "mouse_down", "mouse_left", "mouse_right"].contains(&lower.as_str());
    let known = keysyms();
    // Function keys past F12 and the like are in few keymaps by name.
    let function = lower
        .strip_prefix('f')
        .is_some_and(|n| n.parse::<u8>().is_ok_and(|n| (1..=35).contains(&n)));
    if special || function || known.is_empty() || known.contains(&lower) {
        return Ok(());
    }
    let hint = match name {
        "/" => " Write it as slash",
        "." => " Write it as period",
        "," => " Write it as comma",
        "-" => " Write it as minus",
        "=" => " Write it as equal",
        ";" => " Write it as semicolon",
        "`" => " Write it as grave",
        "[" | "]" => " Write it as bracketleft or bracketright",
        _ if lower == "enter" => " Enter is called Return",
        _ if lower == "esc" => " Esc is called Escape",
        _ if lower == "printscreen" || lower == "prtsc" => " Print Screen is called Print",
        _ if lower == "pgup" || lower == "pageup" => " Page Up is called Prior",
        _ if lower == "pgdn" || lower == "pagedown" => " Page Down is called Next",
        _ => "",
    };
    Err(Error::other(format!("Hyprland knows no key called {name}.{hint}")))
}

// ---------------------------------------------------------------------------
// What the user's own keys do
// ---------------------------------------------------------------------------

/// Which desktop action a command is, whichever program does it.
pub fn recognize(command: &str) -> Option<Action> {
    let lower = command.to_lowercase();
    let word = |w: &str| has_word(&lower, w);
    // A call to the bar, perhaps with what it replaced as a fallback.
    if let Some((_, call)) = lower.split_once(" call ").filter(|(a, _)| has_word(a, "ipc")) {
        let mut words = call.split_whitespace();
        return Some(match (words.next()?, words.next()?) {
            ("launcher", _) => Action::Launcher,
            ("clipboard", _) => Action::Clipboard,
            ("power", _) => Action::PowerMenu,
            ("notifications", "dnd") => Action::DoNotDisturb,
            ("notifications", "toggle" | "open") => Action::Notifications,
            ("system", _) => Action::SystemPanel,
            ("sound", _) => Action::SoundPanel,
            ("wireless", _) => Action::WirelessPanel,
            ("switcher", _) => Action::WindowSwitcher,
            ("overview", _) => Action::WorkspaceOverview,
            ("recorder", "area") => Action::RecordArea,
            ("recorder", _) => Action::RecordScreen,
            ("media", "toggle") => Action::PlayPause,
            ("media", "next") => Action::NextTrack,
            ("media", "previous") => Action::PreviousTrack,
            ("brightness", "up") => Action::BrightnessUp,
            ("brightness", "down") => Action::BrightnessDown,
            _ => return None,
        });
    }
    if lower.contains("hyprcustard:switch-") {
        return Some(Action::WindowSwitcher);
    }
    if let Some((_, id)) = lower.split_once(default_apps::OPEN) {
        if word(crate::colors::follow::PROGRAM) {
            return Action::ALL.into_iter().find(|a| a.opens() == Some(id.trim()));
        }
    }
    // Up or down, by a step with a sign on either side of it: 5%+, +5%.
    let step = || {
        lower.split_whitespace().skip(1).find_map(|w| {
            let w = w.trim_matches(|c| c == '"' || c == '\'' || c == ';');
            let (amount, up) = match (w.chars().next()?, w.chars().next_back()?) {
                (sign @ ('+' | '-'), _) => (&w[1..], sign == '+'),
                (_, sign @ ('+' | '-')) => (&w[..w.len() - 1], sign == '+'),
                _ => return None,
            };
            // Not an option: -n2 is no step down.
            let number = amount.trim_end_matches('%').trim_end_matches("db");
            (number.parse::<f64>().is_ok()).then_some(up)
        })
    };
    let volume = |up: bool| if up { Action::VolumeUp } else { Action::VolumeDown };
    let light = |up: bool| if up { Action::BrightnessUp } else { Action::BrightnessDown };
    if word("wpctl") || word("pactl") {
        let mic = lower.contains("source");
        if lower.contains("mute") {
            return Some(if mic { Action::MicMute } else { Action::Mute });
        }
        return (lower.contains("volume") && !mic).then(step).flatten().map(volume);
    }
    if word("pamixer") {
        let mic = lower.contains("--default-source");
        let has = |f: &[&str]| lower.split_whitespace().any(|w| f.contains(&w));
        return if has(&["-t", "--toggle-mute"]) {
            Some(if mic { Action::MicMute } else { Action::Mute })
        } else if has(&["-i", "--increase"]) && !mic {
            Some(Action::VolumeUp)
        } else if has(&["-d", "--decrease"]) && !mic {
            Some(Action::VolumeDown)
        } else {
            None
        };
    }
    if word("amixer") {
        if lower.contains("toggle") {
            return Some(if word("capture") { Action::MicMute } else { Action::Mute });
        }
        return word("master").then(step).flatten().map(volume);
    }
    if word("swayosd-client") {
        let (volumes, lights) = (lower.contains("--output-volume"), lower.contains("--brightness"));
        return if lower.contains("mute-toggle") {
            Some(if lower.contains("--input-volume") { Action::MicMute } else { Action::Mute })
        } else if lower.contains("raise") {
            volumes.then_some(Action::VolumeUp).or(lights.then_some(Action::BrightnessUp))
        } else if lower.contains("lower") {
            volumes.then_some(Action::VolumeDown).or(lights.then_some(Action::BrightnessDown))
        } else {
            None
        };
    }
    if word("playerctl") {
        return if word("next") {
            Some(Action::NextTrack)
        } else if word("previous") {
            Some(Action::PreviousTrack)
        } else if word("play-pause") || word("play") || word("pause") {
            Some(Action::PlayPause)
        } else {
            None
        };
    }
    if word("brightnessctl") {
        return step().map(light);
    }
    if lower.starts_with("light ") {
        return if lower.contains("-a") {
            Some(Action::BrightnessUp)
        } else if lower.contains("-u") {
            Some(Action::BrightnessDown)
        } else {
            None
        };
    }
    if word("hyprshot") || word("grimblast") || word("grim") || word("flameshot") {
        let area = word("region") || word("area") || word("slurp") || word("gui");
        let window = word("window") || (word("grimblast") && word("active"));
        return Some(if area {
            Action::ShotArea
        } else if window {
            Action::ShotWindow
        } else {
            Action::ShotScreen
        });
    }
    // A picker over a history; storing into one is no key's job.
    if HISTORIES.iter().any(|h| word(h)) && !word("store") && !word("--watch") {
        return Some(Action::Clipboard);
    }
    if ["hyprlock", "swaylock", "gtklock", "waylock", "lock-session"].iter().any(|l| word(l)) {
        return Some(Action::Lock);
    }
    match bar_keys::menu_kind(&lower)? {
        Kind::Launcher => Some(Action::Launcher),
        // A key that turns the machine off at once is no menu.
        Kind::Power if word("systemctl") || word("loginctl") => None,
        Kind::Power => Some(Action::PowerMenu),
    }
}

/// Clipboard histories a key of the user's own may open.
const HISTORIES: &[&str] = &["cliphist", "clipvault", "clipse", "copyq", "clipman"];

/// What the page says beside one action's key.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Note {
    /// What is missing to run it; empty when nothing is.
    pub needs: String,
    /// The user's own keys that do it already, as they are shown.
    pub yours: Vec<String>,
    /// What else the key does, for a key of the user's own that is the same.
    pub clash: Vec<String>,
    /// The app it starts now, for one that starts an app.
    pub app: String,
}

/// The user's own of the keys Hyprland has now: all but the ones this app's
/// block, `written`, bound. Each bind of the block is one of them.
pub fn yours(live: Vec<Live>, written: &str) -> Vec<Live> {
    let mut ours: Vec<(u32, String, String)> = written
        .lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("hl.bind(")?;
            let key = crate::walls::startup::lua_string(rest)?;
            let (a, b) = bar_keys::exec_arg(l)?;
            let command = crate::walls::startup::lua_string(&l[a..b])?;
            let (mods, name) = hotkeys::split_key(&key)?;
            Some((mods, name, command))
        })
        .collect();
    // The window switcher's keys run Lua functions of the block's.
    let mut functions: Vec<(u32, String)> = written
        .lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("hl.bind(")?;
            let key = crate::walls::startup::lua_string(rest)?;
            l.contains(", function()").then_some(())?;
            hotkeys::split_key(&key)
        })
        .collect();
    live.into_iter()
        .filter(|l| {
            if l.function.is_some() {
                let mine = functions
                    .iter()
                    .position(|(m, k)| *m == l.mods && k.eq_ignore_ascii_case(&l.key));
                if let Some(i) = mine {
                    functions.remove(i);
                    return false;
                }
            }
            let mine = ours.iter().position(|(m, k, c)| {
                *m == l.mods && k.eq_ignore_ascii_case(&l.key) && l.command() == Some(c)
            });
            if let Some(i) = mine {
                ours.remove(i);
            }
            mine.is_none() && l.submap.is_empty()
        })
        .collect()
}

/// The combinations `k` binds: its key, and for the window switcher the
/// backwards one too.
fn combos(k: &Key) -> Vec<String> {
    match k.action {
        Action::WindowSwitcher => switcher_keys(&k.key).unwrap_or_else(|| vec![k.key.clone()]),
        _ => vec![k.key.clone()],
    }
}

/// The notes, one per key. `theirs` are the user's own keys ([`yours`]).
pub fn notes(s: &KeySettings, tools: &Tools, theirs: &[Live]) -> Vec<Note> {
    let openers: Vec<(Action, &Opener)> =
        Action::ALL.iter().filter_map(|a| Some((*a, tools.apps.get(a)?))).collect();
    let opens = |c: &str| default_apps::recognize(c, &openers, Action::OpenTerminal);
    s.keys
        .iter()
        .map(|k| {
            let does = |l: &Live| l.command().and_then(|c| recognize(c).or_else(|| opens(c)));
            let same = |l: &Live| {
                combos(k)
                    .iter()
                    .filter_map(|c| hotkeys::split_key(c))
                    .any(|(m, name)| m == l.mods && name.eq_ignore_ascii_case(&l.key))
            };
            let mut note = Note {
                needs: command(k.action, tools, &s.shots).err().unwrap_or("").to_string(),
                app: tools.apps.get(&k.action).map(|o| o.name.clone()).unwrap_or_default(),
                ..Default::default()
            };
            for l in theirs {
                if does(l) == Some(k.action) {
                    let shown = hotkeys::key_names(l).join(" + ");
                    if !note.yours.contains(&shown) {
                        note.yours.push(shown);
                    }
                } else if same(l) {
                    let label = hotkeys::explain(l).label;
                    if !note.clash.contains(&label) {
                        note.clash.push(label);
                    }
                }
            }
            note
        })
        .collect()
}

/// `s` with the suggested keys turned on: each action this machine can do
/// that no key does yet, on a key nothing else uses.
pub fn suggest(s: &KeySettings, notes: &[Note]) -> KeySettings {
    let mut next = s.clone();
    let mut used: HashSet<(u32, String)> = s
        .keys
        .iter()
        .filter(|k| k.enabled)
        .flat_map(combos)
        .filter_map(|c| hotkeys::split_key(&c))
        .map(|(m, k)| (m, k.to_ascii_lowercase()))
        .collect();
    for (k, note) in next.keys.iter_mut().zip(notes) {
        if k.enabled || !note.needs.is_empty() || !note.yours.is_empty() || !note.clash.is_empty() {
            continue;
        }
        let wanted: Option<Vec<(u32, String)>> = combos(k)
            .iter()
            .map(|c| hotkeys::split_key(c).map(|(m, n)| (m, n.to_ascii_lowercase())))
            .collect();
        let Some(wanted) = wanted else { continue };
        if wanted.iter().all(|w| !used.contains(w)) {
            used.extend(wanted);
            k.enabled = true;
        }
    }
    next
}

/// The page's view of the keys.
pub fn view(s: &KeySettings, notes: &[Note]) -> Value {
    json!({
        "shots": s.shots,
        "groups": GROUPS.iter().map(|(id, label)| json!({
            "label": label,
            "keys": s.keys.iter().zip(notes).filter(|(k, _)| k.action.group() == *id)
                .map(|(k, n)| json!({
                    "action": k.action,
                    "label": k.action.label(),
                    "key": k.key,
                    "enabled": k.enabled,
                    "suggested": k.action.suggested(),
                    "needs": n.needs,
                    "yours": n.yours,
                    "clash": n.clash,
                    "app": n.app,
                }))
                .collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools(programs: &[&'static str]) -> Tools {
        Tools {
            bar: Some("qs ipc -p /c/bar call".into()),
            bar_notifies: true,
            programs: programs.iter().copied().collect(),
            backlight: true,
            lock: "hyprlock".into(),
            watcher: Some("/usr/bin/custard-watch".into()),
            apps: Action::ALL
                .iter()
                .filter_map(|a| {
                    let (name, program) = match a.opens()? {
                        "terminal" => ("kitty", "kitty"),
                        "browser" => ("Firefox", "firefox"),
                        "files" => ("Yazi", "yazi"),
                        "editor" => ("Neovim", "nvim"),
                        _ => ("Thunderbird", "thunderbird"),
                    };
                    let programs = [program.to_string()].into();
                    Some((*a, Opener { name: name.into(), programs }))
                })
                .collect(),
        }
    }

    fn with(on: &[(Action, &str)]) -> KeySettings {
        let mut s = KeySettings::default();
        for (action, key) in on {
            let k = s.keys.iter_mut().find(|k| k.action == *action).unwrap();
            k.key = key.to_string();
            k.enabled = true;
        }
        s
    }

    fn live(mods: u32, key: &str, command: &str) -> Live {
        Live {
            mods,
            key: key.into(),
            dispatcher: "HL.Dispatcher(exec_cmd)".into(),
            values: vec![hotkeys::Arg::Text(command.into())],
            ..Default::default()
        }
    }

    #[test]
    fn the_block_binds_what_is_on_and_nothing_else() {
        let t = tools(&["wpctl", "hyprshot"]);
        assert_eq!(apply("x = 1\n", &KeySettings::default(), &t).unwrap(), "x = 1\n");
        let s = with(&[(Action::VolumeUp, "XF86AudioRaiseVolume"), (Action::Lock, "SUPER + L")]);
        let out = apply("x = 1\n", &s, &t).unwrap();
        assert!(
            out.contains(
                "hl.bind(\"XF86AudioRaiseVolume\", hl.dsp.exec_cmd(\"wpctl set-volume -l 1 \
                 @DEFAULT_AUDIO_SINK@ 5%+\"), { description = \"Volume up\", locked = true, \
                 repeating = true })"
            ),
            "{out}"
        );
        assert!(
            out.contains(
                "hl.bind(\"SUPER + L\", hl.dsp.exec_cmd(\"hyprlock\"), \
                 { description = \"Lock the screen\" })"
            ),
            "{out}"
        );
        assert_eq!(out.matches("hl.bind(").count(), 2);
        // Off again: the block goes, and the config is as it was.
        assert_eq!(apply(&out, &KeySettings::default(), &t).unwrap(), "x = 1\n");
    }

    #[test]
    fn commands_fit_what_is_installed() {
        let of = |a, t: &Tools| command(a, t, "/p/Shots");
        let t = tools(&["pactl", "playerctl"]);
        assert_eq!(of(Action::Mute, &t).unwrap(), "pactl set-sink-mute @DEFAULT_SINK@ toggle");
        assert_eq!(
            of(Action::PlayPause, &t).unwrap(),
            "qs ipc -p /c/bar call media toggle || playerctl play-pause"
        );
        assert!(of(Action::ShotArea, &t).is_err());
        let bare = Tools::default();
        for a in Action::ALL {
            assert!(of(a, &bare).is_err(), "{a:?} with nothing to run it");
        }
        let t = tools(&["grim", "slurp", "wl-copy"]);
        assert_eq!(
            of(Action::ShotArea, &t).unwrap(),
            "mkdir -p /p/Shots && f=/p/Shots/\"$(date +%Y-%m-%d_%H-%M-%S).png\" && a=$(slurp) \
             && grim -g \"$a\" \"$f\" && wl-copy < \"$f\""
        );
        assert!(of(Action::ShotWindow, &t).is_err(), "grim alone knows no windows");
        let t = Tools { bar_notifies: false, ..tools(&[]) };
        assert!(of(Action::Notifications, &t).is_err());
        // cliphist alone cannot put a chosen entry back on the clipboard.
        assert!(of(Action::Clipboard, &tools(&["cliphist"])).is_err());
        assert!(of(Action::Clipboard, &tools(&["cliphist", "wl-copy"])).is_ok());
        let t = Tools { backlight: false, ..tools(&["brightnessctl"]) };
        assert!(of(Action::BrightnessUp, &t).is_err());
    }

    #[test]
    fn the_window_switcher_holds_its_modifier_and_lets_go_to_switch() {
        let lua = switcher("ALT + Tab").unwrap();
        assert!(lua.contains("hl.bind(\"ALT + SHIFT + Tab\""), "{lua}");
        assert!(lua.contains(&format!("hl.define_submap(\"{SWITCH_SUBMAP}\"")));
        // Letting go of either Alt switches, whatever else is still down.
        for k in ["Alt_L", "Alt_R"] {
            assert!(lua.contains(&format!("hl.bind(\"{k}\", function()")), "{lua}");
        }
        assert!(lua.contains("{ release = true, transparent = true, ignore_mods = true }"));
        assert_eq!(lua.matches("hyprcustard:switch-commit").count(), 2);
        // Escape works with Alt still held.
        assert!(lua.contains("hl.bind(\"Escape\", function()"));
        assert!(lua.contains("end, { ignore_mods = true })"));
        assert_eq!(recognize(&lua), Some(Action::WindowSwitcher));
        // Shift already in it, written first: no way back, and the Super
        // keys are the ones let go.
        let lua = switcher("SHIFT + SUPER + Tab").unwrap();
        assert!(!lua.contains("switch-prev") && lua.contains("hl.bind(\"Super_R\""), "{lua}");
        // Two to hold: letting go of either switches.
        let lua = switcher("SUPER + CTRL + Tab").unwrap();
        assert!(lua.contains("\"Super_L\"") && lua.contains("\"Control_R\""), "{lua}");
        // Nothing to hold, nothing written.
        assert!(switcher("F12").is_none() && switcher("SHIFT + Tab").is_none());
        let s = KeySettings {
            keys: vec![Key { action: Action::WindowSwitcher, key: "F12".into(), enabled: true }],
            shots: SHOTS.into(),
        };
        let t = Tools { bar: Some("qs ipc -p /b call".into()), ..Tools::default() };
        assert!(!body(&s, &t).contains("hl.bind"));
    }

    #[test]
    fn the_window_switchers_own_keys_are_not_yours_and_its_back_key_can_clash() {
        let s = with(&[(Action::WindowSwitcher, "ALT + Tab")]);
        let t = Tools { bar: Some("qs ipc -p /b call".into()), ..Tools::default() };
        let written = body(&s, &t);
        let function = |mods, key: &str, line| Live {
            mods,
            key: key.into(),
            dispatcher: "function: 0x1".into(),
            function: Some(("/c/hyprland.lua".into(), line, line + 3)),
            ..Default::default()
        };
        // ALT is 8, SHIFT 1.
        let ours = vec![function(8, "Tab", 10), function(9, "Tab", 14)];
        assert!(yours(ours, &written).is_empty());
        let n = notes(&s, &t, &yours(vec![live(9, "Tab", "rofi -show window")], &written));
        let n = &n[Action::ALL.iter().position(|a| *a == Action::WindowSwitcher).unwrap()];
        assert_eq!(n.clash.len(), 1, "{n:?}");
        // The suggestions leave it off while another key has its back key.
        let s = with(&[(Action::Launcher, "ALT + SHIFT + Tab")]);
        let free = vec![Note::default(); s.keys.len()];
        let on = |s: &KeySettings| {
            s.keys.iter().find(|k| k.action == Action::WindowSwitcher).unwrap().enabled
        };
        assert!(!on(&suggest(&s, &free)));
        assert!(on(&suggest(&with(&[(Action::Launcher, "SUPER + Space")]), &free)));
    }

    #[test]
    fn every_command_it_writes_is_one_it_recognizes() {
        for programs in [
            &["wpctl", "hyprshot", "cliphist", "wl-copy", "wf-recorder", "slurp"][..],
            &["pactl", "grimblast", "brightnessctl", "cliphist", "wl-copy", "wf-recorder", "slurp"],
        ] {
            let t = tools(programs);
            for a in Action::ALL {
                let c = command(a, &t, SHOTS).unwrap();
                assert_eq!(recognize(&c), Some(a), "{c}");
            }
        }
    }

    #[test]
    fn it_knows_the_usual_commands() {
        let is = |c: &str, a| assert_eq!(recognize(c), Some(a), "{c}");
        is("wpctl set-volume @DEFAULT_AUDIO_SINK@ 5%+", Action::VolumeUp);
        is("wpctl set-volume -l 1.5 @DEFAULT_AUDIO_SINK@ 2%-", Action::VolumeDown);
        is("pactl set-sink-volume @DEFAULT_SINK@ -5%", Action::VolumeDown);
        is("pamixer -i 5", Action::VolumeUp);
        is("pamixer --default-source -t", Action::MicMute);
        is("amixer set Master 5%-", Action::VolumeDown);
        is("swayosd-client --output-volume raise", Action::VolumeUp);
        is("brightnessctl s +5%", Action::BrightnessUp);
        is("brightnessctl -e4 -n2 set 5%-", Action::BrightnessDown);
        is("hyprshot -m output -m DP-2 -o ~/Pictures/", Action::ShotScreen);
        is("grim -g \"$(slurp)\" - | wl-copy", Action::ShotArea);
        is("grimblast copy active", Action::ShotWindow);
        let t = tools(&["wf-recorder"]);
        assert_eq!(command(Action::RecordArea, &t, SHOTS), Err("Needs slurp to pick an area"));
        assert!(command(Action::RecordScreen, &tools(&[]), SHOTS).is_err(), "no wf-recorder");
        is("pidof hyprlock || hyprlock", Action::Lock);
        is("loginctl lock-session", Action::Lock);
        is("rofi -show drun", Action::Launcher);
        is("qs ipc -p /x call clipboard toggle", Action::Clipboard);
        is("cliphist list | rofi -dmenu | cliphist decode | wl-copy", Action::Clipboard);
        is("kitty --class clipse -e clipse", Action::Clipboard);
        assert_eq!(recognize("wl-paste --type text --watch cliphist store"), None, "that keeps it");
        is("wlogout", Action::PowerMenu);
        is("qs ipc -p /x call power toggle || ~/powermenu.sh", Action::PowerMenu);
        for other in ["kitty", "rofi -show window", "systemctl poweroff", "wpctl status"] {
            assert_eq!(recognize(other), None, "{other}");
        }
    }

    #[test]
    fn keys_hyprland_would_refuse_are_refused_first() {
        for ok in ["SUPER + S", "XF86AudioMute", "SUPER + mouse:272", "code:20", "F13"] {
            check_key(ok).unwrap();
        }
        for bad in ["", "SUPER", "SUPER +", "SUPER + X + Y", "SUPPER + Q"] {
            assert!(check_key(bad).is_err(), "{bad}");
        }
        if !keysyms().is_empty() {
            check_key("SUPER + slash").unwrap();
            check_key("SHIFT + Print").unwrap();
            let e = check_key("SUPER + /").unwrap_err().to_string();
            assert!(e.contains("slash"), "{e}");
            assert!(check_key("SUPER + FOOBAR").is_err());
            for a in Action::ALL {
                if !a.suggested().is_empty() {
                    check_key(a.suggested()).unwrap_or_else(|e| panic!("{a:?}: {e}"));
                }
            }
        }
    }

    #[test]
    fn the_users_own_keys_are_told_from_the_blocks() {
        let t = tools(&["wpctl", "hyprshot"]);
        let s = with(&[(Action::Lock, "SUPER + L"), (Action::Mute, "XF86AudioMute")]);
        let written = body(&s, &t);
        let mute = "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle";
        let ours = vec![live(64, "L", "hyprlock"), live(0, "XF86AudioMute", mute)];
        let at =
            |notes: &[Note], a| notes[Action::ALL.iter().position(|x| *x == a).unwrap()].clone();
        let n = notes(&s, &t, &yours(ours.clone(), &written));
        assert!(n.iter().all(|n| n.yours.is_empty() && n.clash.is_empty()), "{n:?}");
        // The same key twice: once ours, once theirs.
        let mut more = ours.clone();
        more.push(live(0, "XF86AudioMute", mute));
        more.push(live(64, "l", "kitty"));
        more.push(live(64, "HOME", "hyprshot -m output"));
        let n = notes(&s, &t, &yours(more.clone(), &written));
        assert_eq!(at(&n, Action::Mute).yours.len(), 1);
        assert_eq!(at(&n, Action::Lock).clash, ["Open kitty"]);
        // Known by the program, whatever app is chosen; one that runs in the
        // terminal is not the terminal.
        assert_eq!(at(&n, Action::OpenTerminal).yours, ["Super + L"]);
        assert_eq!(at(&n, Action::OpenTerminal).app, "kitty");
        more.push(live(64, "E", "kitty yazi"));
        let n2 = notes(&s, &t, &yours(more.clone(), &written));
        assert_eq!(at(&n2, Action::OpenFiles).yours, ["Super + E"]);
        assert_eq!(at(&n2, Action::OpenTerminal).yours, ["Super + L"]);
        assert_eq!(at(&n, Action::ShotScreen).yours, ["Super + Home"]);
    }

    #[test]
    fn suggested_keys_leave_alone_what_is_taken() {
        let t = tools(&["wpctl", "hyprshot"]);
        let s = KeySettings::default();
        let theirs = vec![
            live(64, "N", "kitty"),
            live(64, "HOME", "hyprshot -m output"),
            live(64, "space", "rofi -show drun"),
        ];
        let next = suggest(&s, &notes(&s, &t, &theirs));
        let on = |a| next.keys.iter().find(|k| k.action == a).unwrap().enabled;
        assert!(on(Action::VolumeUp) && on(Action::ShotArea) && on(Action::SystemPanel));
        assert!(!on(Action::Notifications), "SUPER + N is theirs");
        assert!(!on(Action::ShotScreen), "they have one");
        assert!(!on(Action::Launcher), "they have one");
        assert!(!on(Action::SoundPanel), "no key is suggested");
    }

    #[test]
    fn settings_from_before_an_action_existed_gain_it() {
        let s: KeySettings =
            toml::from_str("[[keys]]\naction = \"lock\"\nkey = \" ALT + L \"\nenabled = true\n")
                .unwrap();
        let s = s.sanitized();
        assert_eq!(s.keys.len(), Action::ALL.len());
        assert_eq!(s.shots, SHOTS);
        let lock = s.keys.iter().find(|k| k.action == Action::Lock).unwrap();
        assert!(lock.enabled && lock.key == "ALT + L");
    }
}
