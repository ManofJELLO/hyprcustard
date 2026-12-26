//! hyprcustard's bar: a Quickshell config that ships with the app.
//!
//! Setting it up writes the bar's QML to `~/.config/quickshell/hyprcustard`,
//! which Quickshell runs as `qs -p <that folder>`, beside any config of the
//! user's own. The folder is the app's: it is rewritten when the app updates,
//! and a list of what was written ([`STAMP`]) lets removing it delete exactly
//! those files. The bar reads its settings from `bar.json` there and follows
//! a change at once. Its colors come from the Colors page, which writes them
//! beside it as `colors.json` like any other target; the bar watches that
//! file too, rather than leaving it to Quickshell's reload of the whole
//! config, which rebuilds the bar's windows and did not always fire.
//!
//! Quickshell itself is the user's to install: the page says which package,
//! and never runs a package manager.
//!
//! Starting it at login is a managed block in the Hyprland config, like the
//! wallpaper's: other bars' start lines can be handed over (commented out,
//! marked) and given back exactly.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::block::{self, Markers};
use crate::colors::Scheme;
use crate::error::{Error, Result};
use crate::model::lua_quote;
use crate::paths;
use crate::walls::startup::{has_word, lines_outside_blocks, movable, split_keep};

/// The Quickshell config's name: its folder under `quickshell/`.
pub const CONFIG_NAME: &str = "hyprcustard";

/// The bar's settings file, beside its QML.
pub const SETTINGS_FILE: &str = "bar.json";

/// The colors the Colors page writes for the bar.
pub const COLORS_FILE: &str = "colors.json";

/// What marks the folder as the app's: the version that wrote it, then each
/// file written, one per line.
pub const STAMP: &str = ".hyprcustard-bar";

/// The layer namespace of the bar itself, its tray menus and tooltips.
pub const BAR_LAYER: &str = "hyprcustard-bar";
/// The layer namespace of its launcher, power menu and panels, which open
/// over windows.
pub const MENU_LAYER: &str = "quickshell";
/// The layer namespace of its notification popups and their list.
pub const NOTIFY_LAYER: &str = "notifications";

/// The notification sound's file in the bar's folder.
pub const NOTIFY_SOUND: &str = "notify-click.wav";

/// What can play the notification sound, best first.
pub const SOUND_PLAYERS: &[&str] = &["pw-play", "paplay"];

/// The bar's QML, its shape shader and its notification sound, as shipped.
pub const FILES: &[(&str, &[u8])] = &[
    ("shell.qml", include_str!("../bar/shell.qml").as_bytes()),
    // The notification sound: a short metallic click, made for the app
    // (synthesized, so it is the app's own to ship).
    (NOTIFY_SOUND, include_bytes!("../bar/notify-click.wav")),
    ("Config.qml", include_str!("../bar/Config.qml").as_bytes()),
    ("Theme.qml", include_str!("../bar/Theme.qml").as_bytes()),
    ("Bar.qml", include_str!("../bar/Bar.qml").as_bytes()),
    ("BlurArea.qml", include_str!("../bar/BlurArea.qml").as_bytes()),
    ("Closing.qml", include_str!("../bar/Closing.qml").as_bytes()),
    ("Module.qml", include_str!("../bar/Module.qml").as_bytes()),
    ("Tooltip.qml", include_str!("../bar/Tooltip.qml").as_bytes()),
    ("Caret.qml", include_str!("../bar/Caret.qml").as_bytes()),
    ("AlertMark.qml", include_str!("../bar/AlertMark.qml").as_bytes()),
    ("TigerMark.qml", include_str!("../bar/TigerMark.qml").as_bytes()),
    ("BoomMark.qml", include_str!("../bar/BoomMark.qml").as_bytes()),
    ("VolumeMark.qml", include_str!("../bar/VolumeMark.qml").as_bytes()),
    ("CustardMark.qml", include_str!("../bar/CustardMark.qml").as_bytes()),
    ("ClockModule.qml", include_str!("../bar/ClockModule.qml").as_bytes()),
    ("WorkspacesModule.qml", include_str!("../bar/WorkspacesModule.qml").as_bytes()),
    ("WindowModule.qml", include_str!("../bar/WindowModule.qml").as_bytes()),
    ("MediaModule.qml", include_str!("../bar/MediaModule.qml").as_bytes()),
    ("TrayModule.qml", include_str!("../bar/TrayModule.qml").as_bytes()),
    ("TrayMenu.qml", include_str!("../bar/TrayMenu.qml").as_bytes()),
    ("VolumeModule.qml", include_str!("../bar/VolumeModule.qml").as_bytes()),
    ("Stats.qml", include_str!("../bar/Stats.qml").as_bytes()),
    ("Need.qml", include_str!("../bar/Need.qml").as_bytes()),
    ("TempReader.qml", include_str!("../bar/TempReader.qml").as_bytes()),
    ("StatTiles.qml", include_str!("../bar/StatTiles.qml").as_bytes()),
    ("Hotkeys.qml", include_str!("../bar/Hotkeys.qml").as_bytes()),
    ("Meter.qml", include_str!("../bar/Meter.qml").as_bytes()),
    ("LevelPopup.qml", include_str!("../bar/LevelPopup.qml").as_bytes()),
    ("Quiet.qml", include_str!("../bar/Quiet.qml").as_bytes()),
    ("Players.qml", include_str!("../bar/Players.qml").as_bytes()),
    ("Backlight.qml", include_str!("../bar/Backlight.qml").as_bytes()),
    ("NightLight.qml", include_str!("../bar/NightLight.qml").as_bytes()),
    ("Profiles.qml", include_str!("../bar/Profiles.qml").as_bytes()),
    ("Controls.qml", include_str!("../bar/Controls.qml").as_bytes()),
    ("temps.sh", include_str!("../bar/temps.sh").as_bytes()),
    ("BatteryModule.qml", include_str!("../bar/BatteryModule.qml").as_bytes()),
    ("BatteryWarning.qml", include_str!("../bar/BatteryWarning.qml").as_bytes()),
    ("Drives.qml", include_str!("../bar/Drives.qml").as_bytes()),
    ("BatteryMark.qml", include_str!("../bar/BatteryMark.qml").as_bytes()),
    ("laptop.sh", include_str!("../bar/laptop.sh").as_bytes()),
    ("NotificationCenter.qml", include_str!("../bar/NotificationCenter.qml").as_bytes()),
    ("NotificationPopups.qml", include_str!("../bar/NotificationPopups.qml").as_bytes()),
    ("PanelButton.qml", include_str!("../bar/PanelButton.qml").as_bytes()),
    ("PanelSwitch.qml", include_str!("../bar/PanelSwitch.qml").as_bytes()),
    ("Printing.qml", include_str!("../bar/Printing.qml").as_bytes()),
    ("NotificationPanel.qml", include_str!("../bar/NotificationPanel.qml").as_bytes()),
    ("NotificationBody.qml", include_str!("../bar/NotificationBody.qml").as_bytes()),
    ("NotesModule.qml", include_str!("../bar/NotesModule.qml").as_bytes()),
    ("LauncherModule.qml", include_str!("../bar/LauncherModule.qml").as_bytes()),
    ("Neu.qml", include_str!("../bar/Neu.qml").as_bytes()),
    ("Panel.qml", include_str!("../bar/Panel.qml").as_bytes()),
    ("Launcher.qml", include_str!("../bar/Launcher.qml").as_bytes()),
    ("PowerMenu.qml", include_str!("../bar/PowerMenu.qml").as_bytes()),
    ("Switcher.qml", include_str!("../bar/Switcher.qml").as_bytes()),
    ("Overview.qml", include_str!("../bar/Overview.qml").as_bytes()),
    ("WirelessMark.qml", include_str!("../bar/WirelessMark.qml").as_bytes()),
    ("WifiBackend.qml", include_str!("../bar/WifiBackend.qml").as_bytes()),
    ("WifiNm.qml", include_str!("../bar/WifiNm.qml").as_bytes()),
    ("Link.qml", include_str!("../bar/Link.qml").as_bytes()),
    ("WirelessModule.qml", include_str!("../bar/WirelessModule.qml").as_bytes()),
    ("WirelessPanel.qml", include_str!("../bar/WirelessPanel.qml").as_bytes()),
    ("SoundPanel.qml", include_str!("../bar/SoundPanel.qml").as_bytes()),
    ("SoundChoice.qml", include_str!("../bar/SoundChoice.qml").as_bytes()),
    ("SoundChooser.qml", include_str!("../bar/SoundChooser.qml").as_bytes()),
    ("SoundSlider.qml", include_str!("../bar/SoundSlider.qml").as_bytes()),
    ("Keyboard.qml", include_str!("../bar/Keyboard.qml").as_bytes()),
    ("KeyboardModule.qml", include_str!("../bar/KeyboardModule.qml").as_bytes()),
    ("Recorder.qml", include_str!("../bar/Recorder.qml").as_bytes()),
    ("RecordingModule.qml", include_str!("../bar/RecordingModule.qml").as_bytes()),
    ("neu.frag.qsb", include_bytes!("../bar/neu.frag.qsb")),
];

/// Where screen recordings go unless the Keys page says otherwise.
pub const RECORDINGS: &str = "~/Videos/Recordings";

/// Where notifications pop up: a corner, or the middle of the top or
/// bottom edge.
pub const NOTIFY_POSITIONS: &[&str] =
    &["top-right", "top-left", "top", "bottom-right", "bottom-left", "bottom"];

/// The modules, in the order they sit on the bar, with what the page calls
/// them.
pub const MODULES: &[(&str, &str)] = &[
    ("launcher", "Launcher"),
    ("clock", "Clock"),
    ("workspaces", "Workspaces"),
    ("window", "Window title"),
    ("media", "Media"),
    ("tray", "Tray"),
    ("keyboard", "Keyboard layout"),
    ("volume", "Volume"),
    ("wireless", "Wireless"),
    ("battery", "Battery"),
    ("notifications", "Notifications, stats and power"),
];

/// Modules there were once, with the one that does what each did: Wi-Fi and
/// Bluetooth share the Wireless mark, and the readings, the hotkeys, the
/// brightness, night light and power profile are in the notification panel,
/// whose mark can have a reading beside it and opens the power menu on a
/// right-click.
const NOW_IN: &[(&str, &str)] = &[
    ("cpu", "notifications"),
    ("memory", "notifications"),
    ("cpu_temp", "notifications"),
    ("gpu_temp", "notifications"),
    ("system", "notifications"),
    ("brightness", "notifications"),
    ("night_light", "notifications"),
    ("power_profile", "notifications"),
    ("power", "notifications"),
    ("bluetooth", "wireless"),
    ("network", "wireless"),
];

/// Mixers the volume module can open, best first.
const MIXERS: &[&str] = &["pwvucontrol", "pavucontrol", "pavucontrol-qt", "hyprpwcenter"];

/// What the volume can be drawn as, with what the page calls it.
pub const VOLUME_MARKS: &[(&str, &str)] = &[
    ("orange", "Shouting tiger"),
    ("mono", "Shouting tiger, black and white"),
    ("boombox", "Boom box"),
    ("boombox-mono", "Boom box, black and white"),
];

/// What can stand beside the notification mark, with what the page calls it.
pub const STATS: &[(&str, &str)] = &[
    ("none", "Nothing"),
    ("cpu_temp", "CPU temperature"),
    ("gpu_temp", "GPU temperature"),
    ("cpu", "CPU load"),
    ("memory", "Memory in use"),
];

/// Wi-Fi apps with a window of their own, best first: NetworkManager's
/// editor, iwd's.
const WIFI_APPS: &[&str] = &["nm-connection-editor", "iwgtk"];

/// Wi-Fi apps that run in a terminal: NetworkManager's, iwd's.
const WIFI_TUIS: &[&str] = &["nmtui", "impala"];

/// Bluetooth apps with a window of their own, best first.
const BLUETOOTH_APPS: &[&str] = &["blueman-manager", "overskride", "blueberry"];

/// Screen lockers, best first, with the command that locks at once.
pub const LOCKERS: &[(&str, &str)] =
    &[("hyprlock", "hyprlock"), ("swaylock", "swaylock -f"), ("gtklock", "gtklock -d")];

/// The power menu's commands when neither the page nor the machine names
/// one. Log out asks the watcher's program, which ends the session the way
/// it was started: `uwsm stop` under uwsm, else Hyprland's exit
/// ([`crate::uwsm::logout`]).
pub const POWER_DEFAULTS: &[(&str, &str)] = &[
    ("lock", "loginctl lock-session"),
    ("logout", "custard-watch --logout"),
    ("suspend", "systemctl suspend"),
    ("reboot", "systemctl reboot"),
    ("shutdown", "systemctl poweroff"),
];

/// Bluetooth apps that run in a terminal.
const BLUETOOTH_TUIS: &[&str] = &["bluetui", "bluetuith"];

/// The Bar page's choices, kept in the app's settings and written to
/// [`SETTINGS_FILE`] for the bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarSettings {
    /// Monitors to show it on, by name. Empty is every monitor.
    pub monitors: Vec<String>,
    /// `top` or `bottom`.
    pub position: String,
    /// The bar's own height, in pixels.
    pub height: u32,
    /// Space between the bar and the screen's edge.
    pub edge_margin: u32,
    /// Space between the bar and the screen's sides.
    pub side_margin: u32,
    /// Space the bar keeps clear on its window side, past its box: windows
    /// start that much further away, and its shadow fades out there.
    pub window_gap: u32,
    /// How opaque the background is, 0 to 1.
    pub opacity: f64,
    /// The font family. Empty follows Qt's (qt6ct's or the desktop's).
    pub font: String,
    /// The text size, in pixels.
    pub font_size: u32,
    /// `auto` (Nerd Font icons when one is installed), `glyphs` or `text`.
    pub icons: String,
    /// Ids from [`MODULES`] that are shown.
    pub modules: Vec<String>,
    /// The clock, as a Qt date format.
    pub clock_format: String,
    /// Each bar lists only its own monitor's workspaces.
    pub workspaces_per_monitor: bool,
    /// Labels for workspaces 1, 2, 3...; an empty or missing one shows the
    /// workspace's name.
    pub workspace_labels: Vec<String>,
    /// The media player to show, by part of its name. Empty: whichever plays.
    pub player: String,
    /// Whether right-clicking the volume opens the bar's own sound panel
    /// (outputs, inputs and the apps playing), drawn in the bar's style.
    /// Off: it runs [`BarSettings::mixer`].
    pub sound_panel: bool,
    /// What right-clicking the volume runs when the sound panel is off, and
    /// what the panel's link opens. Empty: a mixer that is installed.
    pub mixer: String,
    /// The volume's drawing, one of [`VOLUME_MARKS`]. Named for the first
    /// there was, the tiger, as settings and themes have it.
    pub volume_tiger: String,
    /// The reading beside the notification mark: an id from [`STATS`].
    pub stat: String,
    /// The reading beside the mark of the System module there was up to
    /// 0.36, in files from then. [`BarSettings::sanitized`] makes it
    /// [`BarSettings::stat`], where that module was on the bar.
    #[serde(skip_serializing)]
    pub system_stat: Option<String>,
    /// Whether the bar pops up the volume and the brightness for a moment
    /// when a key changes them.
    pub level_popup: bool,
    /// What clicking Bluetooth runs. Empty: a Bluetooth app that is installed.
    pub bluetooth: String,
    /// How warm the night light makes the screen, in kelvin. Under 6500,
    /// which is how the bar tells hyprsunset's colors are off.
    pub night_light_temperature: u32,
    /// Whether the bar serves notifications: its popups, its list and its
    /// bell. Off until asked for, since another daemon may serve them.
    pub notifications: bool,
    /// The corner (or edge) popups and the list open in: one of
    /// [`NOTIFY_POSITIONS`].
    pub notify_position: String,
    /// How long a popup stays, in seconds, when its app does not say.
    pub notify_timeout: u32,
    /// A popup's width, in pixels.
    pub notify_width: u32,
    /// How many popups show at once; the rest go to the list.
    pub notify_max: u32,
    /// Whether a notification plays the bar's click as it comes in.
    pub notify_sound: bool,
    /// Whether print jobs show on the notification mark and in its list.
    pub print_status: bool,
    /// Whether a notification says when one is printed.
    pub print_done: bool,
    /// Whether a notification warns when the battery is low, and again
    /// when it is nearly empty.
    pub battery_warning: bool,
    /// Whether the notification panel lists drives that are plugged in.
    pub drives: bool,
    /// Whether a drive plugged in is mounted by itself.
    pub drive_automount: bool,
    /// The folder screen recordings go in; `~` is the home folder.
    pub recordings: String,
    /// Whether a recording has the sound the computer plays.
    pub record_audio: bool,
    /// What the launcher puts before an app that runs in a terminal, such as
    /// `kitty -e`. Empty: a terminal that is installed.
    pub terminal: String,
    /// The power menu's Lock. Empty: the locker [`Machine`] found, else
    /// `loginctl lock-session`. Each of these is left out of the menu when
    /// the bar is given an empty command.
    pub power_lock: String,
    /// Log out. Empty: Hyprland's exit dispatcher.
    pub power_logout: String,
    /// Suspend. Empty: `systemctl suspend`.
    pub power_suspend: String,
    /// Reboot. Empty: `systemctl reboot`.
    pub power_reboot: String,
    /// Shut down. Empty: `systemctl poweroff`.
    pub power_shutdown: String,
    /// `app`: the same as hyprcustard's window (its Settings style);
    /// `flat`; `neumorphic`: raised and pressed-in shapes with soft
    /// shadows; `neubrutalism`: thick outlines and hard, offset shadows; or
    /// `acrylic`: frosted sheets over the blurred desktop.
    pub style: String,
    /// `auto` (the color scheme's own), `light` or `dark`. A scheme of the
    /// other kind is built for the bar from the same seed color.
    pub mode: String,
    /// Where the launcher and power menu open: `center`, or a side or
    /// corner (`top`, `top-left`, ... `bottom-right`).
    pub menu_position: String,
    /// Their space from the screen's edges, when not centered.
    pub menu_margin: u32,
    /// The monitor they open on, by name. Empty: the focused one.
    pub menu_monitor: String,
    /// The launcher's width, in pixels.
    pub launcher_width: u32,
    /// How many apps the launcher lists at once.
    pub launcher_rows: u32,
    /// Whether the launcher shows the apps' icons. A grid always does.
    pub launcher_icons: bool,
    /// `list`, or `grid`: icons with their names under them.
    pub launcher_layout: String,
    /// How many rows of apps the grid shows at once.
    pub launcher_grid_rows: u32,
    /// The grid's icon size, in pixels; the columns follow from it and the
    /// launcher's width.
    pub launcher_icon_size: u32,
    /// The power menu's buttons, by id from [`POWER_ITEMS`], in that order.
    pub power_items: Vec<String>,
    /// `row` or `column`.
    pub power_layout: String,
    /// Whether the power menu's buttons have icons (with a Nerd Font).
    pub power_icons: bool,
    /// The launcher draws its caret in the style: hyprcustard's Settings
    /// choice, for every text field, filled in by [`BarSettings::drawn`]'s
    /// caller rather than kept with the bar's own choices.
    #[serde(skip)]
    pub caret: bool,
    /// Whether a Hyprland rule blurs behind the bar's layer, and behind its
    /// notifications'. Then the bar names the region to blur, its sheets,
    /// so their shadows stay clear of it, whatever the rule's
    /// `ignore_alpha`. Filled in from the rules by the caller, like `caret`:
    /// a region turns blur on by itself, so the bar sends one only where a
    /// rule already asks for blur.
    #[serde(skip)]
    pub blur: bool,
    /// The same, for the layer of its launcher, power menu and panels.
    #[serde(skip)]
    pub menu_blur: bool,
    /// The same, for the notifications' layer.
    #[serde(skip)]
    pub notify_blur: bool,
}

/// The power menu's buttons, in their order, with what the page calls them.
pub const POWER_ITEMS: &[(&str, &str)] = &[
    ("lock", "Lock"),
    ("logout", "Log out"),
    ("suspend", "Suspend"),
    ("reboot", "Reboot"),
    ("shutdown", "Shut down"),
];

/// The bar's styles. `app` draws it in hyprcustard's own window style.
pub const BAR_STYLES: &[&str] = &["app", "flat", "neumorphic", "neubrutalism", "acrylic"];

/// Where the menus can open.
pub const MENU_POSITIONS: &[&str] = &[
    "top-left",
    "top",
    "top-right",
    "left",
    "center",
    "right",
    "bottom-left",
    "bottom",
    "bottom-right",
];

impl Default for BarSettings {
    fn default() -> Self {
        Self {
            monitors: Vec::new(),
            position: "top".into(),
            height: 36,
            edge_margin: 4,
            side_margin: 0,
            window_gap: 0,
            opacity: 1.0,
            font: String::new(),
            font_size: 11,
            icons: "auto".into(),
            modules: MODULES.iter().map(|(id, _)| id.to_string()).collect(),
            clock_format: "ddd MM/dd  h:mm AP".into(),
            workspaces_per_monitor: false,
            workspace_labels: Vec::new(),
            player: String::new(),
            sound_panel: true,
            mixer: String::new(),
            volume_tiger: "orange".into(),
            stat: "none".into(),
            system_stat: None,
            level_popup: true,
            bluetooth: String::new(),
            night_light_temperature: 4000,
            notifications: false,
            notify_position: "top-right".into(),
            notify_timeout: 6,
            notify_width: 380,
            notify_max: 4,
            notify_sound: false,
            print_status: true,
            battery_warning: true,
            drives: true,
            drive_automount: true,
            recordings: RECORDINGS.into(),
            record_audio: false,
            print_done: false,
            terminal: String::new(),
            power_lock: String::new(),
            power_logout: String::new(),
            power_suspend: String::new(),
            power_reboot: String::new(),
            power_shutdown: String::new(),
            style: "app".into(),
            mode: "auto".into(),
            menu_position: "center".into(),
            menu_margin: 12,
            menu_monitor: String::new(),
            launcher_width: 600,
            launcher_rows: 8,
            launcher_icons: true,
            launcher_layout: "list".into(),
            launcher_grid_rows: 4,
            launcher_icon_size: 48,
            power_items: POWER_ITEMS.iter().map(|(id, _)| id.to_string()).collect(),
            power_layout: "row".into(),
            power_icons: true,
            caret: false,
            blur: false,
            menu_blur: false,
            notify_blur: false,
        }
    }
}

impl BarSettings {
    /// Within the ranges the page offers, with unknown values put right.
    pub fn sanitized(mut self) -> Self {
        if self.position != "bottom" {
            self.position = "top".into();
        }
        self.height = self.height.clamp(20, 80);
        self.edge_margin = self.edge_margin.min(200);
        self.side_margin = self.side_margin.min(2000);
        self.window_gap = self.window_gap.min(40);
        self.opacity = if self.opacity.is_finite() { self.opacity.clamp(0.0, 1.0) } else { 1.0 };
        self.font_size = self.font_size.clamp(6, 40);
        if !["auto", "glyphs", "text"].contains(&self.icons.as_str()) {
            self.icons = "auto".into();
        }
        self.move_modules();
        let mut seen: Vec<String> = Vec::new();
        self.modules.retain(|m| {
            let keep = MODULES.iter().any(|(id, _)| id == m) && !seen.contains(m);
            seen.push(m.clone());
            keep
        });
        self.monitors.retain(|m| !m.trim().is_empty());
        if self.clock_format.trim().is_empty() {
            self.clock_format = BarSettings::default().clock_format;
        }
        self.recordings = self.recordings.trim().to_string();
        if self.recordings.is_empty() {
            self.recordings = RECORDINGS.into();
        }
        self.workspace_labels.truncate(20);
        if !BAR_STYLES.contains(&self.style.as_str()) {
            self.style = "flat".into();
        }
        if !["auto", "light", "dark"].contains(&self.mode.as_str()) {
            self.mode = "auto".into();
        }
        if !MENU_POSITIONS.contains(&self.menu_position.as_str()) {
            self.menu_position = "center".into();
        }
        self.menu_margin = self.menu_margin.min(400);
        self.menu_monitor = self.menu_monitor.trim().to_string();
        self.launcher_width = self.launcher_width.clamp(320, 1600);
        self.launcher_rows = self.launcher_rows.clamp(3, 20);
        if self.launcher_layout != "grid" {
            self.launcher_layout = "list".into();
        }
        self.launcher_grid_rows = self.launcher_grid_rows.clamp(2, 10);
        self.launcher_icon_size = self.launcher_icon_size.clamp(24, 128);
        self.night_light_temperature = self.night_light_temperature.clamp(1000, 6000);
        if !NOTIFY_POSITIONS.contains(&self.notify_position.as_str()) {
            self.notify_position = "top-right".into();
        }
        self.notify_timeout = self.notify_timeout.clamp(2, 60);
        self.notify_width = self.notify_width.clamp(280, 700);
        self.notify_max = self.notify_max.clamp(1, 10);
        // Kept in the menu's own order, once each.
        let chosen = std::mem::take(&mut self.power_items);
        self.power_items = POWER_ITEMS
            .iter()
            .filter(|(id, _)| chosen.iter().any(|c| c == id))
            .map(|(id, _)| id.to_string())
            .collect();
        if self.power_layout != "column" {
            self.power_layout = "row".into();
        }
        if !STATS.iter().any(|(id, _)| *id == self.stat) {
            self.stat = "none".into();
        }
        if !VOLUME_MARKS.iter().any(|(id, _)| *id == self.volume_tiger) {
            self.volume_tiger = "orange".into();
        }
        self
    }
}

impl BarSettings {
    /// For settings from when there were more modules: each is now the one in
    /// [`NOW_IN`], and the reading the bar had is beside the notification
    /// mark.
    fn move_modules(&mut self) {
        let was = self.system_stat.take();
        if let Some(stat) = old_stat(&self.modules, was.as_deref()) {
            self.stat = stat;
        }
        for m in &mut self.modules {
            if let Some((_, now)) = NOW_IN.iter().find(|(was, _)| was == m) {
                *m = now.to_string();
            }
        }
    }

    /// These settings as the bar is given them: `app` becomes the style
    /// hyprcustard's own window is drawn in, `app_style`.
    pub fn drawn(&self, app_style: &str) -> BarSettings {
        let mut out = self.clone();
        if out.style == "app" {
            out.style = match app_style {
                "neumorphic" | "neubrutalism" | "acrylic" => app_style,
                _ => "neumorphic",
            }
            .into();
        }
        out
    }
}

/// The reading a bar from before [`BarSettings::stat`] showed: its System
/// module's, else the first that was a module of its own. `None` for a bar
/// that had neither, which shows none now.
pub fn old_stat(modules: &[String], system_stat: Option<&str>) -> Option<String> {
    if modules.iter().any(|m| m == "system") {
        return Some(system_stat.unwrap_or("cpu_temp").to_string());
    }
    modules.iter().find(|m| STATS.iter().any(|(id, _)| id == m)).cloned()
}

/// What the bar needs that depends on the machine: worked out when its
/// settings are written, so the bar itself never has to look.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Machine {
    /// Whether a Nerd Font is installed, for the icons.
    pub nerd_font: bool,
    /// The mixer found, as a command.
    pub mixer: Option<String>,
    /// The Bluetooth app found, as a command.
    pub bluetooth: Option<String>,
    /// The Wi-Fi app found, as a command: what the wireless panel offers for
    /// what it does not do itself, such as an enterprise network.
    pub wifi_app: Option<String>,
    /// The terminal found, as the command an app's own command follows.
    pub terminal: Option<String>,
    /// The screen locker found, as a command.
    pub lock: Option<String>,
    /// What plays the notification sound: PipeWire's `pw-play`, else
    /// PulseAudio's `paplay`.
    pub sound_player: Option<String>,
    /// Whether `pw-dump` (PipeWire) and `wpctl` (WirePlumber) are there,
    /// which the sound panel reads and switches a card's profile with: a
    /// Bluetooth headset between headphones and headset.
    pub profiles: bool,
    /// Whether `pw-metadata` and `pw-dump` (PipeWire) are there, which the
    /// sound panel sends an app to a device of its own with.
    pub routes: bool,
    /// What the battery and the notification panel's settings need, for the page to say what is missing.
    pub laptop: Laptop,
    /// udisks' udisksctl, which the notification panel's drives work with.
    pub udisks: bool,
}

/// What the Battery module and the notification panel's brightness, power
/// profile and night light work with. The bar looks again for itself when it
/// starts.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Laptop {
    /// A battery that powers the machine (not a mouse's or a UPS's).
    pub battery: bool,
    /// A screen backlight. A desktop's monitors have none.
    pub backlight: bool,
    /// A power profiles service: power-profiles-daemon or tuned-ppd.
    pub profiles: bool,
    /// hyprsunset, for the night light.
    pub sunset: bool,
    /// When UPower calls the battery low and nearly empty, and what it
    /// does when it runs out: the bar warns by the same.
    pub policy: BatteryPolicy,
}

/// UPower's battery levels, from its config: the low battery warning goes
/// by them, so it agrees with what the machine does at the end.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BatteryPolicy {
    /// By the charge left (else by the time left).
    pub by_percent: bool,
    /// Percent left at which the battery is low.
    pub low: f64,
    /// Percent left at which it is nearly empty.
    pub critical: f64,
    /// Percent left at which UPower acts.
    pub action: f64,
    /// Seconds left at which it is low, when it goes by time.
    pub time_low: u32,
    /// Seconds left at which it is nearly empty.
    pub time_critical: u32,
    /// Seconds left at which UPower acts.
    pub time_action: u32,
    /// What UPower does at the action level: `HybridSleep`, `Hibernate`,
    /// `PowerOff`, `Suspend` or `Ignore`.
    pub critical_action: String,
}

impl Default for BatteryPolicy {
    /// UPower's own, when its config says nothing.
    fn default() -> Self {
        Self {
            by_percent: true,
            low: 20.0,
            critical: 5.0,
            action: 2.0,
            time_low: 1200,
            time_critical: 300,
            time_action: 120,
            critical_action: "HybridSleep".into(),
        }
    }
}

impl BatteryPolicy {
    /// UPower's config and its drop-ins, with `root` standing in for `/`.
    pub fn read(root: &Path) -> Self {
        let main = root.join("etc/UPower/UPower.conf");
        let mut drops: Vec<PathBuf> = std::fs::read_dir(root.join("etc/UPower/UPower.conf.d"))
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        drops.retain(|p| p.extension().is_some_and(|e| e == "conf"));
        drops.sort();
        let mut out = Self::default();
        for file in std::iter::once(main).chain(drops) {
            out.apply(&std::fs::read_to_string(file).unwrap_or_default());
        }
        out
    }

    fn apply(&mut self, text: &str) {
        let mut in_upower = false;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_upower = line == "[UPower]";
                continue;
            }
            let Some((key, value)) = line.split_once('=').filter(|_| in_upower) else { continue };
            let value = value.trim();
            let percent = |slot: &mut f64| {
                if let Some(v) = value.parse::<f64>().ok().filter(|v| (0.0..=100.0).contains(v)) {
                    *slot = v;
                }
            };
            let secs = |slot: &mut u32| {
                if let Ok(v) = value.parse::<u32>() {
                    *slot = v;
                }
            };
            match key.trim() {
                // GLib's booleans: false or 0.
                "UsePercentageForPolicy" => {
                    self.by_percent = !(value.eq_ignore_ascii_case("false") || value == "0")
                }
                "PercentageLow" => percent(&mut self.low),
                "PercentageCritical" => percent(&mut self.critical),
                "PercentageAction" => percent(&mut self.action),
                "TimeLow" => secs(&mut self.time_low),
                "TimeCritical" => secs(&mut self.time_critical),
                "TimeAction" => secs(&mut self.time_action),
                "CriticalPowerAction" if !value.is_empty() => {
                    self.critical_action = value.to_string()
                }
                _ => {}
            }
        }
    }
}

impl Laptop {
    /// Look, with `root` standing in for `/`.
    pub fn detect(root: &Path) -> Self {
        let entries = |dir: &str| -> Vec<PathBuf> {
            std::fs::read_dir(root.join(dir))
                .map(|d| d.flatten().map(|e| e.path()).collect())
                .unwrap_or_default()
        };
        let read = |p: PathBuf| std::fs::read_to_string(p).unwrap_or_default().trim().to_string();
        let battery = entries("sys/class/power_supply")
            .into_iter()
            .any(|p| read(p.join("type")) == "Battery" && read(p.join("scope")) != "Device");
        let backlight =
            entries("sys/class/backlight").into_iter().any(|p| p.join("max_brightness").exists());
        let profiles = ["usr/share/dbus-1/system-services", "etc/dbus-1/system-services"]
            .iter()
            .flat_map(|dir| {
                ["net.hadess.PowerProfiles", "org.freedesktop.UPower.PowerProfiles"]
                    .map(|name| root.join(dir).join(format!("{name}.service")))
            })
            .any(|p| p.exists());
        Self { battery, backlight, profiles, sunset: false, policy: BatteryPolicy::read(root) }
    }
}

impl Machine {
    /// Look.
    pub fn detect() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        let first =
            |list: &[&str]| list.iter().find(|p| paths::which(p).is_some()).map(|p| p.to_string());
        // An app with a window of its own, else one that runs in a terminal.
        let app_or_tui = |apps: &[&str], tuis: &[&str]| {
            first(apps).or_else(|| {
                let tui = tuis.iter().find(|p| paths::which(p).is_some())?;
                let (term, args) = crate::hyprpm::terminal()?;
                let mut argv = vec![term.to_string_lossy().into_owned()];
                argv.extend(args);
                argv.push(tui.to_string());
                Some(
                    argv.iter()
                        .map(|a| crate::walls::startup::quote(a))
                        .collect::<Vec<_>>()
                        .join(" "),
                )
            })
        };
        let bluetooth = app_or_tui(BLUETOOTH_APPS, BLUETOOTH_TUIS);
        let wifi_app = app_or_tui(WIFI_APPS, WIFI_TUIS);
        let terminal = crate::hyprpm::terminal().map(|(term, args)| {
            std::iter::once(term.to_string_lossy().into_owned())
                .chain(args)
                .map(|a| crate::walls::startup::quote(&a))
                .collect::<Vec<_>>()
                .join(" ")
        });
        let lock =
            LOCKERS.iter().find(|(p, _)| paths::which(p).is_some()).map(|(_, c)| c.to_string());
        let laptop = Laptop {
            sunset: paths::which("hyprsunset").is_some(),
            ..Laptop::detect(Path::new("/"))
        };
        Self {
            nerd_font: nerd_font(),
            mixer: first(MIXERS),
            bluetooth,
            wifi_app,
            terminal,
            lock,
            sound_player: first(SOUND_PLAYERS),
            profiles: paths::which("pw-dump").is_some() && paths::which("wpctl").is_some(),
            routes: paths::which("pw-metadata").is_some() && paths::which("pw-dump").is_some(),
            laptop,
            udisks: paths::which("udisksctl").is_some(),
        }
    }
}

/// Whether fontconfig knows a Nerd Font.
fn nerd_font() -> bool {
    Command::new("fc-list")
        .args([":", "family"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains("nerd font"))
        .unwrap_or(false)
}

/// The bar's folder.
pub fn dir(config_home: &Path) -> PathBuf {
    config_home.join("quickshell").join(CONFIG_NAME)
}

/// Quickshell's program, `qs` or `quickshell`.
pub fn program() -> Option<PathBuf> {
    paths::which("qs").or_else(|| paths::which("quickshell"))
}

/// The command that starts the bar. It names the folder by path: with a
/// `shell.qml` of the user's own directly in `~/.config/quickshell`,
/// Quickshell takes that whole folder as one config and `-c hyprcustard`
/// finds nothing.
pub fn start_command(program: &Path, config_home: &Path) -> String {
    let name = program.file_name().map(|n| n.to_string_lossy().into_owned());
    format!(
        "{} -p {}",
        name.as_deref().unwrap_or("qs"),
        crate::walls::startup::quote(&dir(config_home).to_string_lossy())
    )
}

/// Whether the bar is set up: the folder holds the app's stamp.
pub fn installed(config_home: &Path) -> bool {
    dir(config_home).join(STAMP).is_file()
}

/// The version that wrote the bar's files, and the files it wrote.
fn read_stamp(config_home: &Path) -> Option<(String, Vec<String>)> {
    let text = std::fs::read_to_string(dir(config_home).join(STAMP)).ok()?;
    let mut lines = text.lines();
    let version = lines.next()?.trim().to_string();
    Some((version, lines.map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()))
}

/// The version that wrote the installed files, if they are installed.
pub fn installed_version(config_home: &Path) -> Option<String> {
    read_stamp(config_home).map(|(v, _)| v)
}

/// Write the bar's QML and stamp, leaving its settings and colors alone, and
/// take out any file an older version wrote that this one no longer ships.
fn write_files(config_home: &Path) -> Result<()> {
    let dir = dir(config_home);
    std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
    let old: Vec<String> = read_stamp(config_home).map(|(_, f)| f).unwrap_or_default();
    for (name, bytes) in write_order(|name| dir.join(name).exists()) {
        paths::write_atomic_bytes(&dir.join(name), bytes)?;
    }
    for gone in old.iter().filter(|o| !FILES.iter().any(|(n, _)| n == o)) {
        // Only a plain file name from the stamp, never a path.
        if !gone.contains('/') && gone != ".." {
            let _ = std::fs::remove_file(dir.join(gone));
        }
    }
    let mut stamp = format!("{}\n", crate::VERSION);
    for (name, _) in FILES {
        stamp.push_str(name);
        stamp.push('\n');
    }
    paths::write_atomic(&dir.join(STAMP), &stamp)
}

/// The order to write [`FILES`] in, so a running bar never loads a mix it
/// cannot use. Quickshell reloads as soon as a file it has loaded changes,
/// even in the middle of an update. So the files it has not seen yet go
/// first (writing them sets off nothing, and they are there when a changed
/// file names them), then the ones it has, and `shell.qml` last, so the
/// final reload sees every file as it now is.
fn write_order(exists: impl Fn(&str) -> bool) -> Vec<(&'static str, &'static [u8])> {
    let mut files: Vec<(&str, &[u8])> = FILES.to_vec();
    files.sort_by_key(|(name, _)| (*name == "shell.qml", exists(name)));
    files
}

/// Set the bar up: its QML, its settings and its colors.
///
/// Refused when the folder holds a Quickshell config that is not the app's,
/// which would be overwritten.
pub fn install(
    config_home: &Path,
    settings: &BarSettings,
    machine: &Machine,
    scheme: &Scheme,
) -> Result<()> {
    let dir = dir(config_home);
    if !installed(config_home) && dir.join("shell.qml").exists() {
        return Err(Error::other(format!(
            "{} already holds a Quickshell config that is not hyprcustard's. Move it \
             elsewhere and try again",
            paths::contract(&dir)
        )));
    }
    write_files(config_home)?;
    write_settings(config_home, settings, machine)?;
    write_colors(config_home, scheme)
}

/// Whether the app is newer than the bar's files, so they are to be
/// rewritten. An older app leaves a newer bar alone: it would put back older
/// files, and take out the ones only the newer version has.
pub fn stale(config_home: &Path) -> bool {
    installed_version(config_home).is_some_and(|v| newer(crate::VERSION, &v))
}

/// Rewrite the QML when the app is newer than the files. Returns whether it
/// did.
pub fn update_if_stale(config_home: &Path) -> Result<bool> {
    if !stale(config_home) {
        return Ok(false);
    }
    write_files(config_home).map(|()| true)
}

/// Whether [`update_if_stale`] is about to give the bar a layer name its
/// installed files do not have: up to 0.37.0 it shared [`MENU_LAYER`] with
/// its launcher and panels. The rules for it then have to come along.
pub fn renames_its_layer(config_home: &Path) -> bool {
    stale(config_home)
        && std::fs::read_to_string(dir(config_home).join("Bar.qml"))
            .is_ok_and(|qml| !qml.contains(&format!("\"{BAR_LAYER}\"")))
}

/// Whether version `a` comes after `b`, by their dotted numbers. A version
/// that is not numbers counts as older than any that is.
fn newer(a: &str, b: &str) -> bool {
    let parse = |v: &str| -> Option<Vec<u64>> {
        v.trim().trim_start_matches('v').split('.').map(|p| p.parse().ok()).collect()
    };
    match (parse(a), parse(b)) {
        (Some(a), Some(b)) => a > b,
        (Some(_), None) => true,
        _ => false,
    }
}

/// The colors file, for a scheme.
pub fn write_colors(config_home: &Path, scheme: &Scheme) -> Result<()> {
    paths::write_atomic(
        &dir(config_home).join(COLORS_FILE),
        &crate::colors::targets::render("bar", scheme, 1.0),
    )
}

/// What [`SETTINGS_FILE`] holds: the settings, with what is left to the
/// machine filled in.
pub fn settings_json(settings: &BarSettings, machine: &Machine) -> serde_json::Value {
    let glyphs = match settings.icons.as_str() {
        "glyphs" => true,
        "text" => false,
        _ => machine.nerd_font,
    };
    let pick = |mine: &str, found: &Option<String>| {
        if mine.trim().is_empty() {
            found.clone().unwrap_or_default()
        } else {
            mine.trim().to_string()
        }
    };
    let mut out = json!({
        "monitors": settings.monitors,
        "position": settings.position,
        "height": settings.height,
        "edge_margin": settings.edge_margin,
        "side_margin": settings.side_margin,
        "window_gap": settings.window_gap,
        "opacity": settings.opacity,
        "font": settings.font,
        "font_size": settings.font_size,
        "glyphs": glyphs,
        "modules": settings.modules,
        "clock_format": settings.clock_format,
        "workspaces_per_monitor": settings.workspaces_per_monitor,
        "workspace_labels": settings.workspace_labels,
        "player": settings.player,
        "mixer": pick(&settings.mixer, &machine.mixer),
        "bluetooth": pick(&settings.bluetooth, &machine.bluetooth),
        "night_light_temperature": settings.night_light_temperature,
        "notifications": settings.notifications,
        "notify_position": settings.notify_position,
        "notify_timeout": settings.notify_timeout,
        "notify_width": settings.notify_width,
        "notify_max": settings.notify_max,
        "notify_sound": settings.notify_sound,
        "notify_player": machine.sound_player.clone().unwrap_or_default(),
        "terminal": pick(&settings.terminal, &machine.terminal),
        "power": power_commands(settings, machine),
        "style": settings.style,
        "mode": settings.mode,
        "menu_position": settings.menu_position,
        "menu_margin": settings.menu_margin,
        "menu_monitor": settings.menu_monitor,
        "launcher_width": settings.launcher_width,
        "launcher_rows": settings.launcher_rows,
        "launcher_icons": settings.launcher_icons,
        "launcher_layout": settings.launcher_layout,
        "launcher_grid_rows": settings.launcher_grid_rows,
        "launcher_icon_size": settings.launcher_icon_size,
        "power_items": settings.power_items,
        "power_layout": settings.power_layout,
        "power_icons": settings.power_icons,
    });
    // What joins a Wi-Fi network where iwd runs it.
    out["watcher"] = json!(crate::colors::follow::binary());
    // hyprcustard itself, for a right-click on the launcher.
    out["app"] = json!(app_binary().unwrap_or_default());
    // Added apart: the object is as big as json! will build in one go.
    out["caret"] = json!(settings.caret);
    out["blur"] = json!(settings.blur);
    out["menu_blur"] = json!(settings.menu_blur);
    out["notify_blur"] = json!(settings.notify_blur);
    out["print_status"] = json!(settings.print_status);
    out["print_done"] = json!(settings.print_done);
    out["battery_warning"] = json!(settings.battery_warning);
    out["battery_policy"] = json!(machine.laptop.policy);
    out["drives"] = json!(settings.drives);
    out["drive_automount"] = json!(settings.drive_automount);
    out["drives_tools"] = json!(machine.udisks);
    out["recordings"] = json!(paths::expand(&settings.recordings).to_string_lossy());
    out["record_audio"] = json!(settings.record_audio);
    out["volume_tiger"] = json!(settings.volume_tiger);
    out["stat"] = json!(settings.stat);
    out["level_popup"] = json!(settings.level_popup);
    out["sound_panel"] = json!(settings.sound_panel);
    out["profile_tools"] = json!(machine.profiles);
    out["route_tools"] = json!(machine.routes);
    out["wifi_app"] = json!(machine.wifi_app.clone().unwrap_or_default());
    out
}

/// hyprcustard's own program: this one, or the one on the path.
fn app_binary() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .filter(|p| p.file_name().is_some_and(|n| n == "hyprcustard"))
        .or_else(|| paths::which("hyprcustard"))
}

/// The power menu's commands, each the page's, else the machine's, else
/// the usual one.
pub fn power_commands(settings: &BarSettings, machine: &Machine) -> serde_json::Value {
    let fallback = |id: &str| {
        POWER_DEFAULTS
            .iter()
            .find(|(k, _)| *k == id)
            .map(|(_, c)| c.to_string())
            .unwrap_or_default()
    };
    let pick = |mine: &str, id: &str| {
        let mine = mine.trim();
        if !mine.is_empty() {
            return mine.to_string();
        }
        match id {
            "lock" => machine.lock.clone().unwrap_or_else(|| fallback(id)),
            _ => fallback(id),
        }
    };
    json!({
        "lock": pick(&settings.power_lock, "lock"),
        "logout": pick(&settings.power_logout, "logout"),
        "suspend": pick(&settings.power_suspend, "suspend"),
        "reboot": pick(&settings.power_reboot, "reboot"),
        "shutdown": pick(&settings.power_shutdown, "shutdown"),
    })
}

/// Write [`SETTINGS_FILE`], which a running bar follows at once.
///
/// Not into files an older version wrote: their QML can read the same keys
/// another way. A bar from 0.37.0 took `blur` for its launcher and panels'
/// layer, which this version's `blur` is not, so it stopped naming its blur
/// region and a low `ignore_alpha` rule blurred its shadows solid. Its
/// settings are written with its new files ([`update_if_stale`]'s callers).
pub fn write_settings(config_home: &Path, settings: &BarSettings, machine: &Machine) -> Result<()> {
    if stale(config_home) {
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&settings_json(settings, machine))?;
    paths::write_atomic(&dir(config_home).join(SETTINGS_FILE), &format!("{text}\n"))
}

/// Take the bar's files out: exactly the ones the stamp lists, its settings,
/// colors and stamp, then the folder if that leaves it empty. Anything else
/// the user put there stays.
pub fn uninstall(config_home: &Path) -> Result<()> {
    let dir = dir(config_home);
    let Some((_, files)) = read_stamp(config_home) else { return Ok(()) };
    let ours = files
        .iter()
        .map(String::as_str)
        .chain([SETTINGS_FILE, COLORS_FILE, STAMP])
        .filter(|n| !n.contains('/') && *n != "..");
    for name in ours {
        let p = dir.join(name);
        if p.exists() {
            std::fs::remove_file(&p).map_err(|e| Error::io(&p, e))?;
        }
    }
    // Fails, harmlessly, when the user left something of their own there.
    let _ = std::fs::remove_dir(&dir);
    Ok(())
}

/// Running Quickshells that run the bar.
pub fn running_pids(config_home: &Path) -> Vec<u32> {
    let root = config_home.join("quickshell");
    let mine = dir(config_home);
    let mut pids = crate::procs::named("qs");
    pids.extend(crate::procs::named("quickshell"));
    pids.into_iter()
        .filter(|pid| {
            let Ok(raw) = std::fs::read(format!("/proc/{pid}/cmdline")) else { return false };
            let args: Vec<String> =
                raw.split(|b| *b == 0).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
            crate::colors::targets::quickshell_arg(&args, &root).is_some_and(|d| d == mine)
        })
        .collect()
}

/// Ask Hyprland to start the bar. Hyprland starts it, so it gets the
/// session's environment rather than the app's, and outlives the app. It
/// is not running yet when this returns: see [`Control`].
pub fn start(program: &Path, config_home: &Path) -> Result<()> {
    if cfg!(test) {
        return Ok(());
    }
    if !crate::hyprctl::is_running() {
        return Err(Error::other(
            "Hyprland is not running, so there is nothing to start the bar in",
        ));
    }
    let command = crate::uwsm::now(&start_command(program, config_home));
    crate::look::eval(&format!("hl.exec_cmd({})", lua_quote(&command)))
}

/// Stop every copy of the bar: asked to first, then made to if one is
/// still there after two seconds. Slow, so not on the window's thread.
pub fn stop(config_home: &Path) -> Result<()> {
    if cfg!(test) {
        return Ok(());
    }
    for (signal, wait) in [("-TERM", 2000), ("-KILL", 1000)] {
        let pids: Vec<String> = running_pids(config_home).iter().map(u32::to_string).collect();
        if pids.is_empty() {
            return Ok(());
        }
        let _ = Command::new("kill")
            .arg(signal)
            .args(&pids)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let gone = wait_for(wait, || running_pids(config_home).is_empty());
        if gone {
            return Ok(());
        }
    }
    Err(Error::other("the bar did not stop, even when made to"))
}

/// Poll `done` every 25 ms for up to `ms` milliseconds.
fn wait_for(ms: u64, mut done: impl FnMut() -> bool) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    loop {
        if done() {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

/// Starting, stopping or restarting the bar, made on the window's thread
/// and run on another: each waits until the bar has really started or
/// stopped, so the page never says one thing while the other is true.
#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    /// `start`, `stop`, `restart` or `remove` (which stops it first).
    pub op: String,
    /// Quickshell, for starting.
    pub program: std::path::PathBuf,
    /// `$XDG_CONFIG_HOME`.
    pub config_home: std::path::PathBuf,
}

impl Control {
    /// Do it. The message says what happened.
    pub fn run(&self) -> Result<String> {
        let home = &self.config_home;
        match self.op.as_str() {
            "stop" => stop(home).map(|()| "Stopped the bar".into()),
            "remove" => stop(home).map(|()| String::new()),
            "start" if !cfg!(test) && !running_pids(home).is_empty() => {
                Ok("The bar is already running".into())
            }
            "start" => self.start_and_see().map(|()| "Started the bar".into()),
            "restart" => {
                // A copy that would not stop must not get a second beside it.
                stop(home)?;
                self.start_and_see().map(|()| "Restarted the bar".into())
            }
            other => Err(Error::other(format!("the bar cannot {other}"))),
        }
    }

    fn start_and_see(&self) -> Result<()> {
        start(&self.program, &self.config_home)?;
        if cfg!(test) || wait_for(5000, || !running_pids(&self.config_home).is_empty()) {
            return Ok(());
        }
        Err(Error::other(format!(
            "Hyprland was asked to start the bar, but it has not appeared after five seconds. \
             Run {} in a terminal to see why",
            start_command(&self.program, &self.config_home)
        )))
    }
}

// ---------------------------------------------------------------------------
// Starting at login
// ---------------------------------------------------------------------------

/// The login block's markers.
pub const MARKERS: Markers = Markers {
    begin: "-- >>> HyprCustard bar (managed by hyprcustard) >>>",
    end: "-- <<< HyprCustard bar (managed by hyprcustard) <<<",
    name: "HyprCustard bar",
};

/// What a handed-over line starts with, after its indentation.
pub const MOVED: &str = "-- [moved to the HyprCustard bar block] ";

/// Programs whose start line means another bar or shell.
pub(crate) const BARS: &[&str] = &[
    "waybar",
    "qs",
    "quickshell",
    "hyprpanel",
    "ags",
    "astal",
    "eww",
    "nwg-panel",
    "yambar",
    "ironbar",
    "sfwbar",
    "gBar",
    "ashell",
];

/// The block's body.
pub fn body(command: &str) -> String {
    format!(
        "-- Starts hyprcustard's bar at login. Turn it off on hyprcustard's Bar page,\n\
         -- where \"Give them back\" also brings back any lines this replaced.\n{}",
        crate::uwsm::at_login(&[(command, None)])
    )
}

/// A line in the user's config.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    /// 1-based.
    pub number: usize,
    /// The line, trimmed.
    pub text: String,
    /// Whether it is one start command on its own line.
    pub movable: bool,
    /// The file it is in, from the config's folder: empty for
    /// `hyprland.lua` itself.
    pub file: String,
}

/// Lines outside every managed block, not commented out and not key
/// bindings, that start a bar or shell.
pub fn user_lines(text: &str) -> Vec<Line> {
    lines_outside_blocks(text)
        .filter(|(_, l)| {
            let t = l.trim_start();
            !t.starts_with("--")
                && !t.starts_with('#')
                && t.contains("exec")
                && !t.contains("bind")
                && BARS.iter().any(|w| has_word(t, w))
        })
        .map(|(number, l)| Line {
            number,
            text: l.trim().to_string(),
            movable: movable(l),
            file: String::new(),
        })
        .collect()
}

/// Lines the app commented out when it took over.
pub fn moved_lines(text: &str) -> Vec<Line> {
    text.lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let rest = l.trim_start().strip_prefix(MOVED)?;
            Some(Line {
                number: i + 1,
                text: rest.trim().to_string(),
                movable: true,
                file: String::new(),
            })
        })
        .collect()
}

/// Whether the block is there.
pub fn managed(text: &str) -> bool {
    matches!(block::split_with(text, &MARKERS), Ok(Some(_)))
}

/// The block as it is in the config: the line its opening marker is on and
/// what is between the markers.
pub fn block_text(text: &str) -> Option<(usize, String)> {
    let split = block::split_with(text, &MARKERS).ok()??;
    let line = split.before.lines().count() + 1;
    Some((line, split.inner.trim_end().to_string()))
}

/// The config with the block written, the user's lines left as they are.
pub fn add_block(text: &str, command: &str) -> Result<String> {
    block::splice_with(text, &body(command), &MARKERS)
}

/// Comment out the user's lines that start a bar, in `text`, the file `file`
/// (its name, for a refusal). Refused, with nothing changed, when such a
/// line holds other code too.
pub fn take_lines(text: &str, file: &str) -> Result<String> {
    let lines = user_lines(text);
    let stuck: Vec<String> =
        lines.iter().filter(|l| !l.movable).map(|l| l.number.to_string()).collect();
    if !stuck.is_empty() {
        return Err(Error::other(format!(
            "{} {} of {} starts a bar alongside other code, so it cannot be \
             commented out on its own. Put the start command on a line of its own, or \
             remove it yourself, and try again",
            if stuck.len() == 1 { "Line" } else { "Lines" },
            stuck.join(", "),
            file
        )));
    }
    let numbers: Vec<usize> = lines.iter().map(|l| l.number).collect();
    let mut out = String::new();
    for (i, l) in split_keep(text).into_iter().enumerate() {
        if numbers.contains(&(i + 1)) {
            let indent = &l[..l.len() - l.trim_start().len()];
            out.push_str(&format!("{indent}{MOVED}{}", &l[indent.len()..]));
        } else {
            out.push_str(l);
        }
    }
    Ok(out)
}

/// Comment the user's bar lines out and write the block.
///
/// Refused, with nothing changed, when such a line holds other code too.
pub fn hand_over(text: &str, command: &str) -> Result<String> {
    add_block(&take_lines(text, "hyprland.lua")?, command)
}

/// Take the block out and put the user's lines back as they were.
pub fn give_back(text: &str) -> Result<String> {
    let text = block::remove_with(text, &MARKERS)?;
    Ok(split_keep(&text)
        .into_iter()
        .map(|l| {
            let indent = &l[..l.len() - l.trim_start().len()];
            match l[indent.len()..].strip_prefix(MOVED) {
                Some(rest) => format!("{indent}{rest}"),
                None => l.to_string(),
            }
        })
        .collect())
}

#[cfg(test)]
mod control_tests {
    use super::*;

    #[test]
    fn only_a_newer_app_rewrites_the_bar() {
        assert!(newer("0.11.0", "0.10.1"));
        assert!(newer("0.10.10", "0.10.9"), "by number, not by text");
        assert!(!newer("0.10.1", "0.11.0"), "an older app leaves a newer bar alone");
        assert!(!newer("0.10.1", "0.10.1"));
        assert!(newer("0.10.1", "unknown"));
        assert!(!newer("dev", "0.10.1"));
    }

    #[test]
    fn an_update_writes_new_files_first_and_the_shell_last() {
        let had = ["shell.qml", "Bar.qml", "Theme.qml"];
        let order: Vec<&str> =
            write_order(|n| had.contains(&n)).into_iter().map(|(n, _)| n).collect();
        assert_eq!(order.len(), FILES.len());
        assert_eq!(order.last(), Some(&"shell.qml"));
        let bar = order.iter().position(|n| *n == "Bar.qml").unwrap();
        let neu = order.iter().position(|n| *n == "Neu.qml").unwrap();
        assert!(neu < bar, "a file Bar.qml names is there before Bar.qml changes: {order:?}");
    }

    #[test]
    fn menu_choices_are_kept_in_range_and_in_the_menus_order() {
        let s = BarSettings {
            style: "glass".into(),
            menu_position: "middle".into(),
            launcher_rows: 99,
            launcher_width: 10,
            launcher_layout: "tiles".into(),
            launcher_grid_rows: 0,
            launcher_icon_size: 1000,
            power_items: ["shutdown", "lock", "nope", "lock"].map(String::from).to_vec(),
            power_layout: "grid".into(),
            volume_tiger: "purple".into(),
            ..Default::default()
        }
        .sanitized();
        assert_eq!((s.style.as_str(), s.menu_position.as_str()), ("flat", "center"));
        assert_eq!((s.launcher_rows, s.launcher_width), (20, 320));
        assert_eq!(s.launcher_layout, "list");
        assert_eq!((s.launcher_grid_rows, s.launcher_icon_size), (2, 128));
        assert_eq!(s.power_items, ["lock", "shutdown"]);
        assert_eq!(s.power_layout, "row");
        assert_eq!(s.volume_tiger, "orange");
        for (id, _) in VOLUME_MARKS {
            let s = BarSettings { volume_tiger: id.to_string(), ..Default::default() }.sanitized();
            assert_eq!(s.volume_tiger, *id);
        }
        for style in BAR_STYLES {
            let s = BarSettings { style: style.to_string(), ..Default::default() }.sanitized();
            assert_eq!(s.style, *style);
        }
    }

    #[test]
    fn the_app_style_is_handed_to_the_bar_as_the_windows_own() {
        let s = BarSettings::default();
        assert_eq!(s.style, "app");
        assert_eq!(s.drawn("acrylic").style, "acrylic");
        assert_eq!(s.drawn("neubrutalism").style, "neubrutalism");
        assert_eq!(s.drawn("something new").style, "neumorphic");
        let own = BarSettings { style: "flat".into(), ..Default::default() };
        assert_eq!(own.drawn("acrylic").style, "flat");
        assert_eq!(settings_json(&s.drawn("acrylic"), &Machine::default())["style"], "acrylic");
        // The caret is the app's choice, given to the bar, never kept as one of its own.
        assert_eq!(settings_json(&s, &Machine::default())["caret"], false);
        let mut careted = s.clone();
        careted.caret = true;
        assert_eq!(settings_json(&careted, &Machine::default())["caret"], true);
        assert!(serde_json::to_value(&careted).unwrap().get("caret").is_none());
    }

    #[test]
    fn modules_are_kept_once_each_in_the_order_given() {
        let s = BarSettings {
            modules: ["clock", "volume", "clock", "nope", "volume", "tray"]
                .map(String::from)
                .to_vec(),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(s.modules, ["clock", "volume", "tray"]);
    }

    #[test]
    fn a_module_there_is_no_more_becomes_the_one_that_does_what_it_did() {
        let of = |modules: &[&str], stat: Option<&str>| {
            let s = BarSettings {
                modules: modules.iter().map(|m| m.to_string()).collect(),
                system_stat: stat.map(String::from),
                ..Default::default()
            }
            .sanitized();
            assert_eq!(s.system_stat, None, "asked once");
            (s.modules, s.stat)
        };
        let (modules, stat) = of(&["clock", "gpu_temp", "cpu", "power"], None);
        assert_eq!(modules, ["clock", "notifications"], "the power menu is kept too");
        assert_eq!(stat, "gpu_temp", "the first reading there was");
        let (modules, stat) = of(&["system", "cpu", "brightness"], Some("memory"));
        assert_eq!(modules, ["notifications"]);
        assert_eq!(stat, "memory", "what the System module showed was chosen");
        assert_eq!(of(&["system"], Some("none")).1, "none", "only its icon");
        assert_eq!(of(&["clock", "notifications"], Some("cpu_temp")).1, "none", "it was off");
        assert_eq!(of(&["bluetooth", "network"], None).0, ["wireless"]);
        for (was, now) in NOW_IN {
            assert!(!MODULES.iter().any(|(id, _)| id == was), "{was} is still a module");
            assert!(MODULES.iter().any(|(id, _)| id == now), "{now} is not one");
        }
    }

    #[test]
    fn light_or_dark_is_one_of_the_three() {
        let s = BarSettings { mode: "dim".into(), ..Default::default() }.sanitized();
        assert_eq!(s.mode, "auto");
        let s = BarSettings { mode: "light".into(), ..Default::default() }.sanitized();
        assert_eq!(s.mode, "light");
    }

    /// A fake /sys: hwmon folders given as (driver, [(label, millidegrees)]),
    /// a label of "" having no label file.
    fn sysfs(hwmons: &[(&str, &[(&str, i32)])]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (i, (name, temps)) in hwmons.iter().enumerate() {
            let h = root.path().join(format!("class/hwmon/hwmon{i}"));
            std::fs::create_dir_all(&h).unwrap();
            std::fs::write(h.join("name"), format!("{name}\n")).unwrap();
            for (n, (label, milli)) in temps.iter().enumerate() {
                let n = n + 1;
                std::fs::write(h.join(format!("temp{n}_input")), format!("{milli}\n")).unwrap();
                if !label.is_empty() {
                    std::fs::write(h.join(format!("temp{n}_label")), format!("{label}\n")).unwrap();
                }
            }
        }
        root
    }

    /// What temps.sh finds there: (how, the path under the root, the sensor).
    fn find(root: &Path, kind: &str) -> Option<(String, String, String)> {
        let script = root.join("temps.sh");
        std::fs::write(&script, include_str!("../bar/temps.sh")).unwrap();
        let out =
            std::process::Command::new("sh").arg(&script).arg(kind).arg(root).output().unwrap();
        assert!(out.status.success());
        let text = String::from_utf8(out.stdout).unwrap();
        let f: Vec<&str> = text.trim_end_matches('\n').split('\t').collect();
        (f.len() == 4).then(|| {
            let under = f[1].strip_prefix(root.to_str().unwrap()).unwrap_or(f[1]);
            (f[0].to_string(), under.to_string(), f[3].to_string())
        })
    }

    #[test]
    fn the_cpu_sensor_is_the_package_or_die_one() {
        let amd = sysfs(&[
            ("amdgpu", &[("edge", 40000)]),
            ("k10temp", &[("Tctl", 72000), ("Tdie", 62000)]),
        ]);
        let (how, path, sensor) = find(amd.path(), "cpu").unwrap();
        assert_eq!((how.as_str(), sensor.as_str()), ("file", "k10temp Tdie"));
        assert_eq!(path, "/class/hwmon/hwmon1/temp2_input");

        let intel = sysfs(&[(
            "coretemp",
            &[("Core 0", 50000), ("Package id 0", 55000), ("Core 1", 51000)],
        )]);
        let (_, path, sensor) = find(intel.path(), "cpu").unwrap();
        assert_eq!(
            (path.as_str(), sensor.as_str()),
            ("/class/hwmon/hwmon0/temp2_input", "coretemp Package id 0")
        );

        let arm = sysfs(&[("cpu_thermal", &[("", 48000)])]);
        assert_eq!(find(arm.path(), "cpu").unwrap().2, "cpu_thermal");
    }

    #[test]
    fn the_gpu_sensor_prefers_the_discrete_card() {
        let two = sysfs(&[
            ("amdgpu", &[("edge", 45000)]),
            ("nvme", &[("Composite", 40000)]),
            ("amdgpu", &[("edge", 33000), ("junction", 50000), ("mem", 68000)]),
        ]);
        let (how, path, sensor) = find(two.path(), "gpu").unwrap();
        assert_eq!((how.as_str(), sensor.as_str()), ("file", "amdgpu edge"));
        assert_eq!(path, "/class/hwmon/hwmon2/temp1_input");

        let apu = sysfs(&[("amdgpu", &[("edge", 45000)])]);
        assert_eq!(find(apu.path(), "gpu").unwrap().1, "/class/hwmon/hwmon0/temp1_input");
    }

    #[test]
    fn no_sensor_finds_nothing() {
        let none = sysfs(&[("nvme", &[("Composite", 40000)]), ("acpitz", &[("", 30000)])]);
        assert_eq!(find(none.path(), "cpu"), None);
        assert_eq!(find(none.path(), "gpu"), None);
    }

    /// A fake / holding `files`, each (path, contents).
    fn tree(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let p = root.path().join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        root
    }

    /// What `laptop.sh <what>` prints there, with the root taken off paths.
    fn laptop(root: &Path, what: &str) -> String {
        let script = root.join("laptop.sh");
        std::fs::write(&script, include_str!("../bar/laptop.sh")).unwrap();
        let out =
            std::process::Command::new("sh").arg(&script).arg(what).arg(root).output().unwrap();
        assert!(out.status.success());
        String::from_utf8(out.stdout).unwrap().replace(root.to_str().unwrap(), "")
    }

    #[test]
    fn the_battery_warning_goes_by_upowers_config_and_its_drop_ins() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(BatteryPolicy::read(root.path()), BatteryPolicy::default());
        let dir = root.path().join("etc/UPower");
        std::fs::create_dir_all(dir.join("UPower.conf.d")).unwrap();
        std::fs::write(
            dir.join("UPower.conf"),
            "[UPower]\n# PercentageLow=50\nPercentageLow=15.0\nPercentageCritical=300\n\
             CriticalPowerAction=PowerOff\n[Other]\nPercentageAction=9\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("UPower.conf.d/50-time.conf"),
            "[UPower]\nUsePercentageForPolicy=0\nTimeLow=900\n",
        )
        .unwrap();
        std::fs::write(dir.join("UPower.conf.d/README"), "[UPower]\nTimeLow=1\n").unwrap();
        let p = BatteryPolicy::read(root.path());
        assert_eq!((p.low, p.critical, p.action), (15.0, 5.0, 2.0), "a bad number is left out");
        assert_eq!(p.critical_action, "PowerOff");
        assert!(!p.by_percent);
        assert_eq!((p.time_low, p.time_critical), (900, 300));
    }

    #[test]
    fn the_backlight_is_the_firmwares_before_a_raw_one() {
        let two = tree(&[
            ("sys/class/backlight/amdgpu_bl1/type", "raw\n"),
            ("sys/class/backlight/amdgpu_bl1/max_brightness", "255\n"),
            ("sys/class/backlight/acpi_video0/type", "firmware\n"),
            ("sys/class/backlight/acpi_video0/max_brightness", "100\n"),
        ]);
        let found = laptop(two.path(), "backlight");
        let f: Vec<&str> = found.trim_end().split('\t').collect();
        assert_eq!(&f[..2], ["/sys/class/backlight/acpi_video0", "acpi_video0"], "{found:?}");
        assert!(f[2] == "brightnessctl" || f[2] == "logind", "{found:?}");
        assert!(Laptop::detect(two.path()).backlight);

        let none = tree(&[("sys/class/power_supply/AC/type", "Mains\n")]);
        assert_eq!(laptop(none.path(), "backlight"), "");
        assert!(!Laptop::detect(none.path()).backlight);
    }

    #[test]
    fn a_power_profiles_service_is_found_by_either_name() {
        for name in ["net.hadess.PowerProfiles", "org.freedesktop.UPower.PowerProfiles"] {
            let root = tree(&[(&format!("usr/share/dbus-1/system-services/{name}.service"), "")]);
            assert_eq!(laptop(root.path(), "profiles"), "yes\n", "{name}");
            assert!(Laptop::detect(root.path()).profiles, "{name}");
        }
        let none = tree(&[("usr/share/dbus-1/system-services/org.freedesktop.UPower.service", "")]);
        assert_eq!(laptop(none.path(), "profiles"), "");
        assert!(!Laptop::detect(none.path()).profiles);
    }

    #[test]
    fn only_a_battery_that_powers_the_machine_counts() {
        let mouse = tree(&[
            ("sys/class/power_supply/hidpp_battery_0/type", "Battery\n"),
            ("sys/class/power_supply/hidpp_battery_0/scope", "Device\n"),
            ("sys/class/power_supply/AC/type", "Mains\n"),
        ]);
        assert!(!Laptop::detect(mouse.path()).battery);
        let laptop = tree(&[("sys/class/power_supply/BAT0/type", "Battery\n")]);
        assert!(Laptop::detect(laptop.path()).battery);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scheme() -> Scheme {
        crate::colors::build(
            &crate::colors::ColorSettings::plain(),
            &crate::colors::named::builtins(),
        )
        .unwrap()
        .scheme
    }

    #[test]
    fn installing_writes_every_file_and_removing_takes_only_those_out() {
        let home = tempfile::tempdir().unwrap();
        let d = dir(home.path());
        install(home.path(), &BarSettings::default(), &Machine::default(), &scheme()).unwrap();
        assert!(installed(home.path()));
        for (name, bytes) in FILES {
            assert_eq!(&std::fs::read(d.join(name)).unwrap(), bytes);
        }
        let colors: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(d.join(COLORS_FILE)).unwrap()).unwrap();
        assert!(colors["on_surface"].as_str().unwrap().starts_with('#'));
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(d.join(SETTINGS_FILE)).unwrap()).unwrap();
        assert_eq!(json["position"], "top");
        assert_eq!(installed_version(home.path()).as_deref(), Some(crate::VERSION));

        std::fs::write(d.join("Mine.qml"), "// the user's").unwrap();
        uninstall(home.path()).unwrap();
        assert!(!installed(home.path()));
        assert!(d.join("Mine.qml").exists(), "a file of the user's stays");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        std::fs::remove_file(d.join("Mine.qml")).unwrap();
        install(home.path(), &BarSettings::default(), &Machine::default(), &scheme()).unwrap();
        uninstall(home.path()).unwrap();
        assert!(!d.exists(), "an empty folder goes too");
    }

    #[test]
    fn a_config_of_the_users_in_the_folder_is_not_overwritten() {
        let home = tempfile::tempdir().unwrap();
        let d = dir(home.path());
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("shell.qml"), "// mine").unwrap();
        let err = install(home.path(), &BarSettings::default(), &Machine::default(), &scheme());
        assert!(err.is_err());
        assert_eq!(std::fs::read_to_string(d.join("shell.qml")).unwrap(), "// mine");
    }

    #[test]
    fn an_older_install_is_rewritten_and_loses_files_no_longer_shipped() {
        let home = tempfile::tempdir().unwrap();
        let d = dir(home.path());
        install(home.path(), &BarSettings::default(), &Machine::default(), &scheme()).unwrap();
        assert!(!update_if_stale(home.path()).unwrap());
        std::fs::write(d.join("Old.qml"), "old").unwrap();
        std::fs::write(d.join("Bar.qml"), "stale").unwrap();
        std::fs::write(d.join(STAMP), "0.0.1\nOld.qml\nBar.qml\n").unwrap();
        let settings = std::fs::read_to_string(d.join(SETTINGS_FILE)).unwrap();
        assert!(update_if_stale(home.path()).unwrap());
        assert!(!d.join("Old.qml").exists());
        assert_ne!(std::fs::read_to_string(d.join("Bar.qml")).unwrap(), "stale");
        assert_eq!(std::fs::read_to_string(d.join(SETTINGS_FILE)).unwrap(), settings);
    }

    #[test]
    fn an_older_bars_settings_wait_for_its_new_files() {
        // 0.37.0's bar read `blur` as its panels' layer; a newer app's
        // `blur: false` (no rule for the bar's own layer) left its shadows
        // under a low ignore_alpha rule's blur.
        let home = tempfile::tempdir().unwrap();
        let d = dir(home.path());
        let old = BarSettings { blur: true, ..BarSettings::default() };
        install(home.path(), &old, &Machine::default(), &scheme()).unwrap();
        std::fs::write(d.join(STAMP), "0.37.0\nBar.qml\n").unwrap();
        let before = std::fs::read_to_string(d.join(SETTINGS_FILE)).unwrap();
        write_settings(home.path(), &BarSettings::default(), &Machine::default()).unwrap();
        assert_eq!(std::fs::read_to_string(d.join(SETTINGS_FILE)).unwrap(), before);

        assert!(update_if_stale(home.path()).unwrap());
        write_settings(home.path(), &BarSettings::default(), &Machine::default()).unwrap();
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(d.join(SETTINGS_FILE)).unwrap()).unwrap();
        assert_eq!(json["blur"], false, "the new files take this version's meaning");
    }

    #[test]
    fn the_bar_has_a_layer_name_of_its_own_and_an_update_to_it_is_seen_once() {
        let file = |name: &str| {
            let (_, bytes) = FILES.iter().find(|(n, _)| *n == name).unwrap();
            std::str::from_utf8(bytes).unwrap()
        };
        let named = |name: &str, layer: &str| {
            file(name).contains(&format!("WlrLayershell.namespace: \"{layer}\""))
        };
        assert!(named("Bar.qml", BAR_LAYER));
        for menu in [
            "Launcher",
            "PowerMenu",
            "SoundPanel",
            "WirelessPanel",
            "LevelPopup",
            "Switcher",
            "Overview",
        ] {
            assert!(named(&format!("{menu}.qml"), MENU_LAYER), "{menu}");
        }
        for note in ["NotificationPanel.qml", "NotificationPopups.qml"] {
            assert!(named(note, NOTIFY_LAYER), "{note}");
        }

        let home = tempfile::tempdir().unwrap();
        let d = dir(home.path());
        assert!(!renames_its_layer(home.path()), "no bar");
        install(home.path(), &BarSettings::default(), &Machine::default(), &scheme()).unwrap();
        std::fs::write(d.join(STAMP), "0.37.0\nBar.qml\n").unwrap();
        assert!(!renames_its_layer(home.path()), "it has the name");
        std::fs::write(d.join("Bar.qml"), "WlrLayershell.namespace: \"quickshell\"").unwrap();
        std::fs::write(d.join(STAMP), "0.1.0\nBar.qml\n").unwrap();
        assert!(renames_its_layer(home.path()));
        assert!(update_if_stale(home.path()).unwrap());
        assert!(!renames_its_layer(home.path()));
    }

    #[test]
    fn the_machine_fills_in_what_the_settings_leave_open() {
        let m = Machine {
            nerd_font: false,
            mixer: Some("pavucontrol".into()),
            bluetooth: Some("blueman-manager".into()),
            wifi_app: Some("iwgtk".into()),
            terminal: Some("foot -e".into()),
            lock: Some("hyprlock".into()),
            sound_player: Some("pw-play".into()),
            profiles: true,
            routes: true,
            laptop: Laptop::default(),
            udisks: true,
        };
        let mut s = BarSettings::default();
        let j = settings_json(&s, &m);
        assert_eq!(
            (j["notify_sound"].as_bool(), j["notify_player"].as_str()),
            (Some(false), Some("pw-play"))
        );
        assert_eq!(settings_json(&s, &Machine::default())["notify_player"], "");
        assert_eq!(
            (j["glyphs"].as_bool(), j["mixer"].as_str()),
            (Some(false), Some("pavucontrol"))
        );
        s.icons = "glyphs".into();
        s.mixer = "my-mixer --tab 3".into();
        let j = settings_json(&s, &m);
        assert_eq!(
            (j["glyphs"].as_bool(), j["mixer"].as_str()),
            (Some(true), Some("my-mixer --tab 3"))
        );
        assert_eq!(j["bluetooth"], "blueman-manager");
        assert_eq!(j["terminal"], "foot -e");
        assert_eq!(j["volume_tiger"], "orange");
        assert_eq!(j["sound_panel"], true, "the bar's own panel unless turned off");
        assert_eq!(j["profile_tools"], true, "the headset switch, with pw-dump and wpctl there");
        assert_eq!(j["route_tools"], true, "each app's own device, with pw-metadata there");
        assert_eq!(j["wifi_app"], "iwgtk");
        assert_eq!(j["power"]["lock"], "hyprlock");
        assert_eq!(j["power"]["reboot"], "systemctl reboot");
        s.power_reboot = " my-reboot ".into();
        let j = settings_json(&s, &Machine::default());
        assert_eq!(j["power"]["reboot"], "my-reboot");
        assert_eq!(j["power"]["lock"], "loginctl lock-session");
    }

    #[test]
    fn settings_are_kept_in_range() {
        let s = BarSettings {
            position: "left".into(),
            height: 5,
            opacity: f64::NAN,
            icons: "emoji".into(),
            modules: vec!["clock".into(), "nonsense".into()],
            clock_format: " ".into(),
            night_light_temperature: 6500,
            ..Default::default()
        }
        .sanitized();
        assert_eq!((s.position.as_str(), s.height, s.opacity), ("top", 20, 1.0));
        // 6500K is how the bar reads the night light as off.
        assert_eq!(s.night_light_temperature, 6000);

        let n = BarSettings {
            notify_position: "middle".into(),
            notify_timeout: 0,
            notify_width: 5000,
            notify_max: 0,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(
            (n.notify_position.as_str(), n.notify_timeout, n.notify_width, n.notify_max),
            ("top-right", 2, 700, 1)
        );
        assert!(!BarSettings::default().notifications, "off until asked for");
        assert_eq!(s.icons, "auto");
        assert_eq!(s.modules, vec!["clock".to_string()]);
        assert!(!s.clock_format.trim().is_empty());
    }

    #[test]
    fn other_bars_are_found_handed_over_and_given_back() {
        let mine = "\
hl.on(\"hyprland.start\", function()
    hl.exec_cmd(\"qs\")
    hl.exec_cmd(\"waybar -c ~/.config/waybar/top.jsonc\")
    hl.exec_cmd(\"dunst\")
end)
hl.bind(\"SUPER + B\", hl.dsp.exec_cmd(\"pkill waybar || waybar\"))
-- hl.exec_cmd(\"eww open bar\")
";
        let found: Vec<usize> = user_lines(mine).iter().map(|l| l.number).collect();
        assert_eq!(found, vec![2, 3], "not dunst, a binding or a comment");
        let over = hand_over(mine, "qs -c hyprcustard").unwrap();
        assert!(managed(&over));
        assert!(user_lines(&over).is_empty(), "the block's own line is not one of theirs");
        assert_eq!(moved_lines(&over).len(), 2);
        assert!(over.contains(&format!("    {MOVED}hl.exec_cmd(\"qs\")")));
        assert_eq!(give_back(&over).unwrap(), mine);
    }

    #[test]
    fn a_line_holding_other_code_is_refused_whole() {
        let mine = "hl.on(\"hyprland.start\", function() hl.exec_cmd(\"waybar\") end)\n";
        assert!(hand_over(mine, "qs -c hyprcustard").is_err());
        let both = add_block(mine, "qs -c hyprcustard").unwrap();
        assert!(both.starts_with(mine) && managed(&both));
        assert_eq!(give_back(&both).unwrap(), mine);
    }

    #[test]
    fn the_start_command_names_the_config() {
        let home = Path::new("/home/u/.config");
        assert_eq!(
            start_command(Path::new("/usr/bin/qs"), home),
            "qs -p /home/u/.config/quickshell/hyprcustard"
        );
        assert_eq!(
            start_command(Path::new("/usr/bin/quickshell"), Path::new("/home/a b/.config")),
            "quickshell -p '/home/a b/.config/quickshell/hyprcustard'"
        );
        assert!(body("qs -c hyprcustard").contains("hl.exec_cmd(app(\"qs -c hyprcustard\"))"));
    }
}
