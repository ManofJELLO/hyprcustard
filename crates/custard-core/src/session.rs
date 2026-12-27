//! The facade the UI drives.
//!
//! Everything the GUI can do is a [`Session::command`] with a JSON payload, and
//! everything the GUI can see is [`Session::state`]. Keeping the surface this
//! narrow means the Qt layer holds no logic of its own and the whole app is
//! testable without a compositor or a display.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::config_tree;
use crate::error::{Error, Result};
use crate::look::{self, Look, LookValue};
use crate::model::{
    base_name, Action, AppBorder, Bind, Config, LayerEntry, LoadMode, ShaderRef, StartupAction,
    Tag, TagGroup, TagKind, TagSlot, TagValue, WindowRule, TAGS,
};
use crate::motion;
use crate::preset;
use crate::preview;
use crate::rules::{self, HandRule, Rule, RuleKind};
use crate::settings::Settings;
use crate::shader::meta::{Param, ParamValue, ShaderInfo, KNOWN_UNIFORMS, MOTION_UNIFORMS};
use crate::shader::{DraftItem, ShaderDraft};
use crate::theirs;
use crate::theme::Theme;
use crate::titlebars;
use crate::{block, colors, emit, hyprctl, hyprpm, import, paths, shader, theme, walls};

mod apps_page;
mod away_page;
mod bar_page;
mod desktop_page;
mod displays_page;
mod fsc_page;
mod guard;
mod icons_page;
mod input_page;
mod keys_page;
mod opacity;
mod removal;
mod report;
mod sound_page;
mod style;
mod themes;
mod time_page;
mod titlebars_page;
mod toolkits_page;
mod walls_page;
pub use walls_page::{WallJob, WallOutcome};

/// Live information about the running compositor.
#[derive(Debug, Clone, Default)]
pub struct Live {
    /// Whether a Hyprland session is running.
    pub running: bool,
    /// Whether the plugin reports itself loaded.
    pub plugin_loaded: bool,
    /// Whether CustardBars is loaded, so title bar settings reach the desktop.
    pub bars_loaded: bool,
    /// Whether hyprbars, which the app drew title bars with before, is still
    /// loaded, drawing its own bars over CustardBars'.
    pub old_bars_loaded: bool,
    /// Whether hyprpm has hyprbars enabled, so it would load again at login.
    pub old_bars_enabled: bool,
    /// Window classes currently on screen.
    pub classes: Vec<String>,
    /// Layer namespaces currently mapped.
    pub namespaces: Vec<String>,
    /// The look options as the compositor has them right now, unsaved live
    /// edits included.
    pub look: BTreeMap<String, LookValue>,
    /// The animation leaves and curves the compositor is running with.
    pub motion: motion::LiveMotion,
    /// The kinds of input device connected, for the Input page's cards.
    pub devices: crate::devices::Present,
    /// The screens connected, for the Displays page.
    pub displays: Vec<crate::displays::Display>,
    /// The running Hyprland's `major.minor`, when it says.
    pub version: Option<(u32, u32)>,
    /// Whether custard-watch is running.
    pub watch_running: bool,
    /// What custard-watch last reported.
    pub watch_status: Option<colors::follow::Status>,
}

/// Facts about the desktop the Colors and Wallpaper pages show, read once
/// and kept: which apps and programs are installed, what loads the colors
/// files, the folder list, the login lines.
///
/// Reading them means `which` on a dozen names, several configs and a scan
/// of candidate folders — too much for every state push, which the
/// five-second live probe makes whichever page is open. They change when
/// the user does something, so they are read again after every command that
/// could reach them (see [`only_stages`]) and scan, and on Refresh.
#[derive(Debug, Clone, Default)]
struct Desk {
    targets: Vec<colors::targets::Target>,
    /// The desktop's fonts and icons, for showing the app's look.
    system: colors::hyprtoolkit::System,
    /// Whether Qt apps draw with the Custard style.
    qt_custard: bool,
    ffmpeg: bool,
    watch_installed: bool,
    following: Option<colors::ColorSettings>,
    /// Ids of the installed wallpaper programs.
    programs: Vec<&'static str>,
    folders: Vec<walls::library::Folder>,
    login_managed: bool,
    login_lines: Vec<walls::startup::Line>,
    login_moved: Vec<walls::startup::Line>,
    /// The managed wallpaper block: the line it starts on, and its text.
    login_block: Option<(usize, String)>,
    /// For waybar and rofi: the colors their config defines itself, and the
    /// ones handed over to the scheme.
    own_colors: Vec<(&'static str, Vec<colors::adopt::Own>, Vec<colors::adopt::Own>)>,
    /// `QT_STYLE_OVERRIDE`: where it is set, and what the Qt rows say.
    qt_style: colors::qt_style::Override,
    qt_style_advice: colors::qt_style::Advice,
    /// The Custard Fish page: lines in the Hyprland config that run
    /// it, the ones handed over, and the managed block.
    fsc_lines: Vec<crate::fsc::Line>,
    fsc_moved: Vec<usize>,
    fsc_block: Option<(usize, String)>,
    /// Other lines in the Hyprland config bound to the assistant's keys.
    fsc_clashes: Vec<Value>,
    /// What FSC's own config sets, or why it could not be read.
    fsc_values: serde_json::Map<String, Value>,
    fsc_config_error: Option<String>,
    /// What is installed. Kept across refreshes: reading it starts
    /// processes, so it is only read when the page asks.
    fsc_facts: Option<crate::fsc::Facts>,
    /// The Icons page: the themes it found, read only when it asks, and the
    /// lines in the Hyprland config that set the cursor.
    icon_scan: Option<icons_page::IconScan>,
    /// What the config says about the screens.
    displays: displays_page::Config,
    cursor_lines: Vec<crate::icons::Line>,
    cursor_moved: Vec<usize>,
    cursor_managed: bool,
    /// Lines in the Hyprland config, and the files it sources, that set the
    /// icon or cursor theme with gsettings, live or taken out.
    icon_pins: Vec<colors::pins::Pin>,
    /// The Bar page: what it found about the machine, read only when it
    /// asks; whether the bar is set up, by which version, and running; and
    /// the lines that start bars at login.
    bar_scan: Option<bar_page::BarScan>,
    toolkit_scan: Option<toolkits_page::ToolkitScan>,
    /// Whether GTK 3, Kvantum and Custard are installed, for the nav.
    toolkits_found: toolkits_page::Found,
    bar_installed: bool,
    bar_version: Option<String>,
    bar_running: bool,
    bar_login_lines: Vec<crate::bar::Line>,
    bar_login_moved: Vec<crate::bar::Line>,
    bar_login_block: Option<(usize, String)>,
    /// Lines that start another notification daemon, and those the bar took
    /// notifications over from.
    notify_lines: Vec<crate::bar::Line>,
    notify_moved: Vec<crate::bar::Line>,
    /// Key bindings that open a launcher or power menu, and those handed
    /// over to the bar's.
    bar_keys: Vec<crate::bar_keys::Bind>,
    bar_keys_moved: Vec<crate::bar_keys::Bind>,
    /// The Overview page: what it found about the machine, read only when
    /// it asks, and what fills each part of the desktop.
    desktop_scan: Option<crate::desktop::Scan>,
    desktop_parts: Vec<crate::desktop::Part>,
    /// The Keys page's desktop keys: what it found, read only when it asks,
    /// and the managed block.
    key_scan: Option<keys_page::KeyScan>,
    key_block: Option<(usize, String)>,
    /// The Default apps page: what it found, read only when it asks, and
    /// whether the block that sets `TERMINAL` is there.
    apps_scan: Option<crate::default_apps::Scan>,
    apps_env: apps_page::Env,
    /// The keyring and the apps that ask to start at login, read with the
    /// apps.
    keyring: Option<crate::keyring::Scan>,
    login_apps: Option<crate::login_apps::Scan>,
    /// The user's lines that run something, from every file of the config.
    run_lines: Vec<crate::desktop::Line>,
    /// The user's lines that start something at login, those turned off on
    /// the Default apps page included.
    config_starts: Vec<crate::login_apps::ConfigStart>,
    /// The Overview's block starts the apps that ask to start at login.
    login_apps_ours: bool,
    /// The Sound page: what PipeWire said, read only when it asks.
    sound: Option<crate::sound::Scan>,
    /// The Date and time page: what timedated said, read only when it asks.
    time: Option<crate::datetime::Scan>,
    /// A Date and time change is waiting on timedated (and the password).
    time_busy: bool,
    /// The Input page: the keyboards, mice and touchpads Hyprland lists,
    /// read only when it asks.
    input_devices: Option<Vec<crate::input_devices::Device>>,
    /// The Lock and idle page: whose configs hyprlock and hypridle are on,
    /// and what the machine can do.
    away: away_page::Away,
}

/// Which part of the app noticed a problem.
///
/// Refreshing one source clears only the problems that source reported. The
/// alternative — matching on the text of the message — silently stops working
/// the moment a message is reworded, and quietly accumulates duplicates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Reading `settings.toml`.
    Settings,
    /// Reading the managed block out of the Lua config.
    Config,
    /// Scanning the shader directory.
    Shaders,
    /// Loading theme files.
    Themes,
    /// Reading the Hyprland themes folder.
    Presets,
    /// Reading the color scheme folder.
    Palettes,
}

/// A non-fatal problem, and where it came from.
#[derive(Debug, Clone)]
pub struct Problem {
    /// What noticed it.
    pub source: Source,
    /// What to show the user.
    pub text: String,
}

/// The whole application state.
pub struct Session {
    /// App settings.
    pub settings: Settings,
    /// The managed configuration.
    pub config: Config,
    /// The last config read from or written to disk, for the dirty check.
    saved: Config,
    /// Hyprland look options set in the app, saved or not.
    pub look: Look,
    /// The look block as last read from or written to disk.
    saved_look: Look,
    /// The curves the user's own config defines, read from the file. Only the
    /// file can say this: Hyprland keeps every curve until it restarts.
    config_curves: BTreeMap<String, Option<motion::Points>>,
    /// The `hl.animation` calls the user wrote themselves, read from the
    /// file. Each one whose leaf the look block sets is commented out on the
    /// next save, so the leaf is not defined twice.
    config_animations: Vec<motion::HandAnimation>,
    /// The `key = value` entries in the user's own `hl.config` tables. One
    /// whose option the look block sets is commented out on the next save.
    config_values: Vec<theirs::HandValue>,
    /// The user's own `hl.device` calls, for the Input page to show.
    config_devices: Vec<crate::input_devices::HandDevice>,
    /// The title bar buttons the user added themselves, for CustardBars or
    /// hyprbars. Commented out on the next save once the app sets buttons, so
    /// none is drawn twice.
    config_buttons: Vec<titlebars::HandButton>,
    /// Whether the config runs `hyprpm reload` at all, so a plugin enabled
    /// in hyprpm loads at login.
    hyprpm_at_login: bool,
    /// Changes to the screens staged on the Displays page, by connector.
    displays_staged: BTreeMap<String, crate::displays::Setup>,
    /// The ones on the screens now, waiting to be kept.
    displays_trial: Option<displays_page::Trial>,
    /// A change waiting for "Keep these settings?"; see `guard`.
    guard: Option<guard::Guard>,
    /// The last guard's id, so each new one counts on from it.
    guard_ids: u64,
    /// The rule calls the user wrote themselves, read from the file.
    hand_rules: Vec<HandRule>,
    /// The files `hyprland.lua` loads, from the config's folder.
    config_files: Vec<String>,
    /// Its `require`s and `dofile`s the app could not follow.
    unfollowed: Vec<config_tree::Unfollowed>,
    /// What taking the app out would change, once asked.
    removal: Option<Value>,
    /// The details for a bug report, once asked.
    report: Option<String>,
    /// What is worth saying once, from when the app opened.
    notices: Vec<crate::notices::Notice>,
    /// Hand-written rules moved into the look block: their text, and the id
    /// of the rule they became. Each is commented out in the file on the
    /// next save — if that rule is still there to replace it.
    moves: Vec<(String, String)>,
    /// Every theme, built in and from the themes folder.
    presets: Vec<preset::Entry>,
    /// Shaders found in the shader directory.
    pub shaders: Vec<ShaderInfo>,
    /// Shader edits staged but not yet written, by shader path.
    ///
    /// Unlike the config, which is one document saved as a whole, a shader
    /// belongs to its own file and is saved on its own — so these are keyed
    /// per shader rather than held as one "last saved" copy.
    drafts: BTreeMap<String, ShaderDraft>,
    /// The resolved color theme.
    pub theme: Theme,
    /// Every theme available to choose from.
    pub themes: Vec<Theme>,
    /// Live compositor information.
    pub live: Live,
    /// Non-fatal problems worth showing, tagged with what reported them.
    pub problems: Vec<Problem>,
    /// The named color schemes, built in and from the schemes folder.
    palettes: Vec<colors::Named>,
    /// The scheme the Colors page is showing, or why it could not be built.
    /// `None` until one is built, and again whenever the choices change.
    colors_built: Option<std::result::Result<colors::Built, String>>,
    /// True while a build is running elsewhere; the UI sets it.
    pub colors_building: bool,
    /// The scheme last applied, as `current.json` has it.
    colors_applied: Option<colors::Scheme>,
    /// What the bar is being made to do on another thread: `start`, `stop`,
    /// `restart` or `remove`. Another is refused until it is done.
    bar_busy: Option<String>,
    /// A wallpaper a theme asked for, waiting for the UI to put it up.
    theme_wallpaper: Option<Value>,
    /// What the theme applied last replaced.
    before_theme: Option<themes::Before>,
    /// Changes to Custard Fish's config staged on its page and not
    /// yet written: name to value, or null to go back to FSC's default. Kept
    /// here rather than in the page so the header and the quit check can
    /// count them, like shader drafts.
    fsc_pending: serde_json::Map<String, Value>,
    /// Whether this session runs under systemd's graphical session target,
    /// so the watcher could be a user service. Asked once, at start.
    systemd_session: bool,
    /// What the Wallpaper page last saw on screen; `None` until it looks.
    wall_scan: Option<walls::Scan>,
    /// True while a wallpaper is going up.
    wall_busy: bool,
    /// See [`Desk`].
    desk: Desk,
    /// Whether rules blurred the bar's layer and its notifications' when
    /// `bar.json` was last written for it; `None` before that.
    bar_blur_written: Option<[bool; 3]>,
}

impl Session {
    /// Bring title bars in the app's style up to this version: the marks'
    /// font installed and the style file written for it. Their next login
    /// draws the marks. For the window to call once it starts.
    pub fn update_titlebar_style(&mut self) {
        self.restyle();
        self.lock_pictures_later();
    }

    /// Give a bar set up by an older version this version's QML. For the
    /// window to call once it starts, and `--update-bar`: reading the state
    /// (`--print-state`) must not write files.
    ///
    /// Returns whether the files were rewritten under a running bar, which
    /// then wants a restart: Quickshell reloads changed files in place, and a
    /// reload can keep some of the old bar.
    pub fn update_bar_files(&mut self) -> bool {
        let home = paths::apps_config_home();
        let running = !crate::bar::running_pids(&home).is_empty();
        let mut rewritten = false;
        // Its rule first, so the bar is blurred from its first frame under
        // the new name.
        if crate::bar::renames_its_layer(&home) {
            if let Err(e) = self.carry_bar_blur_over() {
                self.problems.push(Problem {
                    source: Source::Config,
                    text: format!("The blur behind the bar could not be carried over: {e}"),
                });
            }
        }
        // The colors too, which an older version wrote without the other
        // kind the light/dark choice needs.
        let updated = crate::bar::update_if_stale(&home).and_then(|updated| {
            if !updated {
                return Ok(());
            }
            rewritten = true;
            let scheme = match colors::current() {
                Some(s) => s,
                None => {
                    colors::build(&colors::ColorSettings::plain(), &colors::named::builtins())?
                        .scheme
                }
            };
            crate::bar::write_colors(&home, &scheme)?;
            // And the settings: modules may have moved since.
            crate::bar::write_settings(&home, &self.bar_drawn(), &self.bar_machine())
        });
        if let Err(e) = updated {
            self.problems.push(Problem {
                source: Source::Settings,
                text: format!("hyprcustard's bar could not be updated: {e}"),
            });
        }
        // The rules may have changed since the app last ran. After the files,
        // so an older bar is never told of a layer it does not have.
        self.bar_blur_after();
        rewritten && running
    }

    /// Take out the block that started an older version in the tray at login
    /// ([`crate::autostart`]), with a backup like any other change. For the
    /// window to call once it starts.
    pub fn retire_autostart(&mut self) {
        let path = self.settings.resolved_config_path();
        // No config, or one that cannot be read, is reported by `load`.
        let Ok(text) = paths::read_to_string(&path) else { return };
        if !crate::autostart::present(&text) {
            return;
        }
        let done = crate::autostart::remove(&text)
            .and_then(|next| self.write_config_text(&path, &text, &next));
        match done {
            Ok(_) => self.refresh_desk(),
            Err(e) => self.problems.push(Problem {
                source: Source::Config,
                text: format!("hyprcustard's old start at login could not be taken out: {e}"),
            }),
        }
    }

    /// Bring the blocks an older version wrote up to this one, with a backup
    /// like any other change. For the window to call once it starts.
    /// - The variables in the cursor and terminal blocks get the third
    ///   argument that hands them to systemd and D-Bus too
    ///   ([`crate::model::lua_env`]). Hyprland reloads the file at once, but
    ///   with values it already has it changes nothing until the next login,
    ///   which then exports them.
    /// - What the bar, colors, wallpaper, desktop and Custard Fish
    ///   blocks start at login starts in a unit of its own under uwsm
    ///   ([`crate::uwsm::at_login`]), from the next login on.
    /// - Custard Fish's window rule is kept off its settings window
    ///   ([`crate::fsc::renew`]).
    pub fn update_own_blocks(&mut self) {
        let path = self.settings.resolved_config_path();
        // No config, or one that cannot be read, is reported by `load`.
        let Ok(text) = paths::read_to_string(&path) else { return };
        type Renew = fn(&str) -> Option<String>;
        let blocks: [(&crate::block::Markers, Renew); 7] = [
            (&crate::icons::MARKERS, crate::model::export_env_lines),
            (&crate::default_apps::MARKERS, crate::model::export_env_lines),
            (&crate::bar::MARKERS, crate::uwsm::renew_at_login),
            (&colors::follow::MARKERS, crate::uwsm::renew_at_login),
            (&crate::walls::startup::MARKERS, crate::uwsm::renew_at_login),
            (&crate::desktop::MARKERS, crate::uwsm::renew_at_login),
            (&crate::fsc::MARKERS, crate::fsc::renew),
        ];
        let mut next = text.clone();
        for (markers, renew) in blocks {
            // A broken block is reported where it is edited.
            let Ok(Some(split)) = crate::block::split_with(&next, markers) else { continue };
            let Some(inner) = renew(&split.inner) else { continue };
            if let Ok(spliced) = crate::block::splice_with(&next, &inner, markers) {
                next = spliced;
            }
        }
        if next == text {
            return;
        }
        if let Err(e) = self.write_config_text(&path, &text, &next) {
            self.problems.push(Problem {
                source: Source::Config,
                text: format!("hyprcustard's blocks could not be brought up to this version: {e}"),
            });
        }
    }

    /// Load settings, the config and the shader list.
    pub fn load() -> Self {
        let (settings, settings_problem) = Settings::load();
        let mut problems: Vec<Problem> = settings_problem
            .into_iter()
            .map(|text| Problem { source: Source::Settings, text })
            .collect();
        let config = match read_config(&settings.resolved_config_path()) {
            Ok(c) => c,
            Err(e) => {
                problems.push(Problem { source: Source::Config, text: e.to_string() });
                Config::default()
            }
        };
        let look = match read_look(&settings.resolved_config_path()) {
            Ok(l) => l,
            Err(e) => {
                problems.push(Problem { source: Source::Config, text: e.to_string() });
                Look::default()
            }
        };

        let (themes, theme_problems) = theme::load_for(&config.theme);
        problems.extend(
            theme_problems.into_iter().map(|text| Problem { source: Source::Themes, text }),
        );
        let theme =
            themes.iter().find(|t| t.id == config.theme).cloned().unwrap_or_else(theme::system);

        let (palettes, palette_problems) = colors::named::load_all();
        problems.extend(
            palette_problems.into_iter().map(|text| Problem { source: Source::Palettes, text }),
        );

        let config_curves = read_config_curves(&settings.resolved_config_path());
        let config_animations = read_config_animations(&settings.resolved_config_path());
        let config_values = read_config_values(&settings.resolved_config_path());
        let config_devices = config_tree::read(&settings.resolved_config_path())
            .gather(crate::input_devices::hand_devices, |d, f| d.file = f.to_string());
        let config_buttons = read_config_buttons(&settings.resolved_config_path());
        let hyprpm_at_login = read_hyprpm_at_login(&settings.resolved_config_path());
        let hand_rules = read_hand_rules(&settings.resolved_config_path());
        let mut session = Session {
            settings,
            saved: config.clone(),
            config,
            saved_look: saved_look_of(&look),
            look,
            config_curves,
            config_animations,
            config_values,
            config_devices,
            config_buttons,
            hyprpm_at_login,
            displays_staged: BTreeMap::new(),
            displays_trial: None,
            guard: None,
            guard_ids: 0,
            hand_rules,
            config_files: Vec::new(),
            unfollowed: Vec::new(),
            removal: None,
            report: None,
            notices: Vec::new(),
            moves: Vec::new(),
            presets: Vec::new(),
            shaders: Vec::new(),
            drafts: BTreeMap::new(),
            theme,
            themes,
            // The version now, not with the first probe: the window's note
            // about an older Hyprland must be there from its first frame,
            // not arrive and push the page down.
            live: Live {
                version: if cfg!(test) { None } else { crate::setup::running_version() },
                ..Live::default()
            },
            problems,
            palettes,
            colors_built: None,
            colors_building: false,
            colors_applied: colors::current(),
            bar_busy: None,
            theme_wallpaper: None,
            before_theme: themes::read_before(),
            fsc_pending: serde_json::Map::new(),
            systemd_session: colors::follow::systemd_available(),
            wall_scan: None,
            wall_busy: false,
            desk: Desk::default(),
            bar_blur_written: None,
        };
        session.read_theirs();
        session.rescan_shaders();
        session.refresh_live();
        session.rescan_presets();
        session.refresh_desk();
        session.notices = session.find_notices();
        session
    }

    /// What is worth saying once, worked out as the app opens: shown from
    /// the first frame, so a card never turns up under the pointer later.
    fn find_notices(&self) -> Vec<crate::notices::Notice> {
        let config = self.settings.resolved_config_path();
        let text: String = crate::config_tree::read(&config)
            .parts
            .iter()
            .map(|p| p.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        crate::notices::find(self.live.version, &text)
    }

    /// Re-read the themes folder.
    pub fn rescan_presets(&mut self) {
        let (entries, problems) = preset::list_in(&preset::dir());
        self.forget(Source::Presets);
        self.problems
            .extend(problems.into_iter().map(|text| Problem { source: Source::Presets, text }));
        self.presets = entries;
    }

    /// The theme a payload names: by `file` for one in the folder, by `name`
    /// for one built in.
    fn preset_named(&self, payload: &Value) -> Result<&preset::Entry> {
        let file = payload.get("file").and_then(Value::as_str).filter(|f| !f.is_empty());
        let name = payload.get("name").and_then(Value::as_str).unwrap_or_default();
        self.presets
            .iter()
            .find(|e| match (file, &e.path) {
                (Some(f), Some(p)) => p.to_string_lossy() == f,
                (None, None) => e.preset.name == name,
                _ => false,
            })
            .ok_or_else(|| Error::other(format!("there is no theme {}", file.unwrap_or(name))))
    }

    fn presets_view(&self) -> Value {
        Value::Array(
            self.presets
                .iter()
                .map(|e| {
                    json!({
                        "name": e.preset.name,
                        "description": e.preset.description,
                        "file": e.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
                        "builtin": e.path.is_none(),
                        "active": preset::matches(&e.preset, &self.look, &self.config)
                            && e.preset.style.as_ref().is_none_or(|s| s.style == self.settings.style),
                        "style": e.preset.style.as_ref().map(|s| style::label(&s.style)),
                        "partCount": preset::PARTS.iter().filter(|(p, _)| e.preset.has(p)).count(),
                        "hasShaders": e.preset.shaders.is_some(),
                        "ruleCount": e.preset.shaders.as_ref().map_or(0, |s| s.rules.len()),
                        "layerCount": e.preset.shaders.as_ref().map_or(0, |s| s.layers.len()),
                        "shaderFiles": e.preset.shaders.as_ref().map_or(0, |s| s.files.len()),
                        "options": e.preset.options,
                        "curveCount": e.preset.curves.len(),
                        "animationCount": e.preset.animations.len(),
                        "lookRuleCount": e.preset.rules.as_ref().map_or(0, Vec::len),
                        "colors": e.preset.colors.as_ref().map(theme_colors_view),
                        "wallpaper": e.preset.wallpaper.as_ref().map(|w| json!({
                            "path": w.path,
                            "name": std::path::Path::new(&w.path)
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default(),
                            "missing": !paths::expand(&w.path).exists(),
                        })),
                    })
                })
                .collect(),
        )
    }

    /// Shaders a theme would have to replace or keep beside the user's own,
    /// for the page to ask about before applying it.
    pub fn preset_conflicts(&self, payload: &Value) -> Result<Vec<String>> {
        let entry = self.preset_named(payload)?;
        Ok(entry.preset.shaders.as_ref().map_or_else(Vec::new, |setup| {
            preset::shader_conflicts(setup, &paths::expand(&self.config.shader_dir))
        }))
    }

    /// The wallpaper a theme just applied asked for, for the UI to put up:
    /// that runs on a thread, so the session cannot do it itself.
    pub fn take_theme_wallpaper(&mut self) -> Option<Value> {
        self.theme_wallpaper.take()
    }

    /// True when the config has unsaved changes.
    ///
    /// Shader edits are not part of this: they are staged per file and written
    /// by the Shaders page's own save, so a dirty shader must not light up a
    /// Save button that writes the Hyprland config. See [`Session::dirty_shaders`].
    pub fn dirty(&self) -> bool {
        // A line of theirs left over for a leaf the look block sets is a
        // duplicate in the file, and only a save tidies it.
        self.config != self.saved
            || self.look != self.saved_look
            || !self.animations_taken_over().is_empty()
            || !self.values_taken_over().is_empty()
    }

    /// How many shaders have edits staged but not written.
    pub fn dirty_shaders(&self) -> usize {
        self.drafts.values().filter(|d| !d.is_empty()).count()
    }

    /// The staged edits for one shader, if it has any.
    fn draft(&self, path: &str) -> Option<&ShaderDraft> {
        self.drafts.get(path).filter(|d| !d.is_empty())
    }

    /// The shader at `path`, or an error naming it.
    fn shader_at(&self, path: &str) -> Result<&ShaderInfo> {
        self.shaders
            .iter()
            .find(|s| s.path == path)
            .ok_or_else(|| Error::other(format!("{} is not in the shader list", base_name(path))))
    }

    /// Drop every problem one source reported, before it reports again.
    fn forget(&mut self, source: Source) {
        self.problems.retain(|p| p.source != source);
    }

    /// The problems as the UI shows them.
    pub fn messages(&self) -> Vec<String> {
        self.problems.iter().map(|p| p.text.clone()).collect()
    }

    /// Re-read the shader directory.
    pub fn rescan_shaders(&mut self) {
        let dir = paths::expand(&self.config.shader_dir);
        self.forget(Source::Shaders);
        match shader::scan_dir(&dir) {
            Ok(list) => {
                self.shaders = list;
                self.prune_drafts();
            }
            Err(e) => {
                self.shaders.clear();
                self.problems.push(Problem { source: Source::Shaders, text: e.to_string() });
            }
        }
    }

    /// Ask the compositor what is on screen. Never fails; absence is just
    /// reported as "not running".
    ///
    /// This runs three `hyprctl` processes and takes tens of milliseconds, so
    /// a UI should prefer [`probe_live`] on a background thread and hand the
    /// answer back through [`Session::set_live`].
    pub fn refresh_live(&mut self) {
        self.live = probe_live();
    }

    /// Store the result of a [`probe_live`] run made elsewhere.
    pub fn set_live(&mut self, live: Live) {
        // While a change waits to be kept, the session's own record of the
        // guarded options is the one to trust: the probe may have read them
        // before the change, and an older value would look like the change
        // undone by hand, dropping it from the guard.
        let mut live = live;
        if self.guard.is_some() {
            for (k, v) in self.live.look.iter().filter(|(k, _)| look::guarded(k)) {
                live.look.insert(k.clone(), v.clone());
            }
        }
        // The same for the screens, while new settings for them do.
        if self.displays_trial.is_some() {
            live.displays = std::mem::take(&mut self.live.displays);
        } else {
            let now = std::mem::take(&mut live.displays);
            self.see_displays(now.clone());
            live.displays = now;
        }
        self.live = live;
        // Read here rather than in the probe, which may have started before
        // an Apply that just happened.
        self.follow_applied();
    }

    /// Take up the scheme on the desktop when the watcher has applied another
    /// since it was last read here; the app's window follows when it wears
    /// the scheme. Whether there was one.
    fn follow_applied(&mut self) -> bool {
        let Some(current) = colors::current() else { return false };
        if self.colors_applied.as_ref() == Some(&current) {
            return false;
        }
        self.colors_applied = Some(current);
        if self.config.theme == "scheme" {
            self.refresh_theme();
        }
        true
    }

    /// Write hyprtoolkit's palette and the title bars' style again, in the
    /// colors on the desktop now. The watcher writes both too, and at login
    /// it does so just as the app starts: the colors are read again first,
    /// and once more after, for a scheme applied while these were written.
    fn restyle(&mut self) {
        self.follow_applied();
        loop {
            self.restyle_hyprtoolkit();
            self.restyle_gtk();
            self.restyle_titlebars();
            let _ = self.restyle_lock();
            if !self.follow_applied() {
                break;
            }
        }
        // The bar's power menu names what locks.
        let _ = crate::idle::refresh(
            &self.settings.idle,
            &crate::idle::Machine::read(&self.settings.bar),
        );
    }

    /// Re-read the theme list and resolve the configured one.
    fn refresh_theme(&mut self) {
        let (themes, problems) = theme::load_for(&self.config.theme);
        self.forget(Source::Themes);
        self.problems
            .extend(problems.into_iter().map(|text| Problem { source: Source::Themes, text }));
        self.theme =
            themes.iter().find(|t| t.id == self.config.theme).cloned().unwrap_or_else(theme::slate);
        self.themes = themes;
    }

    // -----------------------------------------------------------------------
    // Saving
    // -----------------------------------------------------------------------

    /// Write the managed block back into the Lua config.
    ///
    /// The rest of the file is preserved byte for byte, a timestamped backup is
    /// taken first, and the write is atomic.
    pub fn save(&mut self) -> Result<String> {
        let path = self.settings.resolved_config_path();
        crate::setup::require(&path)?;
        let existing = paths::read_to_string(&path)?;

        // The shader block is rewritten only when something in it changed. A
        // save from the Look page must leave it byte for byte as it was:
        // regenerating it would restamp it and could quietly change lines a
        // different version of the emitter wrote. And someone who only uses
        // the Look page should not find an empty shader block appear at all.
        let mut updated = existing.clone();
        // The files `hyprland.lua` loads: a line the app takes over is
        // commented out in the file it is in. The app's own blocks only
        // ever go into `hyprland.lua`.
        let mut others: Vec<config_tree::Part> = config_tree::read(&path).others().to_vec();
        let others_before = others.clone();
        // Rules moved into the look block come out of the user's own code.
        let mut lost_moves = Vec::new();
        let mut moved = 0;
        for (text, id) in &self.moves {
            // Moved, then deleted here: theirs is all that is left of it.
            if !self.look.rules.iter().any(|r| &r.id == id) {
                continue;
            }
            if take_anywhere(&mut updated, &mut others, |t| rules::comment_out(t, text)) {
                moved += 1;
            } else {
                lost_moves.push(text.lines().next().unwrap_or_default().trim().to_string());
            }
        }
        // So do their animation lines for leaves the look block now sets:
        // the same leaf twice is confusing, and which one wins depends on
        // the order of the file.
        let mut taken = Vec::new();
        let mut lost_taken = Vec::new();
        for hand in self.animations_taken_over() {
            let text = text_of(&hand.file, &mut updated, &mut others);
            match text.as_deref().and_then(|t| rules::comment_out(t, &hand.text)) {
                Some(next) => {
                    *text.expect("found") = next;
                    taken.push(hand.leaf.clone());
                }
                None => lost_taken.push(hand.leaf.clone()),
            }
        }
        // And their own entries for options the look block now sets.
        let value_keys: BTreeSet<&str> =
            self.values_taken_over().iter().map(|h| h.key.as_str()).collect();
        let (next, mut taken_values) = theirs::comment_out(&updated, &value_keys);
        updated = next;
        for part in &mut others {
            let (next, taken) = theirs::comment_out(&part.text, &value_keys);
            part.text = next;
            taken_values.extend(taken);
        }
        taken_values.sort();
        taken_values.dedup();
        // And their own title bar buttons, once the app sets the buttons:
        // the plugin would draw both sets.
        let mut buttons_taken = 0;
        let mut buttons_left = Vec::new();
        if self.look.bar_buttons.is_some() || self.look.bars_style_file.is_some() {
            for hand in &self.config_buttons {
                let Some(text) = text_of(&hand.file, &mut updated, &mut others) else { continue };
                if let Some(next) = titlebars::take_button(text, &hand.text) {
                    *text = next;
                    buttons_taken += 1;
                } else if !titlebars::still_live(text, &hand.text) {
                    // It shared a guarded line with one just taken.
                    buttons_taken += 1;
                } else {
                    buttons_left.push(where_is(&hand.file, hand.line));
                }
            }
        }
        // Refused before anything is written, not halfway: the lines taken
        // out of those files are in the block written here.
        paths::all_writable(
            others
                .iter()
                .zip(&others_before)
                .filter(|(now, before)| now.text != before.text)
                .map(|(now, _)| now.path.as_path()),
        )?;
        let shade_changed = self.config != self.saved;
        let shade_exists = block::split(&existing)?.is_some();
        if shade_changed && (shade_exists || self.config != Config::default()) {
            updated = block::splice(&updated, &emit::emit(&self.config)?)?;
        }
        // The look block's `hyprpm reload` only stands in for one nothing
        // else runs: two at once can both load a plugin, and the second
        // pops an error at login. The HyprWindowShade block's, or the
        // user's own, may have come since it was turned on.
        let mut loader_dropped = false;
        if self.look.hyprpm_reload
            && (titlebars::runs_hyprpm(&block::remove_with(&updated, &look::MARKERS)?)
                || others.iter().any(|p| titlebars::runs_hyprpm(&p.text)))
        {
            self.look.hyprpm_reload = false;
            loader_dropped = true;
        }
        // Title bars in the app's style: their file, beside the config as it
        // is now, written before the block that loads it.
        let bars_file = path.with_file_name(titlebars::STYLE_FILE);
        if self.look.bars_style_file.is_some() {
            self.look.bars_style_file = Some(bars_file.to_string_lossy().into_owned());
            guard_test_write(&bars_file);
            self.follow_applied();
            let marks = titlebars::Marks::install();
            paths::write_atomic(
                &bars_file,
                &titlebars::style_file(&self.app_look(), marks.as_ref()),
            )?;
        }
        // The first look block comes with floating windows at a usable size,
        // as an older one gets it when read (see `Look::migrate`). Once: a
        // later first block, after everything was cleared, does not.
        let floats_offered = self.settings.floats_offered;
        if !floats_offered
            && !self.look.is_empty()
            && block::split_with(&existing, &look::MARKERS)?.is_none()
        {
            self.look.values.entry(crate::floats::KEY.into()).or_insert(LookValue::Bool(true));
        }
        updated = if self.look.is_empty() {
            block::remove_with(&updated, &look::MARKERS)?
        } else {
            block::splice_with(&updated, &look::emit(&self.look)?, &look::MARKERS)?
        };

        let look_changed = self.look != self.saved_look;
        let backup = paths::backup(&path, self.settings.backups_to_keep)?;
        paths::write_atomic(&path, &updated)?;
        // Then the files it loads that lost a line, each backed up first.
        let mut also = Vec::new();
        for (part, before) in others.iter().zip(&others_before) {
            if part.text != before.text {
                paths::backup(&part.path, self.settings.backups_to_keep)?;
                paths::write_atomic(&part.path, &part.text)?;
                also.push(part.name.clone());
            }
        }
        // The style file goes once nothing loads it, so the colors file stops
        // keeping it up to date.
        if self.look.bars_style_file.is_none() && bars_file.is_file() {
            let _ = std::fs::remove_file(&bars_file);
            // And the marks, unless buttons set here still use one.
            let marked = self.look.bar_buttons.iter().flatten().any(|b| {
                titlebars::Marks::is_mark(&b.image) || titlebars::Marks::is_mark(&b.image_active)
            });
            if !marked {
                titlebars::Marks::remove();
            }
        }
        let floats = self.look.values.get(crate::floats::KEY).cloned();
        if !floats_offered && !self.look.is_empty() {
            self.settings.floats_offered = true;
            // The config is written by now: at worst it is offered again.
            let _ = self.settings.save();
        }
        // Saving is keeping: whoever pressed Save could reach it.
        self.guard_keep();
        // Border shaders are set at session start, which a reload does not
        // run again; the running plugin is told what changed instead.
        let border_calls = self.config.borders.changes_from(&self.saved.borders);
        self.saved = self.config.clone();
        self.saved_look = self.look.clone();
        self.read_theirs();
        self.moves.clear();

        let mut msg = format!("Saved to {}", paths::contract(&path));
        if let Some(b) = backup {
            msg.push_str(&format!(" (backup: {})", paths::contract(&b)));
        }
        if !also.is_empty() {
            msg.push_str(&format!(
                ", and commented lines out of {}, which it loads (backed up too)",
                also.join(", ")
            ));
        }
        if moved > 0 {
            msg.push_str(&format!(
                ". Commented out {moved} rule{} of yours that now live{} in the look block",
                if moved == 1 { "" } else { "s" },
                if moved == 1 { "s" } else { "" }
            ));
        }
        if !taken.is_empty() {
            taken.dedup();
            msg.push_str(&format!(
                ". Commented out your own line{} for {}, which the look block now sets — \
                 uncomment {} to go back",
                if taken.len() == 1 { "" } else { "s" },
                taken.join(", "),
                if taken.len() == 1 { "it" } else { "them" },
            ));
        }
        if !taken_values.is_empty() {
            let labels: Vec<String> = taken_values
                .iter()
                .map(|k| look::find(k).map_or_else(|| k.clone(), |o| o.label.to_lowercase()))
                .collect();
            msg.push_str(&format!(
                ". Commented out your own {}, which the look block now sets — uncomment {} to \
                 go back",
                labels.join(", "),
                if labels.len() == 1 { "it" } else { "them" },
            ));
        }
        if buttons_taken > 0 {
            msg.push_str(&format!(
                ". Commented out {} of your own title bar button{}, which the look block now sets",
                if buttons_taken == 1 { "one".to_string() } else { buttons_taken.to_string() },
                if buttons_taken == 1 { "" } else { "s" },
            ));
        }
        if !floats_offered && floats == Some(LookValue::Bool(true)) {
            msg.push_str(
                ". A tiled window you float now gets a usable size; the switch is on the \
                 Behavior page",
            );
        }
        if loader_dropped {
            msg.push_str(
                ". Took hyprpm reload out of the look block: something else in hyprland.lua \
                 runs it now, and once is enough",
            );
        }
        if !buttons_left.is_empty() {
            let lines = buttons_left.clone();
            msg.push_str(&format!(
                ". Your title bar button{} on {} share{} the line with other code, so {} \
                 left alone and the plugin draws {} as well; comment {} out by hand",
                if lines.len() == 1 { "" } else { "s" },
                lines.join(", "),
                if lines.len() == 1 { "s" } else { "" },
                if lines.len() == 1 { "it is" } else { "they are" },
                if lines.len() == 1 { "it" } else { "them" },
                if lines.len() == 1 { "it" } else { "them" },
            ));
        }
        if !lost_taken.is_empty() {
            lost_taken.dedup();
            msg.push_str(&format!(
                ". Could not find your line for {} any more, so left it alone",
                lost_taken.join(", ")
            ));
        }
        if !lost_moves.is_empty() {
            msg.push_str(&format!(
                ". Could not find {} in the file any more, so left it alone — the look block \
                 has its own copy, so remove yours by hand",
                lost_moves.join(", ")
            ));
        }
        let orphans = self.orphaned_curves();
        if !orphans.is_empty() {
            msg.push_str(&format!(
                ". Note: {} — fine if another file your config loads defines it, but otherwise \
                 that animation will not load after Hyprland restarts",
                orphans.join("; ")
            ));
        }

        if self.live.running && self.settings.reload_after_save {
            match hyprctl::reload_config() {
                Ok(()) => msg.push_str(" and reloaded Hyprland"),
                Err(e) => msg.push_str(&format!(", but the reload failed: {e}")),
            }
        } else if self.live.running && look_changed {
            // The desktop already shows the new look, edited live, but an
            // override taken away is still showing until the file is re-read.
            // A config-only reload also proves the saved block takes effect.
            if let Err(e) = hyprctl::reload_config_only() {
                msg.push_str(&format!(", but the reload failed: {e}"));
            }
        }
        if !border_calls.is_empty() && self.live.running && self.live.plugin_loaded {
            let failed: Vec<String> = border_calls
                .iter()
                .filter_map(|a| {
                    hyprctl::dispatch(a).err().map(|e| format!("{} ({e})", a.summary()))
                })
                .collect();
            if failed.is_empty() {
                msg.push_str(". The border shaders are on now");
            } else {
                msg.push_str(&format!(
                    ". Could not set {} now; they come on at the next login",
                    failed.join(", ")
                ));
            }
        }
        if self.live.running && look_changed {
            self.refresh_live_look();
            let lost = self.overridden_elsewhere();
            if !lost.is_empty() {
                msg.push_str(&format!(
                    ". Something later in your config sets {} again, so the app's value does not \
                     stick — move the HyprCustard look block below it",
                    lost.join(", ")
                ));
            }
        }
        Ok(msg)
    }

    /// Throw away unsaved changes and re-read the file.
    pub fn reload_from_disk(&mut self) -> Result<String> {
        let path = self.settings.resolved_config_path();
        let config = read_config(&path)?;
        let look = read_look(&path)?;
        let look_was_dirty = self.look != look;
        self.config = config.clone();
        self.saved = config;
        self.saved_look = saved_look_of(&look);
        self.look = look;
        self.read_theirs();
        self.moves.clear();
        // Unsaved look edits are on the desktop as well as in the app.
        if look_was_dirty && self.live.running {
            self.resync_look()?;
        }
        self.rescan_shaders();
        self.refresh_theme();
        Ok(format!("Reloaded {}", paths::contract(&path)))
    }

    /// A preview of the Lua that would be written.
    pub fn preview(&self) -> Result<String> {
        let body = emit::emit(&self.config)?;
        Ok(format!("{}\n{}\n{}\n", block::BEGIN, body.trim_end_matches('\n'), block::END))
    }

    /// Remove the managed block from the config file entirely.
    pub fn remove_block(&mut self) -> Result<String> {
        let path = self.settings.resolved_config_path();
        if !path.exists() {
            return Err(Error::other(format!("{} does not exist", paths::contract(&path))));
        }
        let existing = paths::read_to_string(&path)?;
        let updated = block::remove(&existing)?;
        let backup = paths::backup(&path, self.settings.backups_to_keep)?;
        paths::write_atomic(&path, &updated)?;

        let mut msg = format!("Removed the managed block from {}", paths::contract(&path));
        if let Some(b) = backup {
            msg.push_str(&format!(" (backup: {})", paths::contract(&b)));
        }
        Ok(msg)
    }

    // -----------------------------------------------------------------------
    // The view the UI renders
    // -----------------------------------------------------------------------

    /// Everything the UI needs, as one JSON document.
    pub fn state(&self) -> Value {
        let config_path = self.settings.resolved_config_path();
        let shader_dir = paths::expand(&self.config.shader_dir);
        let referenced = self.config.referenced_shaders();

        let mut state = json!({
            "dirty": self.dirty(),
            "configPath": config_path.to_string_lossy(),
            "configPathDisplay": paths::contract(&config_path),
            "configExists": config_path.exists(),
            "shaderDir": self.config.shader_dir,
            "shaderDirDisplay": paths::contract(&shader_dir),
            "useShaderDirVariable": self.config.use_shader_dir_variable,
            "loadMode": match self.config.load_mode {
                LoadMode::None => "none",
                LoadMode::Hyprpm => "hyprpm",
                LoadMode::Manual => "manual",
            },
            "pluginSoPath": self.config.plugin_so_path,
            "startupDelaySecs": self.config.startup_delay_secs,
            "live": {
                "running": self.live.running,
                "pluginLoaded": self.live.plugin_loaded,
                "classes": self.live.classes,
                "namespaces": self.live.namespaces,
            },
            "theme": self.theme,
            "themes": self.themes.iter().map(|t| json!({
                "id": t.id, "name": t.name, "dark": t.dark,
            })).collect::<Vec<_>>(),
            "themeDir": paths::contract(&theme::theme_dir()),
            "settings": self.settings,
            "rules": self.config.rules.iter().map(|r| self.rule_view(r)).collect::<Vec<_>>(),
            "layers": self.config.layers,
            "binds": self.config.binds.iter().map(|b| json!({
                "id": b.id,
                "enabled": b.enabled,
                "key": b.key,
                "action": b.action,
                "summary": b.action.summary(),
            })).collect::<Vec<_>>(),
            "startup": self.config.startup.iter().map(|s| json!({
                "id": s.id,
                "enabled": s.enabled,
                "action": s.action,
                "summary": s.action.summary(),
            })).collect::<Vec<_>>(),
            "borders": self.config.borders,
            "shaders": self.shaders
                .iter()
                .map(|s| self.shader_view(s, &referenced))
                .collect::<Vec<_>>(),
            "dirtyShaders": self.dirty_shaders(),
            "dirtyFsc": self.fsc_pending.len(),
            "missingShaders": shader::missing(&referenced)
                .iter()
                .map(|p| json!({ "path": p, "name": base_name(p) }))
                .collect::<Vec<_>>(),
            "look": look::view(
                &self.look,
                &self.saved_look,
                &self.live.look,
                self.live.running,
                &self.config_values,
                &self.live.devices,
            ),
            "presets": self.presets_view(),
            "lookRules": self.rules_view(),
            "colors": self.colors_view(),
            "wallpaper": self.wall_view(),
            "fsc": self.fsc_view(),
            "icons": self.icons_view(),
            "bar": self.bar_view(),
            "titlebars": self.titlebars_view(),
            "toolkits": self.toolkits_view(),
            "toolkitsFound": toolkits_page::found_view(self.desk.toolkits_found),
            "presetDir": paths::contract(&preset::dir()),
            "motion": motion::view(
                &self.look.curves,
                &self.look.animations,
                &self.saved_look.curves,
                &self.saved_look.animations,
                &self.live.motion,
                &self.config_curves,
                motion::Theirs {
                    animations: &self.config_animations,
                    keep: &self.look.keep_animations,
                },
            ),
            "tagCatalog": tag_catalog(),
            "uniformCatalog": uniform_catalog(),
            "problems": self.messages(),
            "appVersion": env!("CARGO_PKG_VERSION"),
        });
        // Past what one `json!` can nest.
        state["guard"] = self.displays_guard_view().unwrap_or_else(|| self.guard_view());
        state["displays"] = self.displays_view();
        state["sound"] = self.sound_view();
        state["sound"]["night"] = self.night_view();
        state["time"] = self.time_view();
        state["input"] = self.input_view();
        state["opacity"] = self.opacity_view();
        state["style"] = self.style_view();
        state["beforeTheme"] = self.before_theme_view();
        state["desktop"] = self.desktop_view();
        state["away"] = self.away_view();
        state["keys"] = self.keys_view();
        state["apps"] = self.apps_view();
        state["setup"] =
            crate::setup::view(&self.settings.resolved_config_path(), self.live.version);
        // The files hyprland.lua loads, and what the app could not follow.
        state["configFiles"] = json!({
            "files": self.config_files,
            "unfollowed": self.unfollowed.iter().map(|u| json!({
                "file": u.file, "line": u.line, "call": u.call,
            })).collect::<Vec<_>>(),
        });
        state["removal"] = self.removal.clone().unwrap_or(Value::Null);
        state["report"] = self.report.clone().map_or(Value::Null, Value::String);
        state["notices"] = json!(self
            .notices
            .iter()
            .filter(|n| !self.settings.dismissed_notices.contains(&n.id))
            .collect::<Vec<_>>());
        state
    }

    /// One shader as the UI sees it: what its file says, with any staged edits
    /// laid over the top and marked as staged.
    ///
    /// `value`, `duration` and `overlay` are always what the user is looking at
    /// and what the plugin will see once it is saved; the `saved*` fields are
    /// what the file still says. A revert button needs both, and so does a
    /// preview that wants to show the edit before it exists on disk.
    fn shader_view(&self, s: &ShaderInfo, referenced: &[String]) -> Value {
        let draft = self.draft(&s.path);
        let duration = draft.map_or(s.duration, |d| d.duration_over(s.duration));
        let overlay = draft.map_or(s.overlay, |d| d.overlay_over(s.overlay));

        json!({
            "path": s.path,
            "name": s.name,
            "stem": s.stem,
            "display": paths::contract(std::path::Path::new(&s.path)),
            "description": s.description,
            "duration": duration,
            "savedDuration": s.duration,
            "durationStaged": draft.is_some_and(|d| d.duration_staged()),
            // The plugin's own fallback when a shader declares no duration.
            "effectiveDuration": duration.unwrap_or(0.3),
            // `// @settle`: how long a motion shader keeps playing after the
            // motion stops. Read only; a rule's `@seconds` overrides it.
            "settle": s.settle,
            "overlay": overlay,
            "savedOverlay": s.overlay,
            "overlayStaged": draft.is_some_and(|d| d.overlay_staged()),
            "uniforms": s.uniforms,
            "params": s.params.iter().map(|p| param_view(p, draft)).collect::<Vec<_>>(),
            "notes": s.notes,
            "isAnimation": s.is_animation(),
            "isMotionDriven": s.is_motion_driven(),
            // A border shader runs on the ring around a window, and only
            // there: the border pickers offer these, the others the rest.
            "isBorder": s.border,
            "borderWidth": s.border_width,
            "padding": s.padding,
            "speed": s.speed,
            "inUse": referenced.contains(&s.path),
            "staged": draft.map_or(0, ShaderDraft::len),
            "dirty": draft.is_some(),
        })
    }

    fn rule_view(&self, rule: &WindowRule) -> Value {
        json!({
            "id": rule.id,
            "name": rule.name,
            "enabled": rule.enabled,
            "match": rule.match_,
            "matchSummary": rule.match_.summary(),
            "matchesEverything": rule.match_.is_empty(),
            "tags": rule.tags.iter().map(|t| {
                let info = t.slot.info();
                let (path, duration, flag) = match &t.value {
                    TagValue::Path(r) => (
                        Value::String(r.path.clone()),
                        r.duration.map(|d| json!(d)).unwrap_or(Value::Null),
                        Value::Null,
                    ),
                    TagValue::Flag { on } => (Value::Null, Value::Null, json!(on)),
                };
                json!({
                    "slot": t.slot,
                    "key": info.key,
                    "label": info.label,
                    "isDefault": t.is_default,
                    "path": path,
                    "pathName": match &t.value {
                        TagValue::Path(r) => json!(base_name(&r.path)),
                        _ => Value::Null,
                    },
                    "duration": duration,
                    "flag": flag,
                })
            }).collect::<Vec<_>>(),
        })
    }

    // -----------------------------------------------------------------------
    // Commands
    // -----------------------------------------------------------------------

    /// Run one named command.
    ///
    /// Returns a message for the status bar, or `None` when the change speaks
    /// for itself.
    pub fn command(&mut self, name: &str, payload: &Value) -> Result<Option<String>> {
        // Several commands write the applied scheme out again: the one on
        // the desktop now, not the one before the watcher's last change.
        self.follow_applied();
        let result = match name {
            "look.guardKeep" if self.displays_trial.is_some() => self.keep_displays(),
            "look.guardKeep" => {
                self.guard_keep();
                Ok(None)
            }
            "look.guardRevert" if self.displays_trial.is_some() => {
                self.revert_displays(payload.get("id").and_then(Value::as_u64))
            }
            "look.guardRevert" => self.guard_revert(payload.get("id").and_then(Value::as_u64)),
            _ => {
                // Anything may change a guarded option on the desktop: a
                // setting, a reset, a theme, a resync.
                let before = self.guard_snapshot();
                let shared = self.opacity_before(name);
                let ready_blur = self.ready_blur();
                let styled = self.style_before(name);
                let style = self.settings.style.clone();
                let mut result = self.run_command(name, payload);
                // A new style reaches everything that follows it.
                if let (Ok(said), Some(styled)) = (&mut result, styled) {
                    let failed = self.style_after(styled);
                    if !failed.is_empty() {
                        *said = Some(format!(
                            "{}. Not changed: {}",
                            said.as_deref().unwrap_or("Saved"),
                            failed.join("; ")
                        ));
                    }
                }
                self.guard_after(before);
                if result.is_ok() {
                    if let Err(e) = self.bar_blur_source_after(ready_blur) {
                        result = Err(e);
                    }
                }
                // One opacity moved, the rest that follow it move too. A new
                // style has moved them all itself.
                let moved = shared.filter(|_| style == self.settings.style);
                if let (Ok(_), Some(shared)) = (&result, moved) {
                    self.opacity_after(shared);
                }
                result
            }
        };
        // hyprtoolkit wears the app's look, which these may have changed.
        // The bar's font sets the marks' height.
        let restyles =
            matches!(
                name,
                "settings.update" | "style.set" | "config.update" | "colors.apply" | "bar.set"
            ) || ["theme.", "icons.", "toolkits.", "preset."].iter().any(|p| name.starts_with(p));
        if result.is_ok() && restyles {
            // So do title bars in the app's style.
            self.restyle();
        }
        // Whatever it did may have changed what the desktop pages show.
        if !only_stages(name) {
            self.refresh_desk();
        }
        if result.is_ok() {
            self.bar_blur_after();
        }
        result
    }

    /// Read the [`Desk`] facts again.
    pub fn refresh_desk(&mut self) {
        let config = self.settings.resolved_config_path();
        let text = std::fs::read_to_string(&config).unwrap_or_default();
        // Their own start and cursor lines, from every file the config
        // loads, each knowing which file it is in.
        let tree = config_tree::read(&config);
        let tag = |f: &str| f.to_string();
        let home = paths::apps_config_home();
        let gsettings = colors::toolkits::Interface::default();
        let desktop = colors::toolkits::Desktop::read_with(&home, &gsettings);
        self.desk = Desk {
            targets: colors::targets::all_in(&home, &config, &desktop),
            system: colors::hyprtoolkit::System::read_with(&home, &gsettings, &desktop),
            qt_custard: crate::toolkit_themes::qt_now(&home, &desktop).uses_custard(),
            ffmpeg: colors::extract::have_ffmpeg(),
            watch_installed: colors::follow::binary().is_some(),
            following: colors::follow::following(),
            programs: walls::setter::PROGRAMS
                .iter()
                .filter(|p| cfg!(test) || walls::setter::installed(p))
                .map(|p| p.id)
                .collect(),
            folders: self.wall_folders(),
            login_managed: walls::startup::managed(&text),
            login_lines: tree.gather(walls::startup::user_lines, |l, f| l.file = tag(f)),
            login_moved: tree.gather(walls::startup::moved_lines, |l, f| l.file = tag(f)),
            login_block: walls::startup::block_text(&text),
            own_colors: Vec::new(),
            qt_style: Default::default(),
            qt_style_advice: Default::default(),
            fsc_facts: self.desk.fsc_facts.take(),
            icon_scan: self.desk.icon_scan.take(),
            toolkit_scan: self.desk.toolkit_scan.take(),
            toolkits_found: toolkits_page::installed(),
            bar_scan: self.desk.bar_scan.take(),
            desktop_scan: self.desk.desktop_scan.take(),
            key_scan: self.desk.key_scan.take(),
            apps_scan: self.desk.apps_scan.take(),
            apps_env: apps_page::Env::read(&text, &tree),
            keyring: self.desk.keyring.take(),
            login_apps: self.desk.login_apps.take(),
            sound: self.desk.sound.take(),
            time: self.desk.time.take(),
            time_busy: self.desk.time_busy,
            input_devices: self.desk.input_devices.take(),
            login_apps_ours: !crate::desktop::started_by(&text, crate::login_apps::PART).is_empty(),
            key_block: crate::desktop_keys::block_text(&text),
            away: away_page::Away::read(&self.settings.bar),
            bar_installed: crate::bar::installed(&paths::apps_config_home()),
            bar_version: crate::bar::installed_version(&paths::apps_config_home()),
            bar_running: !cfg!(test)
                && !crate::bar::running_pids(&paths::apps_config_home()).is_empty(),
            bar_login_lines: tree.gather(crate::bar::user_lines, |l, f| l.file = tag(f)),
            bar_login_moved: tree.gather(crate::bar::moved_lines, |l, f| l.file = tag(f)),
            bar_login_block: crate::bar::block_text(&text),
            notify_lines: tree.gather(crate::notify::user_lines, |l, f| l.file = tag(f)),
            notify_moved: tree.gather(crate::notify::moved_lines, |l, f| l.file = tag(f)),
            bar_keys: tree.gather(crate::bar_keys::user_binds, |b, f| b.file = tag(f)),
            bar_keys_moved: tree.gather(crate::bar_keys::moved_binds, |b, f| b.file = tag(f)),
            cursor_lines: tree.gather(crate::icons::lines_that_win, |l, f| l.file = tag(f)),
            cursor_moved: tree.gather(crate::icons::moved_lines, |_, _| {}),
            cursor_managed: crate::icons::managed(&text),
            displays: displays_page::Config::read(&tree, &text),
            icon_pins: colors::pins::find(&colors::qt_style::hypr_sources(&config))
                .into_iter()
                .filter(|p| crate::icons::PIN_KEYS.contains(&p.key.as_str()))
                .collect(),
            ..Default::default()
        };
        self.refresh_fsc(&tree);
        self.refresh_desktop(&tree);
        // Only the two variables are needed, not all of Desktop::read.
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let uses_ct = matches!(env("QT_QPA_PLATFORMTHEME").as_deref(), Some("qt5ct" | "qt6ct"));
        self.desk.qt_style =
            colors::qt_style::Override::read(env(colors::qt_style::VAR), &self.qt_style_sources());
        let styles: Vec<(&str, Option<String>)> = qt_ct_configs(&paths::apps_config_home())
            .into_iter()
            .map(|(id, _, style)| (id, style))
            .collect();
        self.desk.qt_style_advice = self.desk.qt_style.advice(uses_ct, &styles);
        self.desk.own_colors = self
            .desk
            .targets
            .iter()
            .filter_map(|t| {
                let kind = colors::adopt::Kind::of(t.id)?;
                let text = std::fs::read_to_string(&t.config).unwrap_or_default();
                Some((t.id, colors::adopt::own(kind, &text), colors::adopt::taken(kind, &text)))
            })
            .collect();
    }

    fn run_command(&mut self, name: &str, payload: &Value) -> Result<Option<String>> {
        match name {
            n if n.starts_with("displays.") => self.displays_command(n, payload),
            // --- rules ---
            "rule.add" => {
                let id = self.config.next_id("rule");
                let mut rule = WindowRule::new(&id);
                if let Some(class) = payload.get("class").and_then(Value::as_str) {
                    rule.match_.class = Some(class.to_string());
                    rule.name = format!("{}-shade", slugify(class));
                }
                self.config.rules.push(rule);
                Ok(Some(format!("Added rule {id}")))
            }
            "rule.update" => {
                let rule: WindowRule = from_field(payload, "rule")?;
                let idx = self.rule_index(&rule.id)?;
                self.config.rules[idx] = rule;
                Ok(None)
            }
            "rule.remove" => {
                let idx = self.rule_index(id_of(payload)?)?;
                let removed = self.config.rules.remove(idx);
                Ok(Some(format!("Removed rule for {}", removed.match_.summary())))
            }
            "rule.duplicate" => {
                let idx = self.rule_index(id_of(payload)?)?;
                let mut copy = self.config.rules[idx].clone();
                copy.id = self.config.next_id("rule");
                if !copy.name.is_empty() {
                    copy.name = format!("{}-copy", copy.name);
                }
                self.config.rules.insert(idx + 1, copy);
                Ok(Some("Duplicated rule".into()))
            }
            "rule.move" => {
                let idx = self.rule_index(id_of(payload)?)?;
                let delta = payload.get("delta").and_then(Value::as_i64).unwrap_or(0);
                move_item(&mut self.config.rules, idx, delta);
                Ok(None)
            }
            "rule.setEnabled" => {
                let idx = self.rule_index(id_of(payload)?)?;
                self.config.rules[idx].enabled =
                    payload.get("enabled").and_then(Value::as_bool).unwrap_or(true);
                Ok(None)
            }
            "rule.setName" => {
                let idx = self.rule_index(id_of(payload)?)?;
                self.config.rules[idx].name = payload
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                Ok(None)
            }
            "rule.setMatch" => {
                let idx = self.rule_index(id_of(payload)?)?;
                let field = |key: &str| -> Option<String> {
                    payload
                        .get(key)
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                };
                let m = &mut self.config.rules[idx].match_;
                if payload.get("class").is_some() {
                    m.class = field("class");
                }
                if payload.get("title").is_some() {
                    m.title = field("title");
                }
                if payload.get("initialClass").is_some() {
                    m.initial_class = field("initialClass");
                }
                if payload.get("initialTitle").is_some() {
                    m.initial_title = field("initialTitle");
                }
                Ok(None)
            }
            "rule.setTag" => self.set_tag(payload),
            "rule.clearTag" => {
                let idx = self.rule_index(id_of(payload)?)?;
                let slot = slot_of(payload)?;
                self.config.rules[idx].set_tag(None, slot);
                Ok(None)
            }

            // --- layers ---
            "layer.add" => {
                let ns =
                    payload.get("namespace").and_then(Value::as_str).unwrap_or("*").to_string();
                if self.config.layers.iter().any(|l| l.namespace == ns) {
                    return Err(Error::other(format!("{ns} is already in the list")));
                }
                let id = self.config.next_id("layer");
                self.config.layers.push(LayerEntry::new(id, &ns));
                Ok(Some(format!("Added layer {ns}")))
            }
            "layer.update" => {
                let entry: LayerEntry = from_field(payload, "layer")?;
                let idx = self.layer_index(&entry.id)?;
                self.config.layers[idx] = entry;
                Ok(None)
            }
            "layer.remove" => {
                let idx = self.layer_index(id_of(payload)?)?;
                let removed = self.config.layers.remove(idx);
                Ok(Some(format!("Removed layer {}", removed.namespace)))
            }

            // --- binds and startup ---
            "bind.add" => {
                let id = self.config.next_id("bind");
                self.config.binds.push(Bind {
                    id: id.clone(),
                    enabled: true,
                    key: payload
                        .get("key")
                        .and_then(Value::as_str)
                        .unwrap_or("SUPER + W")
                        .to_string(),
                    action: Action::ReloadShaders,
                });
                Ok(Some(format!("Added keybind {id}")))
            }
            "bind.update" => {
                let bind: Bind = from_field(payload, "bind")?;
                let idx = self
                    .config
                    .binds
                    .iter()
                    .position(|b| b.id == bind.id)
                    .ok_or_else(|| Error::other(format!("no keybind {}", bind.id)))?;
                self.config.binds[idx] = bind;
                Ok(None)
            }
            "bind.remove" => {
                let id = id_of(payload)?;
                let before = self.config.binds.len();
                self.config.binds.retain(|b| b.id != id);
                if self.config.binds.len() == before {
                    return Err(Error::other(format!("no keybind {id}")));
                }
                Ok(Some("Removed keybind".into()))
            }
            "startup.add" => {
                let id = self.config.next_id("start");
                self.config.startup.push(StartupAction {
                    id: id.clone(),
                    enabled: true,
                    action: Action::ReloadShaders,
                });
                Ok(Some(format!("Added startup action {id}")))
            }
            "startup.update" => {
                let action: StartupAction = from_field(payload, "startup")?;
                let idx = self
                    .config
                    .startup
                    .iter()
                    .position(|s| s.id == action.id)
                    .ok_or_else(|| Error::other(format!("no startup action {}", action.id)))?;
                self.config.startup[idx] = action;
                Ok(None)
            }
            "startup.remove" => {
                let id = id_of(payload)?;
                self.config.startup.retain(|s| s.id != id);
                Ok(Some("Removed startup action".into()))
            }

            // --- border shaders ---
            "border.setFocused" => {
                let shader = shader_ref_of(payload)?;
                let b = &mut self.config.borders;
                if payload.get("inside").and_then(Value::as_bool).unwrap_or(false) {
                    b.focused_inside = shader;
                } else {
                    b.focused = shader;
                }
                Ok(None)
            }
            "border.addApp" => {
                let class = payload
                    .get("class")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or_default()
                    .to_string();
                if class.is_empty() {
                    return Err(Error::other("name the app's window class first"));
                }
                if self.config.borders.apps.iter().any(|a| a.class == class) {
                    return Err(Error::other(format!("{class} is already in the list")));
                }
                let id = self.config.next_id("border");
                self.config.borders.apps.push(AppBorder {
                    id,
                    enabled: true,
                    class: class.clone(),
                    shader: None,
                });
                Ok(Some(format!("Added {class}")))
            }
            "border.updateApp" => {
                let app: AppBorder = from_field(payload, "app")?;
                let have = self
                    .config
                    .borders
                    .apps
                    .iter_mut()
                    .find(|a| a.id == app.id)
                    .ok_or_else(|| Error::other(format!("no border entry {}", app.id)))?;
                *have = app;
                Ok(None)
            }
            "border.removeApp" => {
                let id = id_of(payload)?;
                let apps = &mut self.config.borders.apps;
                let before = apps.len();
                apps.retain(|a| a.id != id);
                if apps.len() == before {
                    return Err(Error::other(format!("no border entry {id}")));
                }
                Ok(Some("Removed the app's border".into()))
            }

            // --- config-level settings ---
            "config.update" => self.update_config(payload),
            "config.save" => self.save().map(Some),
            "config.reload" => self.reload_from_disk().map(Some),
            "config.removeBlock" => self.remove_block().map(Some),

            // --- app settings ---
            "app.removePlan" | "app.removeAll" => self.removal_command(name, payload),
            "notice.dismiss" => {
                let id = id_of(payload)?.to_string();
                if !self.settings.dismissed_notices.contains(&id) {
                    self.settings.dismissed_notices.push(id);
                    self.settings.save()?;
                }
                Ok(None)
            }
            "app.report" => {
                self.report = Some(self.bug_report());
                Ok(None)
            }
            "settings.update" => {
                let settings: Settings = from_field(payload, "settings")?;
                let path_changed = settings.config_path != self.settings.config_path;
                let restyled = settings.style != self.settings.style;
                let recareted = settings.caret != self.settings.caret;
                self.settings = settings;
                self.settings.save()?;
                // A bar drawn in the app's style follows it, and the
                // launcher's caret follows the app's.
                let home = paths::apps_config_home();
                let bar_follows = (restyled && self.settings.bar.style == "app") || recareted;
                if bar_follows && crate::bar::installed(&home) {
                    crate::bar::write_settings(&home, &self.bar_drawn(), &self.bar_machine())?;
                }
                if path_changed {
                    return self.reload_from_disk().map(Some);
                }
                Ok(Some("Settings saved".into()))
            }

            // --- shaders ---
            "shader.rescan" => {
                self.rescan_shaders();
                Ok(Some(format!("Found {} shaders", self.shaders.len())))
            }
            "shader.setParam" => self.stage_shader_param(payload),
            "shader.setDuration" => {
                let seconds = payload.get("seconds").and_then(Value::as_f64).map(|v| v as f32);
                self.stage(payload, |draft, info| draft.set_duration(info, seconds))?;
                Ok(None)
            }
            "shader.setOverlay" => {
                let on = payload.get("overlay").and_then(Value::as_bool).unwrap_or(false);
                self.stage(payload, |draft, info| draft.set_overlay(info, on))?;
                Ok(None)
            }
            "shader.revert" => self.revert_shader(payload),
            "shader.save" => self.save_shader(payload),
            "shader.reload" => {
                hyprctl::reload_shaders()?;
                Ok(Some("Asked the plugin to reload its shaders".into()))
            }
            "shader.read" => {
                let path = path_of(payload)?;
                let text = paths::read_to_string(&path)?;
                Ok(Some(text))
            }

            // --- live preview ---
            "live.apply" => {
                let action: Action = from_field(payload, "action")?;
                hyprctl::dispatch(&action)?;
                Ok(Some(format!("Applied: {}", action.summary())))
            }
            "live.refresh" => {
                self.refresh_live();
                Ok(None)
            }

            // --- Hyprland look ---
            "look.set" => {
                let key = payload.get("key").and_then(Value::as_str).unwrap_or_default();
                let opt = look::require(key)?;
                let value = look::parse(opt, payload.get("value").unwrap_or(&Value::Null))?;
                // "Default" on a choice such as the acceleration profile:
                // Hyprland takes no empty name, so it is left unset instead,
                // to the user's own config or the device's default.
                if opt.kind == look::Kind::Choice && value == LookValue::Text(String::new()) {
                    return self.run_command("look.reset", &json!({ "key": key }));
                }
                // Apply before storing, so a value Hyprland refuses is never
                // saved into the block.
                if self.live_for(key) {
                    look::apply_live(&[(key, &value)])?;
                    self.live.look.insert(key.to_string(), value.clone());
                }
                self.look.values.insert(key.to_string(), value);
                Ok(None)
            }
            "look.keepMine" => {
                let key = payload.get("key").and_then(Value::as_str).unwrap_or_default();
                if payload.get("keep").and_then(Value::as_bool).unwrap_or(true) {
                    self.look.keep_values.insert(key.to_string());
                } else {
                    self.look.keep_values.remove(key);
                }
                Ok(None)
            }
            "look.reset" => {
                let key = payload.get("key").and_then(Value::as_str).unwrap_or_default();
                self.look.keep_values.remove(key);
                if self.look.values.remove(key).is_some() && self.live_for(key) {
                    self.resync_look()?;
                }
                Ok(None)
            }
            "look.resetAll" => {
                // Only the pages named, when some are: the Look page's
                // "Clear all" must not take the title bars with it.
                let pages: Option<Vec<&str>> = payload
                    .get("pages")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_str).collect());
                let on_pages = |key: &str| match &pages {
                    None => true,
                    Some(p) => p.contains(&look::page_of(key)),
                };
                let gone: Vec<String> =
                    self.look.values.keys().filter(|k| on_pages(k)).cloned().collect();
                let n = gone.len();
                for k in &gone {
                    self.look.values.remove(k);
                    self.look.keep_values.remove(k);
                }
                if n > 0 && gone.iter().any(|k| self.live_for(k)) {
                    self.resync_look()?;
                }
                Ok(Some(format!(
                    "Cleared {n} look setting{} — save to take them out of hyprland.lua",
                    if n == 1 { "" } else { "s" }
                )))
            }
            "motion.set" => self.set_animation(payload),
            "motion.reset" => {
                let name = payload.get("leaf").and_then(Value::as_str).unwrap_or_default();
                self.look.keep_animations.remove(name);
                if self.look.animations.remove(name).is_some() && self.look_is_live() {
                    self.resync_look()?;
                }
                Ok(None)
            }
            "motion.keepMine" => {
                let name = payload.get("leaf").and_then(Value::as_str).unwrap_or_default();
                if payload.get("keep").and_then(Value::as_bool).unwrap_or(true) {
                    self.look.keep_animations.insert(name.to_string());
                } else {
                    self.look.keep_animations.remove(name);
                }
                Ok(None)
            }
            "motion.resetAll" => {
                let n = self.look.animations.len() + self.look.curves.len();
                self.look.animations.clear();
                self.look.curves.clear();
                self.look.keep_animations.clear();
                if n > 0 && self.look_is_live() {
                    self.resync_look()?;
                }
                Ok(Some("Cleared every animation and curve set here".into()))
            }
            "preset.save" => self.save_preset(payload),
            "preset.apply" => self.apply_preset(payload),
            "preset.undo" => self.undo_preset(),
            "preset.delete" => {
                let entry = self.preset_named(payload)?.clone();
                let path =
                    entry.path.ok_or_else(|| Error::other("built-in themes cannot be deleted"))?;
                std::fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
                self.rescan_presets();
                Ok(Some(format!("Deleted the theme {}", entry.preset.name)))
            }
            "preset.import" => {
                let from =
                    paths::expand(payload.get("path").and_then(Value::as_str).unwrap_or_default());
                let p = preset::load(&from)?;
                let replace = payload.get("replace").and_then(Value::as_bool).unwrap_or(false);
                let path = preset::save_into(&preset::dir(), &p, replace)?;
                self.rescan_presets();
                Ok(Some(format!("Imported {} into {}", p.name, paths::contract(&path))))
            }
            "preset.export" => {
                let entry = self.preset_named(payload)?.clone();
                let to =
                    paths::expand(payload.get("to").and_then(Value::as_str).unwrap_or_default());
                if to.as_os_str().is_empty() {
                    return Err(Error::other("no file to export to"));
                }
                let text = serde_json::to_string_pretty(&entry.preset)?;
                paths::write_atomic(&to, &format!("{text}\n"))?;
                Ok(Some(format!("Exported {} to {}", entry.preset.name, paths::contract(&to))))
            }
            "preset.rescan" => {
                self.rescan_presets();
                Ok(None)
            }
            "curve.set" => self.set_curve(payload),
            "curve.remove" => self.remove_curve(payload),
            "look.discard" => {
                self.look = self.saved_look.clone();
                // What marks a block still to be written anew (see
                // `saved_look_of`) is the saved one's alone.
                self.look.version = look::LOOK_VERSION;
                self.moves.clear();
                if self.live.running {
                    self.resync_look()?;
                }
                Ok(Some("Put the look back to what hyprland.lua says".into()))
            }
            "look.resync" => {
                if self.live.running {
                    self.resync_look()?;
                }
                Ok(None)
            }

            // --- look rules ---
            "rule.addLook" => self.add_look_rule(payload),
            "rule.setLook" => self.set_look_rule(payload),
            "rule.removeLook" => {
                let id = id_of(payload)?.to_string();
                let at = self.look_rule_index(&id)?;
                let old = self.look.rules[at].clone();
                if self.look_is_live() {
                    look::eval(&rules::live_one(&id, None, &self.theirs(&[&old])))?;
                }
                self.look.rules.remove(at);
                // A moved rule deleted before saving: the original stays.
                self.moves.retain(|(_, m)| *m != id);
                Ok(None)
            }
            "rule.moveLook" => {
                let at = self.look_rule_index(id_of(payload)?)?;
                let delta = payload.get("delta").and_then(Value::as_i64).unwrap_or(0);
                move_item(&mut self.look.rules, at, delta);
                // Later rules win where two set the same thing.
                if self.look_is_live() {
                    look::eval(&rules::live_all(&self.look.rules, &self.theirs_all()))?;
                }
                Ok(None)
            }
            "rule.adopt" => self.adopt_rule(payload),

            // --- import ---
            "import.apply" => self.apply_import(),

            // --- themes ---
            "theme.writeExample" => {
                let p = theme::write_example()?;
                self.refresh_theme();
                Ok(Some(format!("Wrote {}", paths::contract(&p))))
            }
            "theme.reload" => {
                self.refresh_theme();
                Ok(Some(format!("{} themes available", self.themes.len())))
            }

            // --- desktop colors ---
            "colors.set" => self.set_colors(payload),
            "colors.defaults" => {
                // What shapes the scheme goes back; which apps take it, the
                // monitor, the opacities and how the wallpaper is followed
                // are the desktop's own.
                let fresh = colors::ColorSettings::default();
                let choices = serde_json::to_value(preset::ColorChoices::of(&fresh))?;
                self.set_colors(&choices)?;
                Ok(Some("Back to hyprcustard's own color choices: Apply puts them on".into()))
            }
            "colors.apply" => self.apply_colors(),
            "colors.wire" => self.wire_colors(payload),
            "colors.fix" => self.fix_colors(payload),
            "colors.handOver" => self.hand_over_colors(payload),
            "colors.takeHyprland" => {
                let done = self.take_hyprland_colors(true)?;
                Ok(Some(if done.is_empty() {
                    "Nothing of yours could be commented out: change those lines by hand".into()
                } else {
                    format!(
                        "Commented out your own {} in {}",
                        done.join(" and ").to_lowercase(),
                        paths::contract(&self.settings.resolved_config_path())
                    )
                }))
            }
            "colors.giveBack" => self.give_back_colors(payload),
            "colors.qtStyle" => {
                if payload.get("take").and_then(Value::as_bool).unwrap_or(false) {
                    self.take_out_qt_style()
                } else {
                    self.put_back_qt_style()
                }
            }
            "colors.follow" => {
                if payload.get("on").and_then(Value::as_bool).unwrap_or(false) {
                    self.start_following().map(Some)
                } else {
                    self.stop_following()?;
                    Ok(Some("Stopped following the wallpaper".into()))
                }
            }
            "colors.rebuild" => {
                // Look again: the wallpaper may have changed underneath.
                if !self.colors_building {
                    self.colors_built = None;
                }
                Ok(None)
            }
            "colors.reloadPalettes" => {
                let (palettes, problems) = colors::named::load_all();
                self.forget(Source::Palettes);
                self.problems.extend(
                    problems.into_iter().map(|text| Problem { source: Source::Palettes, text }),
                );
                self.palettes = palettes;
                self.colors_built = None;
                Ok(Some(format!("{} color schemes available", self.palettes.len())))
            }

            // --- wallpaper ---
            c if c.starts_with("wallpaper.") => self.wall_command(c, payload),
            c if c.starts_with("fsc.") => self.fsc_command(c, payload),
            c if c.starts_with("icons.") => self.icons_command(c, payload),
            c if c.starts_with("toolkits.") => self.toolkits_command(c, payload),
            c if c.starts_with("bar.") => self.bar_command(c, payload),
            c if c.starts_with("desktop.") => self.desktop_command(c, payload),
            c if c.starts_with("apps.") => self.apps_command(c, payload),
            c if c.starts_with("keys.") => self.keys_command(c, payload),
            c if c.starts_with("lock.") || c.starts_with("idle.") => self.away_command(c, payload),
            "opacity.set" => self.opacity_command(payload),
            "style.set" => self.style_command(payload),
            c if c.starts_with("bars.") => self.titlebars_command(c, payload),
            c if c.starts_with("input.") => self.input_command(c, payload),
            c if c.starts_with("sound.") => self.sound_command(c, payload),
            c if c.starts_with("time.") => self.time_command(c, payload),
            "night.set" => self.night_command(payload),
            "setup.startFromExample" => {
                let path = self.settings.resolved_config_path();
                if self.live.version.is_some_and(|v| v < crate::setup::FIRST_LUA) {
                    return Err(Error::other(
                        "this Hyprland reads hyprland.conf, not a Lua config; nothing was written",
                    ));
                }
                crate::setup::start_from_example(&path, Path::new(crate::setup::EXAMPLE))?;
                // What the app learns from their own lines, now that there
                // are some. Unsaved changes in the app stay.
                self.read_theirs();
                Ok(Some(format!(
                    "Started {} from Hyprland's example config; Hyprland reads it on its next reload",
                    paths::contract(&path)
                )))
            }

            other => Err(Error::other(format!("unknown command `{other}`"))),
        }
    }

    // -----------------------------------------------------------------------
    // Desktop colors
    // -----------------------------------------------------------------------

    /// What a colors build needs, to run away from the session: building
    /// from a wallpaper runs ffmpeg, which is too slow for the UI thread.
    pub fn colors_job(&self) -> (colors::ColorSettings, Vec<colors::Named>) {
        (self.settings.colors.clone(), self.palettes.clone())
    }

    /// Whether the page is waiting on a build.
    pub fn colors_need_build(&self) -> bool {
        self.colors_built.is_none() && !self.colors_building
    }

    /// Store a finished build — unless the choices changed while it ran, in
    /// which case it describes something no longer asked for.
    pub fn set_colors_built(
        &mut self,
        asked: &colors::ColorSettings,
        result: std::result::Result<colors::Built, String>,
    ) {
        self.colors_building = false;
        if colors_shape(asked) == colors_shape(&self.settings.colors) {
            self.colors_built = Some(result);
        }
    }

    /// Change some of the Colors page's choices. Only the keys given change.
    fn set_colors(&mut self, payload: &Value) -> Result<Option<String>> {
        let mut merged = serde_json::to_value(&self.settings.colors)?;
        let (Some(into), Some(from)) = (merged.as_object_mut(), payload.as_object()) else {
            return Err(Error::other("colors.set takes an object of choices"));
        };
        for (k, v) in from {
            if !into.contains_key(k) {
                return Err(Error::other(format!("there is no color choice called `{k}`")));
            }
            into.insert(k.clone(), v.clone());
        }
        let next: colors::ColorSettings = serde_json::from_value(merged)
            .map_err(|e| Error::other(format!("not a valid color choice: {e}")))?;
        let next = next.sanitized();
        if next == self.settings.colors {
            return Ok(None);
        }
        if colors_shape(&next) != colors_shape(&self.settings.colors) {
            self.colors_built = None;
        }
        let gap_changed = next.min_minutes != self.settings.colors.min_minutes;
        let how_changed = next.start_with != self.settings.colors.start_with;
        let was = colors::targets::Alphas::from(&self.settings.colors);
        let alphas = colors::targets::Alphas::from(&next);
        self.settings.colors = next;
        self.settings.save()?;
        // Opacities need no new scheme: the files the scheme already wrote
        // take them at once.
        if alphas != was {
            self.rewrite_for_alphas(was)?;
        }
        // How the watcher runs takes effect at once; what it follows only
        // changes on Apply.
        if let Some(mut following) = colors::follow::following() {
            let alphas_changed = following.opacity != self.settings.colors.opacity
                || following.terminal_opacity != self.settings.colors.terminal_opacity;
            if gap_changed || how_changed || alphas_changed {
                following.min_minutes = self.settings.colors.min_minutes;
                following.start_with = self.settings.colors.start_with.clone();
                following.opacity = self.settings.colors.opacity;
                following.terminal_opacity = self.settings.colors.terminal_opacity;
                colors::follow::write_snapshot(&following)?;
            }
            if how_changed {
                self.install_watcher(&following.start_with)?;
                return Ok(Some(match following.start_with.as_str() {
                    "systemd" => "The watcher now runs as a systemd user service".into(),
                    _ => "The watcher now starts with Hyprland".into(),
                }));
            }
        }
        Ok(None)
    }

    /// Follow the wallpaper from now on, with the page's choices as they are.
    fn start_following(&mut self) -> Result<String> {
        if self.settings.colors.source != "wallpaper" {
            return Err(Error::other(
                "following is for the wallpaper — choose The wallpaper first",
            ));
        }
        if colors::follow::binary().is_none() {
            return Err(Error::other(format!(
                "{} is not installed beside hyprcustard or on your PATH",
                colors::follow::PROGRAM
            )));
        }
        colors::follow::write_snapshot(&self.settings.colors)?;
        let how = self.settings.colors.start_with.clone();
        self.install_watcher(&how)?;
        Ok("Following the wallpaper: the colors change with it from now on, and from each login"
            .into())
    }

    /// Stop following: the snapshot goes (which a running watcher takes as
    /// its cue to exit), and so does whatever starts it at login.
    fn stop_following(&mut self) -> Result<()> {
        colors::follow::clear_snapshot()?;
        colors::follow::disable_systemd()?;
        self.set_watch_block(None)?;
        colors::follow::stop();
        Ok(())
    }

    /// Start the watcher now and at each login, the way `how` says, and
    /// undo the other way.
    fn install_watcher(&mut self, how: &str) -> Result<()> {
        let bin = colors::follow::binary()
            .ok_or_else(|| Error::other(format!("{} is not installed", colors::follow::PROGRAM)))?;
        if how == "systemd" {
            self.set_watch_block(None)?;
            colors::follow::stop();
            colors::follow::enable_systemd(&bin)
        } else {
            colors::follow::disable_systemd()?;
            self.set_watch_block(Some(&bin))?;
            colors::follow::start(&bin)
        }
    }

    /// Put the block that starts the watcher into the Hyprland config, or
    /// take it out. Nothing is written when nothing changes.
    fn set_watch_block(&mut self, binary: Option<&Path>) -> Result<()> {
        let path = self.settings.resolved_config_path();
        let text = if path.exists() { paths::read_to_string(&path)? } else { String::new() };
        let next = match binary {
            Some(b) => block::splice_with(
                &text,
                &colors::follow::startup_block(b),
                &colors::follow::MARKERS,
            )?,
            None => block::remove_with(&text, &colors::follow::MARKERS)?,
        };
        if next != text {
            crate::setup::require(&path)?;
            paths::backup(&path, self.settings.backups_to_keep)?;
            paths::write_atomic(&path, &next)?;
            self.hand_rules = read_hand_rules(&path);
        }
        Ok(())
    }

    /// The apps a scheme can be written for, as the disk has them now.
    /// Write hyprtoolkit's palette again in the app's look as it is now,
    /// when its colors target is on and has been written before, and tell
    /// open hyprtoolkit apps. Nothing happens when the text is the same.
    fn restyle_hyprtoolkit(&mut self) {
        if self.settings.colors.off.iter().any(|o| o == "hyprtoolkit") {
            return;
        }
        let list = self.color_targets();
        let Some(target) = list.iter().find(|t| t.id == "hyprtoolkit") else { return };
        if !target.installed || !target.file.is_file() {
            return;
        }
        let look = self.app_look();
        let text = colors::hyprtoolkit::render(&look);
        if std::fs::read_to_string(&target.file).ok().as_deref() == Some(text.as_str()) {
            return;
        }
        if paths::write_atomic(&target.file, &text).is_ok() {
            if let Some(scheme) = self.colors_applied.clone() {
                colors::targets::reload(target, &scheme);
            }
        }
    }

    /// Write Custard for GTK again in the app's look as it is now, once it
    /// has been used, and what libadwaita apps load, while that is on. GTK
    /// reads them as an app starts, so open apps keep theirs.
    fn restyle_gtk(&mut self) {
        let dir = colors::gtk_theme::dir();
        let home = paths::apps_config_home();
        let theme = colors::gtk_theme::ours(&dir);
        let shapes = colors::gtk_theme::shapes_on(&home);
        if !theme && !shapes {
            return;
        }
        let look = self.app_look();
        if theme {
            let desk = colors::toolkits::Desktop::read(&home);
            let _ = colors::gtk_theme::write(&dir, &look, &desk);
        }
        if shapes {
            let _ = colors::gtk_theme::write_shapes(&home, &look);
        }
    }

    /// The app's look as it is now: theme, style, font. Asks the desktop for
    /// its fonts, so it is for writing files; the pages show [`Self::look_shown`].
    pub(crate) fn app_look(&self) -> colors::hyprtoolkit::Look {
        self.look_with(&colors::hyprtoolkit::System::read(&paths::apps_config_home()))
    }

    /// The app's look with the fonts and icons the desktop had when the
    /// [`Desk`] facts were last read. Starts nothing, as the state is built
    /// on the window's own thread.
    fn look_shown(&self) -> colors::hyprtoolkit::Look {
        self.look_with(&self.desk.system)
    }

    fn look_with(&self, system: &colors::hyprtoolkit::System) -> colors::hyprtoolkit::Look {
        colors::hyprtoolkit::Look::of(
            &self.theme,
            &self.settings,
            self.colors_applied.as_ref(),
            system,
        )
    }

    /// Write the title bars' style file again in the app's look as it is
    /// now, when the saved look block loads it, and have Hyprland read it:
    /// a config-only reload, since the plugin keeps its buttons until then,
    /// with the unsaved edits laid back over.
    fn restyle_titlebars(&mut self) {
        let Some(file) = self.saved_look.bars_style_file.clone() else { return };
        let file = PathBuf::from(file);
        let marks = titlebars::Marks::install();
        let text = titlebars::style_file(&self.app_look(), marks.as_ref());
        let changed = std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str());
        if changed {
            guard_test_write(&file);
            if paths::write_atomic(&file, &text).is_err() {
                return;
            }
        }
        if changed && self.live.running {
            let _ = self.resync_look();
        }
    }

    fn color_targets(&self) -> Vec<colors::targets::Target> {
        colors::targets::all(&paths::apps_config_home(), &self.settings.resolved_config_path())
    }

    /// Write the scheme on show for every app turned on.
    fn apply_colors(&mut self) -> Result<Option<String>> {
        let built = match &self.colors_built {
            Some(Ok(b)) => b.scheme.clone(),
            Some(Err(e)) => return Err(Error::other(e.clone())),
            None => return Err(Error::other("the scheme is still being built")),
        };
        let mut msg = self.apply_scheme(&built, &self.settings.colors.clone())?;
        colors::keep_choices(&built, &self.settings.colors)?;
        // The watcher follows what was last applied: the new choices, or —
        // after applying something that is not the wallpaper — nothing.
        if let Some(following) = colors::follow::following() {
            if self.settings.colors.source == "wallpaper" {
                colors::follow::write_snapshot(&colors::ColorSettings {
                    start_with: following.start_with,
                    ..self.settings.colors.clone()
                })?;
            } else {
                self.stop_following()?;
                msg.push_str(". Stopped following the wallpaper");
            }
        }
        Ok(Some(msg))
    }

    /// After Hyprland has read new colors. With title bars in the app's
    /// style that is the whole config read again (`targets::reload`), which
    /// takes the unsaved edits off the desktop: they go back on.
    fn relay_after_colors(&mut self) {
        if self.live.running && self.saved_look.bars_style_file.is_some() {
            let _ = self.relay_look();
        }
    }

    /// Write `scheme` for the apps `choices` turn on, and reload them. The
    /// message says what happened.
    fn apply_scheme(
        &mut self,
        scheme: &colors::Scheme,
        choices: &colors::ColorSettings,
    ) -> Result<String> {
        let done = colors::apply(scheme, choices, &self.color_targets())?;
        self.colors_applied = Some(scheme.clone());
        if self.config.theme == "scheme" {
            self.refresh_theme();
        }
        if done.written.iter().any(|(name, _)| name == "Hyprland") {
            self.relay_after_colors();
        }
        Ok(done.summary(&scheme.name))
    }

    /// An app's own colors for the page: the ones it still defines itself,
    /// or the ones handed over.
    fn own_colors_view(&self, id: &str, taken: bool) -> Vec<Value> {
        let Some((_, own, gone)) = self.desk.own_colors.iter().find(|(i, ..)| *i == id) else {
            return Vec::new();
        };
        let scheme = self.colors_applied.as_ref();
        (if taken { gone } else { own })
            .iter()
            .map(|o| {
                json!({
                    "line": o.line,
                    "name": o.name,
                    "value": o.value,
                    "swatch": colors::scheme::hex(o.rgb),
                    "role": o.role,
                    "becomes": scheme.map(|s| colors::targets::color_of(s, &o.role)),
                })
            })
            .collect()
    }

    /// Hand some of an app's own colors over to the scheme: their lines are
    /// commented out, marked with the scheme color each one gets, and the
    /// colors file defines them from then on.
    fn hand_over_colors(&mut self, payload: &Value) -> Result<Option<String>> {
        let id = id_of(payload)?;
        let pairs: Vec<(String, String)> = payload
            .get("pairs")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|p| {
                        Some((
                            p.get("name")?.as_str()?.to_string(),
                            p.get("role")?.as_str()?.to_string(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let (t, kind) = self.own_colors_target(id)?;
        let text = paths::read_to_string(&t.config)?;
        let next = colors::adopt::hand_over(kind, &text, &pairs);
        let moved =
            colors::adopt::taken(kind, &next).len() - colors::adopt::taken(kind, &text).len();
        if moved == 0 {
            return Ok(Some(format!("None of {}'s colors were handed over", t.name)));
        }
        let backup = paths::backup(&t.config, self.settings.backups_to_keep)?;
        paths::write_atomic(&t.config, &next)?;
        let reloaded = self.rewrite_colors_file(&t)?;
        self.refresh_desk();
        let mut msg = format!(
            "{} of {}'s own colors now come from the scheme. Their lines in {} are commented \
             out, and Give them back restores them",
            moved,
            t.name,
            paths::contract(&t.config)
        );
        if let Some(b) = backup {
            msg.push_str(&format!(" (backup: {})", paths::contract(&b)));
        }
        if let Some(r) = reloaded {
            msg.push_str(&format!(". {r}"));
        }
        Ok(Some(msg))
    }

    /// Put an app's handed-over colors back as they were.
    fn give_back_colors(&mut self, payload: &Value) -> Result<Option<String>> {
        let id = id_of(payload)?;
        let (t, _) = self.own_colors_target(id)?;
        let text = paths::read_to_string(&t.config)?;
        let next = colors::adopt::give_back(&text);
        if next == text {
            return Ok(Some(format!("{} has no colors handed over", t.name)));
        }
        let backup = paths::backup(&t.config, self.settings.backups_to_keep)?;
        paths::write_atomic(&t.config, &next)?;
        let reloaded = self.rewrite_colors_file(&t)?;
        self.refresh_desk();
        let mut msg = format!("{}'s own colors are back as they were", t.name);
        if let Some(b) = backup {
            msg.push_str(&format!(" (backup: {})", paths::contract(&b)));
        }
        if let Some(r) = reloaded {
            msg.push_str(&format!(". {r}"));
        }
        Ok(Some(msg))
    }

    /// The files `QT_STYLE_OVERRIDE` is looked for in. A unit test leaves
    /// the shell profiles out, since they are in the real home.
    fn qt_style_sources(&self) -> Vec<colors::qt_style::Source> {
        let home = if cfg!(test) { None } else { dirs::home_dir() };
        colors::qt_style::sources(
            &paths::apps_config_home(),
            home.as_deref(),
            &self.settings.resolved_config_path(),
        )
    }

    /// Comment out every line that sets `QT_STYLE_OVERRIDE`, and have qt5ct
    /// and qt6ct choose the style it chose, so apps look the same.
    fn take_out_qt_style(&mut self) -> Result<Option<String>> {
        use colors::qt_style;
        let sources = self.qt_style_sources();
        let set: Vec<qt_style::Setting> =
            qt_style::find(&sources).into_iter().filter(|s| !s.taken).collect();
        let Some(value) = set.first().map(|s| s.value.clone()) else {
            return Ok(Some(format!("{} is not set in any file hyprcustard reads", qt_style::VAR)));
        };
        let keep = self.settings.backups_to_keep;
        let mut files = Vec::new();
        for src in sources.iter().filter(|src| set.iter().any(|s| s.path == src.path)) {
            let text = paths::read_to_string(&src.path)?;
            let next = qt_style::take_out(src.kind, &text);
            if next != text {
                guard_test_write(&src.path);
                paths::backup(&src.path, keep)?;
                paths::write_atomic(&src.path, &next)?;
                files.push(paths::contract(&src.path));
            }
        }
        let home = paths::apps_config_home();
        let mut styled = Vec::new();
        for (_, conf, style) in qt_ct_configs(&home) {
            if style.as_deref() == Some(value.as_str()) {
                continue;
            }
            let text = std::fs::read_to_string(&conf).unwrap_or_default();
            let next = colors::toolkits::ini_set(&text, "Appearance", &[("style", &value)]);
            guard_test_write(&conf);
            paths::backup(&conf, keep)?;
            paths::write_atomic(&conf, &next)?;
            styled.push(paths::contract(&conf));
        }
        self.refresh_desk();
        let mut msg = format!("Took {} out of {}", qt_style::VAR, files.join(", "));
        if !styled.is_empty() {
            msg.push_str(&format!(" and set the style to {value} in {}", styled.join(", ")));
        }
        msg.push_str(". Log out and back in for it to take effect");
        Ok(Some(msg))
    }

    /// Put back the `QT_STYLE_OVERRIDE` lines [`Self::take_out_qt_style`]
    /// took out. qt5ct's and qt6ct's style can stay: the variable wins
    /// over it again.
    fn put_back_qt_style(&mut self) -> Result<Option<String>> {
        use colors::qt_style;
        let sources = self.qt_style_sources();
        let taken: Vec<qt_style::Setting> =
            qt_style::find(&sources).into_iter().filter(|s| s.taken).collect();
        let mut files = Vec::new();
        for src in sources.iter().filter(|src| taken.iter().any(|s| s.path == src.path)) {
            let text = paths::read_to_string(&src.path)?;
            let next = qt_style::put_back(src.kind, &text);
            if next != text {
                guard_test_write(&src.path);
                paths::backup(&src.path, self.settings.backups_to_keep)?;
                paths::write_atomic(&src.path, &next)?;
                files.push(paths::contract(&src.path));
            }
        }
        self.refresh_desk();
        if files.is_empty() {
            return Ok(Some(format!(
                "hyprcustard has not taken {} out of anything",
                qt_style::VAR
            )));
        }
        Ok(Some(format!(
            "Put {} back in {}. Log out and back in for it to take effect",
            qt_style::VAR,
            files.join(", ")
        )))
    }

    fn own_colors_target(
        &self,
        id: &str,
    ) -> Result<(colors::targets::Target, colors::adopt::Kind)> {
        let t = self
            .color_targets()
            .into_iter()
            .find(|t| t.id == id)
            .ok_or_else(|| Error::other(format!("there is no app called `{id}`")))?;
        let kind = colors::adopt::Kind::of(t.id).ok_or_else(|| {
            Error::other(format!("{}'s own colors cannot be handed over", t.name))
        })?;
        Ok((t, kind))
    }

    /// Write again, with the opacities as they are now, the applied
    /// scheme's files that come out differently than at `was`.
    fn rewrite_for_alphas(&mut self, was: colors::targets::Alphas) -> Result<()> {
        let Some(s) = self.colors_applied.clone() else { return Ok(()) };
        let now = colors::targets::Alphas::from(&self.settings.colors);
        for t in self.color_targets().iter().filter(|t| t.installed) {
            if colors::targets::render(t.id, &s, was) != colors::targets::render(t.id, &s, now) {
                self.rewrite_colors_file(t)?;
                if t.id == "hyprland" {
                    self.relay_after_colors();
                }
            }
        }
        Ok(())
    }

    /// Write a target's colors file again with the scheme applied last, so a
    /// hand-over shows at once, and reload the app. Nothing when no scheme
    /// has been applied, or the app is turned off.
    fn rewrite_colors_file(&self, t: &colors::targets::Target) -> Result<Option<String>> {
        let Some(s) = &self.colors_applied else { return Ok(None) };
        if self.settings.colors.off.iter().any(|o| o == t.id) {
            return Ok(None);
        }
        colors::targets::write(t, s, &self.settings.colors)?;
        Ok(if t.wired { colors::targets::reload(t, s) } else { None })
    }

    /// Make one app's config load its colors file.
    fn wire_colors(&mut self, payload: &Value) -> Result<Option<String>> {
        let id = id_of(payload)?;
        let list = self.color_targets();
        let t = list.iter().find(|t| t.id == id).ok_or_else(|| {
            Error::other(format!("there is no app called `{id}` to write colors for"))
        })?;
        if t.wired {
            return Ok(Some(format!("{} already loads its colors", t.name)));
        }
        // A scheme already applied is written first, so the line has
        // something to load rather than waiting for the next Apply.
        if let Some(s) = &self.colors_applied {
            if !self.settings.colors.off.iter().any(|o| o == t.id) {
                colors::targets::write(t, s, &self.settings.colors)?;
            }
        }
        if t.id == "hyprland" {
            // Before its line is in: the lines taken out below can be in a
            // file that cannot be written.
            let others = self.edit_others(take_colors)?;
            paths::all_writable(others.iter().map(|(part, _)| part.path.as_path()))?;
        }
        if t.id == "claude" {
            // Known before it is replaced, to put back on the way out.
            let text = std::fs::read_to_string(&t.config).unwrap_or_default();
            self.settings.claude_theme_was = Some(colors::claude::theme_of(&text));
            self.settings.save()?;
        }
        let backup = colors::targets::wire(t, self.settings.backups_to_keep)?;
        // Their palette is out of the way only now.
        if t.id == "umbriel" {
            if let Some(s) = &self.colors_applied {
                colors::targets::write(t, s, &self.settings.colors)?;
            }
        }
        let mut taken = Vec::new();
        if t.id == "hyprland" {
            taken = self.take_hyprland_colors(false)?;
            self.hand_rules = read_hand_rules(&self.settings.resolved_config_path());
        }
        let config = paths::contract(&t.config);
        let mut msg = if t.id == "umbriel" {
            if self.colors_applied.is_some() {
                format!("Put the scheme's colors in {config} for the border shaders")
            } else {
                format!("Set your {config} aside; applying a scheme writes the border colors")
            }
        } else if t.line.is_empty() {
            format!("Made {config} your own, so {} reads the colors", t.name)
        } else if t.replaces {
            format!("Set your theme in {config} aside and started a new one that loads the colors")
        } else if t.id == "kvantum" {
            format!("Set Kvantum to the {} theme in {config}", colors::toolkits::KVANTUM_THEME)
        } else if matches!(t.id, "qt6ct" | "qt5ct") {
            format!("Set {} to the hyprcustard colors in {config}", t.id)
        } else if t.id == "starship" {
            format!("Pointed Starship at the hyprcustard palette in {config}")
        } else if t.id == "claude" {
            format!(
                "Set Claude Code to the hyprcustard theme in {config}; in a session that is \
                 open, choose it with /theme"
            )
        } else if t.id == "papirus" {
            format!(
                "Made {} the icon theme for GTK, Qt and gsettings; apps opened from now on \
                 show it, and the Icons page can switch back",
                t.line
            )
        } else {
            format!("Added the colors line to {config}")
        };
        if !taken.is_empty() {
            msg.push_str(&format!(
                ", and commented out your own {}, which it sets now",
                taken.join(" and ").to_lowercase()
            ));
        }
        if let Some(b) = backup {
            msg.push_str(&format!(" (backup: {})", paths::contract(&b)));
        }
        Ok(Some(msg))
    }

    /// Comment out the user's own settings for what the Hyprland colors
    /// file sets, marked, where each has its lines to itself: the file is
    /// loaded at the end, so theirs would only be overridden. Returns the
    /// options done, by label. `backup` takes a backup first, for when this
    /// is its own edit rather than part of wiring, which took one.
    fn take_hyprland_colors(&mut self, backup: bool) -> Result<Vec<String>> {
        let path = self.settings.resolved_config_path();
        let text = paths::read_to_string(&path)?;
        let keys = colors::targets::HYPRLAND_KEYS.into_iter().collect();
        let (next, mut done) =
            theirs::comment_out_noting(&text, &keys, colors::targets::HYPRLAND_TAKEN_NOTE);
        // And in the files it loads, which the colors file comes after too.
        let others = self.edit_others(take_colors)?;
        for (part, _) in &others {
            done.extend(
                theirs::comment_out_noting(&part.text, &keys, colors::targets::HYPRLAND_TAKEN_NOTE)
                    .1,
            );
        }
        done.sort();
        done.dedup();
        if done.is_empty() {
            return Ok(Vec::new());
        }
        if backup {
            self.write_split(&path, &text, &next, &others)?;
        } else {
            paths::all_writable(others.iter().map(|(part, _)| part.path.as_path()))?;
            if next != text {
                paths::write_atomic(&path, &next)?;
            }
            self.write_split(&path, &next, &next, &others)?;
        }
        self.read_theirs();
        Ok(done.iter().map(|k| look::find(k).map_or(k.clone(), |o| o.label.to_string())).collect())
    }

    /// Make the change a target's row offers to let the scheme show: for
    /// GTK 3, switching to adw-gtk3; for either, taking out the lines in
    /// the Hyprland config that set the GTK theme or the light or dark
    /// preference back each time Hyprland runs them.
    fn fix_colors(&mut self, payload: &Value) -> Result<Option<String>> {
        let id = id_of(payload)?;
        let key = match id {
            "gtk3" => "gtk-theme",
            "gtk4" => "color-scheme",
            _ => return Err(Error::other(format!("there is nothing to fix for `{id}`"))),
        };
        let home = paths::apps_config_home();
        let dark = match (&self.colors_applied, &self.colors_built) {
            (Some(s), _) => s.dark,
            (None, Some(Ok(b))) => b.scheme.dark,
            _ => self.settings.colors.dark,
        };
        let took = self.take_out_pins(&[key])?;
        let took = (!took.is_empty()).then(|| took.join(", "));
        let desk = colors::toolkits::Desktop::read(&home);
        let msg = if id == "gtk3" && !desk.gtk_theme_follows() {
            let was =
                colors::toolkits::use_adw_gtk3(&home, &desk, dark, self.settings.backups_to_keep)?;
            let now = desk.adw_gtk3(dark).unwrap_or("adw-gtk3");
            let mut m = format!("Switched the GTK theme to {now} (it was {was})");
            if let Some(files) = &took {
                m.push_str(&format!(" and took the line that set it back out of {files}"));
            }
            m.push_str(". Apps opened from now on use it");
            m
        } else if let Some(files) = took {
            // Put the preference, and adw-gtk3's version, where the scheme
            // wants them now the line is out.
            let note = colors::toolkits::gtk_follow(&home, dark)
                .map(|n| format!(" ({n})"))
                .unwrap_or_default();
            let what = if id == "gtk3" { "GTK theme" } else { "light or dark preference" };
            format!(
                "Took the line that set the {what} out of {files}, and set it to match the \
                 scheme{note}"
            )
        } else {
            "There was nothing to change".to_string()
        };
        self.refresh_desk();
        Ok(Some(msg))
    }

    /// Comment out the lines in the Hyprland config, and the files it
    /// sources, that set any of `keys` with gsettings. Returns the files
    /// changed.
    fn take_out_pins(&self, keys: &[&str]) -> Result<Vec<String>> {
        use colors::pins;
        let sources = colors::qt_style::hypr_sources(&self.settings.resolved_config_path());
        let all = pins::find(&sources);
        let live: Vec<&pins::Pin> = keys.iter().flat_map(|k| pins::live(&all, k)).collect();
        let mut files = Vec::new();
        for src in sources.iter().filter(|src| live.iter().any(|p| p.path == src.path)) {
            let text = paths::read_to_string(&src.path)?;
            let next = pins::take_out(src.kind, &text, keys);
            if next != text {
                guard_test_write(&src.path);
                paths::backup(&src.path, self.settings.backups_to_keep)?;
                paths::write_atomic(&src.path, &next)?;
                files.push(paths::contract(&src.path));
            }
        }
        Ok(files)
    }

    fn colors_view(&self) -> Value {
        let c = &self.settings.colors;
        let built = match &self.colors_built {
            None => Value::Null,
            Some(Err(e)) => json!({ "ok": false, "error": e }),
            Some(Ok(b)) => json!({
                "ok": true,
                "scheme": scheme_view(&b.scheme),
                "candidates": b.candidates,
                "from": b.from,
                "monitors": b.monitors,
                "wallpaper": b.wallpaper.as_ref().map(|w| json!({
                    "program": w.program,
                    "monitor": w.monitor,
                    "path": paths::contract(&w.path),
                    "folder": w.folder().is_some(),
                    "showing": w.showing.as_ref().map(|p| paths::contract(p)),
                })),
            }),
        };
        let conflicts: Vec<&str> = colors::targets::HYPRLAND_KEYS
            .into_iter()
            .filter(|k| self.look.values.contains_key(*k))
            .filter_map(|k| look::find(k).map(|o| o.label))
            .collect();
        json!({
            "settings": c,
            "building": self.colors_building,
            "built": built,
            "applied": self.colors_applied.as_ref().map(scheme_view),
            "palettes": self.palettes.iter().map(|n| json!({
                "id": n.id,
                "name": n.name,
                "dark": n.dark,
                "file": n.file,
                "swatch": SWATCH.iter().map(|i| n.base16[*i].clone()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "styles": colors::scheme::STYLES.iter().map(|(id, label, hint)| json!({
                "id": id, "label": label, "hint": hint,
            })).collect::<Vec<_>>(),
            "targets": self.desk.targets.iter().map(|t| json!({
                "id": t.id,
                "name": t.name,
                "installed": t.installed,
                "on": !c.off.iter().any(|o| o == t.id),
                "wired": t.wired,
                "config": paths::contract(&t.config),
                "file": paths::contract(&t.file),
                "line": t.line,
                "place": t.place,
                "usage": t.usage,
                "warning": t.warning,
                "fix": t.fix,
                "replaces": t.replaces,
                "own": self.own_colors_view(t.id, false),
                "taken": self.own_colors_view(t.id, true),
            })).collect::<Vec<_>>(),
            "colorChoices": colors::adopt::CHOICES,
            "qtStyle": {
                "note": self.desk.qt_style_advice.note,
                "warn": self.desk.qt_style_advice.warn,
                "action": self.desk.qt_style_advice.action,
            },
            // What each choice is in the scheme applied last, for swatches.
            "choiceColors": self.colors_applied.as_ref().map(|s| {
                colors::adopt::CHOICES
                    .iter()
                    .map(|c| (c.to_string(), Value::from(colors::targets::color_of(s, c))))
                    .collect::<serde_json::Map<_, _>>()
            }),
            "hyprlandConflicts": conflicts,
            // The user's own lines setting what the colors file sets.
            "hyprlandOwn": self.config_values.iter()
                .filter(|h| colors::targets::HYPRLAND_KEYS.contains(&h.key.as_str()))
                .map(|h| json!({
                    "label": look::find(&h.key).map_or(h.key.as_str(), |o| o.label),
                    "line": h.line,
                    "file": h.file,
                    "alone": h.alone,
                }))
                .collect::<Vec<_>>(),
            "ffmpeg": self.desk.ffmpeg,
            "paletteDir": paths::contract(&colors::named::dir()),
            "appUsesScheme": self.config.theme == "scheme",
            "follow": {
                "on": self.desk.following.is_some(),
                "running": self.live.watch_running,
                "status": self.live.watch_status,
                "installed": self.desk.watch_installed,
                "systemd": self.systemd_session,
            },
        })
    }

    /// Re-read what the app learns from the user's own lines, in
    /// `hyprland.lua` and every file it loads.
    fn read_theirs(&mut self) {
        let path = self.settings.resolved_config_path();
        let tree = config_tree::read(&path);
        let tag = |f: &str| f.to_string();
        self.config_curves =
            tree.parts.iter().flat_map(|p| motion::curves_in_config(&p.text)).collect();
        self.config_animations = tree.gather(motion::hand_animations, |a, f| a.file = tag(f));
        self.config_values = tree.gather(theirs::hand_values, |v, f| v.file = tag(f));
        self.config_devices =
            tree.gather(crate::input_devices::hand_devices, |d, f| d.file = tag(f));
        self.config_buttons = tree.gather(titlebars::hand_buttons, |b, f| b.file = tag(f));
        self.hyprpm_at_login = tree.parts.iter().any(|p| titlebars::runs_hyprpm(&p.text));
        self.hand_rules = tree.gather(rules::in_config, |r, f| r.file = tag(f));
        self.config_files = tree.others().iter().map(|p| p.name.clone()).collect();
        self.unfollowed = tree.unfollowed;
    }

    /// Whether look edits should reach the compositor as they are made.
    fn look_is_live(&self) -> bool {
        self.live.running && self.settings.live_look_edits
    }

    /// Whether a change to `key` goes on the desktop at once: every one
    /// with live edits on, and a guarded one even with them off, so it is
    /// asked to be kept there and then rather than arriving unasked with
    /// the next save.
    fn live_for(&self, key: &str) -> bool {
        self.look_is_live() || (self.live.running && look::guarded(key))
    }

    /// Put one look value on the desktop without storing it — for following
    /// a slider while it is dragged. [`Session::command`] `look.set` stores it
    /// once the slider is let go.
    pub fn try_look(&self, key: &str, value: &Value) -> Result<()> {
        if !self.look_is_live() {
            return Ok(());
        }
        // `rule:<id>:<effect>`: one effect of a look rule, mid-drag.
        if let Some(rest) = key.strip_prefix("rule:") {
            let (id, effect) = rest.split_once(':').unwrap_or((rest, ""));
            let old = &self.look.rules[self.look_rule_index(id)?];
            let new = rules::edited(old, &json!({ "effects": { effect: value } }))?;
            return look::eval(&rules::live_one(id, Some(&new), &self.theirs(&[old, &new])));
        }
        let opt = look::require(key)?;
        let value = look::parse(opt, value)?;
        look::apply_live(&[(key, &value)])
    }

    /// Make the desktop match the app: re-read the file, then lay the
    /// unsaved overrides back over it.
    ///
    /// Hyprland cannot unset an option, so taking an override away live means
    /// reloading the config and re-applying everything else.
    fn resync_look(&mut self) -> Result<()> {
        hyprctl::reload_config_only()?;
        self.relay_look()
    }

    /// Lay the unsaved overrides over a config Hyprland has just read.
    fn relay_look(&mut self) -> Result<()> {
        if self.settings.live_look_edits {
            look::apply_all_live(&self.look, &self.theirs_all())?;
        } else {
            // A device's own settings are on the desktop at once, as the
            // guarded options are: see `input_page`.
            look::eval(&crate::input_devices::lua(&self.look.devices))?;
            // The guarded options are on the desktop even so: see `live_for`.
            let guarded: Vec<(&str, &LookValue)> = self
                .look
                .values
                .iter()
                .filter(|(k, _)| look::guarded(k))
                .map(|(k, v)| (k.as_str(), v))
                .collect();
            if !guarded.is_empty() {
                look::apply_live(&guarded)?;
            }
        }
        self.refresh_live_look();
        Ok(())
    }

    /// Re-read the look options from the compositor.
    fn refresh_live_look(&mut self) {
        self.live.look = look::read_live().unwrap_or_default();
        self.live.motion = motion::read_live().unwrap_or_default();
    }

    /// Labels of the saved overrides the compositor does not show, after a
    /// reload — meaning something later in the file sets them again.
    fn overridden_elsewhere(&self) -> Vec<String> {
        let mut lost: Vec<String> = self
            .saved_look
            .values
            .iter()
            .filter(|(k, v)| self.live.look.get(*k).is_some_and(|live| !live.same_as(v)))
            .map(|(k, _)| look::find(k).map_or_else(|| k.clone(), |o| o.label.to_lowercase()))
            .collect();
        lost.extend(motion::not_sticking(&self.saved_look.animations, &self.live.motion));
        lost
    }

    /// The user's own animation lines the next save comments out: those
    /// for a leaf the look block sets, standing alone on their lines, and
    /// not kept on purpose.
    fn animations_taken_over(&self) -> Vec<&motion::HandAnimation> {
        self.config_animations
            .iter()
            .filter(|h| {
                h.alone
                    && self.look.animations.contains_key(&h.leaf)
                    && !self.look.keep_animations.contains(&h.leaf)
            })
            .collect()
    }

    /// The user's own `hl.config` entries the next save comments out.
    fn values_taken_over(&self) -> Vec<&theirs::HandValue> {
        self.config_values
            .iter()
            .filter(|h| {
                h.alone
                    && self.look.values.contains_key(&h.key)
                    && !self.look.keep_values.contains(&h.key)
            })
            .collect()
    }

    /// Animations set here whose curve nothing in hyprland.lua defines.
    ///
    /// Hyprland keeps curves until it restarts, so one left over from an
    /// earlier edit works now and is gone after the next login.
    fn orphaned_curves(&self) -> Vec<String> {
        self.look
            .animations
            .iter()
            .filter(|(_, a)| {
                a.enabled
                    && a.bezier != "default"
                    && !self.look.curves.contains_key(&a.bezier)
                    && !self.config_curves.contains_key(&a.bezier)
            })
            .map(|(leaf, a)| {
                format!("{leaf} uses the curve {}, which hyprland.lua does not define", a.bezier)
            })
            .collect()
    }

    /// Set one animation leaf.
    fn set_animation(&mut self, payload: &Value) -> Result<Option<String>> {
        let name = payload.get("leaf").and_then(Value::as_str).unwrap_or_default();
        let leaf = motion::find(name)
            .ok_or_else(|| Error::other(format!("no animation called {name}")))?;
        let setting = motion::parse_setting(leaf, payload.get("setting").unwrap_or(&Value::Null))?;
        if setting.enabled && self.live.running {
            let known = self.look.curves.contains_key(&setting.bezier)
                || self.live.motion.curves.contains_key(&setting.bezier)
                || self.config_curves.contains_key(&setting.bezier);
            if !known {
                return Err(Error::other(format!("there is no curve called {}", setting.bezier)));
            }
        }
        if self.look_is_live() {
            look::eval(motion::animation_lua(name, &setting).trim_end())?;
            self.refresh_live_look();
        }
        self.look.animations.insert(name.to_string(), setting);
        Ok(None)
    }

    /// Define or redefine one curve.
    fn set_curve(&mut self, payload: &Value) -> Result<Option<String>> {
        let name = payload.get("name").and_then(Value::as_str).unwrap_or_default().trim();
        motion::check_curve_name(name)?;
        let points = motion::parse_points(payload.get("points").unwrap_or(&Value::Null))?;
        let fresh =
            !self.look.curves.contains_key(name) && !self.live.motion.curves.contains_key(name);
        if self.look_is_live() {
            look::eval(motion::curve_lua(name, &points).trim_end())?;
            self.live.motion.curves.insert(name.to_string(), points);
        }
        self.look.curves.insert(name.to_string(), points);
        Ok(fresh.then(|| format!("Added the curve {name}")))
    }

    /// Stop defining a curve here.
    fn remove_curve(&mut self, payload: &Value) -> Result<Option<String>> {
        let name = payload.get("name").and_then(Value::as_str).unwrap_or_default();
        if !self.look.curves.contains_key(name) {
            return Err(Error::other(format!("{name} is not defined here")));
        }
        // Not while something set here uses it: if the curve exists only in
        // this block, Hyprland would refuse those animations on the next read.
        let users: Vec<&str> = self
            .look
            .animations
            .iter()
            .filter(|(_, a)| a.enabled && a.bezier == name)
            .map(|(n, _)| n.as_str())
            .collect();
        if !users.is_empty() {
            return Err(Error::other(format!(
                "{name} is still used by {} — give those another curve first",
                users.join(", ")
            )));
        }
        self.look.curves.remove(name);
        if self.look_is_live() {
            self.resync_look()?;
        }
        Ok(Some(format!("Removed the curve {name}")))
    }

    /// A preview of what an import would pull in.
    pub fn import_preview(&self) -> Result<Value> {
        let path = self.settings.resolved_config_path();
        if !path.exists() {
            return Err(Error::other(format!("{} does not exist", paths::contract(&path))));
        }
        let text = paths::read_to_string(&path)?;
        let found = import::from_document(&text);
        Ok(json!({
            "summary": found.summary(),
            "empty": found.is_empty(),
            "rules": found.rules.iter().map(|r| json!({
                "name": r.name,
                "match": r.match_.summary(),
                "tags": r.tags.iter().map(|t| t.to_tag_string()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "layers": found.layers.iter().map(|l| json!({
                "namespace": l.namespace,
                "shader": l.shader.as_ref().map(|s| base_name(&s.path)),
                "openAnim": l.open_anim.as_ref().map(|s| base_name(&s.path)),
                "closeAnim": l.close_anim.as_ref().map(|s| base_name(&s.path)),
            })).collect::<Vec<_>>(),
            "binds": found.binds.iter().map(|b| json!({
                "key": b.key, "summary": b.action.summary(),
            })).collect::<Vec<_>>(),
            "startup": found.startup.iter().map(|s| json!({
                "summary": s.action.summary(),
            })).collect::<Vec<_>>(),
            "borders": found.borders.actions().iter().map(|a| json!({
                "summary": a.summary(),
            })).collect::<Vec<_>>(),
            "skipped": found.skipped,
        }))
    }

    fn apply_import(&mut self) -> Result<Option<String>> {
        let path = self.settings.resolved_config_path();
        let text = paths::read_to_string(&path)?;
        let found = import::from_document(&text);
        if found.is_empty() {
            return Ok(Some("Nothing to import".into()));
        }
        let summary = found.summary();

        for mut rule in found.rules {
            rule.id = self.config.next_id("rule");
            self.config.rules.push(rule);
        }
        for mut layer in found.layers {
            if let Some(existing) =
                self.config.layers.iter_mut().find(|l| l.namespace == layer.namespace)
            {
                existing.shader = layer.shader.or(existing.shader.clone());
                existing.open_anim = layer.open_anim.or(existing.open_anim.clone());
                existing.close_anim = layer.close_anim.or(existing.close_anim.clone());
            } else {
                layer.id = self.config.next_id("layer");
                self.config.layers.push(layer);
            }
        }
        for mut bind in found.binds {
            bind.id = self.config.next_id("bind");
            self.config.binds.push(bind);
        }
        for mut start in found.startup {
            start.id = self.config.next_id("start");
            self.config.startup.push(start);
        }
        let borders = found.borders;
        if borders.focused.is_some() {
            self.config.borders.focused = borders.focused;
        }
        if borders.focused_inside.is_some() {
            self.config.borders.focused_inside = borders.focused_inside;
        }
        for mut app in borders.apps {
            if let Some(have) = self.config.borders.apps.iter_mut().find(|a| a.class == app.class) {
                have.shader = app.shader;
                have.enabled = true;
            } else {
                app.id = self.config.next_id("border");
                self.config.borders.apps.push(app);
            }
        }

        Ok(Some(format!(
            "Imported {summary}. Nothing has been written yet — review, then Save. \
             The originals are still in your config outside the managed block; \
             remove them yourself once you are happy."
        )))
    }

    // -----------------------------------------------------------------------
    // Command helpers
    // -----------------------------------------------------------------------

    fn update_config(&mut self, payload: &Value) -> Result<Option<String>> {
        let mut rescan = false;
        let mut retheme = false;

        if let Some(dir) = payload.get("shaderDir").and_then(Value::as_str) {
            if dir.trim() != self.config.shader_dir {
                self.config.shader_dir = dir.trim().to_string();
                rescan = true;
            }
        }
        if let Some(v) = payload.get("useShaderDirVariable").and_then(Value::as_bool) {
            self.config.use_shader_dir_variable = v;
        }
        if let Some(v) = payload.get("loadMode").and_then(Value::as_str) {
            self.config.load_mode = match v {
                "hyprpm" => LoadMode::Hyprpm,
                "manual" => LoadMode::Manual,
                _ => LoadMode::None,
            };
        }
        if let Some(v) = payload.get("pluginSoPath").and_then(Value::as_str) {
            self.config.plugin_so_path = v.trim().to_string();
        }
        if let Some(v) = payload.get("startupDelaySecs").and_then(Value::as_f64) {
            self.config.startup_delay_secs = (v as f32).clamp(0.0, 30.0);
        }
        if let Some(v) = payload.get("theme").and_then(Value::as_str) {
            if v != self.config.theme {
                self.config.theme = v.to_string();
                retheme = true;
            }
        }

        if rescan {
            self.rescan_shaders();
        }
        if retheme {
            self.refresh_theme();
        }
        Ok(None)
    }

    fn set_tag(&mut self, payload: &Value) -> Result<Option<String>> {
        let idx = self.rule_index(id_of(payload)?)?;
        let slot = slot_of(payload)?;
        let info = slot.info();

        let tag = match info.kind {
            TagKind::Flag => {
                let on = payload.get("flag").and_then(Value::as_bool).unwrap_or(true);
                if on {
                    Some(Tag { slot, is_default: false, value: TagValue::Flag { on: true } })
                } else {
                    None
                }
            }
            TagKind::Path => {
                let path = payload
                    .get("path")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                match path {
                    None => None,
                    Some(p) => {
                        let duration = payload
                            .get("duration")
                            .and_then(Value::as_f64)
                            .map(|d| (d as f32).clamp(0.0, 5.0))
                            .filter(|_| info.seconds.any());
                        let is_default =
                            payload.get("isDefault").and_then(Value::as_bool).unwrap_or(false)
                                && info.supports_default;
                        Some(Tag {
                            slot,
                            is_default,
                            value: TagValue::Path(ShaderRef { path: p.to_string(), duration }),
                        })
                    }
                }
            }
        };

        self.config.rules[idx].set_tag(tag, slot);
        Ok(None)
    }

    /// Stage one parameter value against the shader's file.
    fn stage_shader_param(&mut self, payload: &Value) -> Result<Option<String>> {
        let name = payload
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::other("no parameter name given"))?
            .to_string();

        let value = match payload.get("value") {
            Some(Value::Number(n)) => ParamValue::Scalar(n.as_f64().unwrap_or(0.0) as f32),
            Some(Value::Bool(b)) => ParamValue::Scalar(if *b { 1.0 } else { 0.0 }),
            Some(Value::Array(items)) => {
                ParamValue::Vector(items.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect())
            }
            _ => return Err(Error::other("no value given")),
        };

        self.stage(payload, |draft, info| draft.set_param(info, &name, value))?;
        Ok(None)
    }

    /// Apply an edit to a shader's draft, and prove the whole draft still fits
    /// the file before keeping it.
    ///
    /// The dry run is what keeps a mistake — a `const` that is not there, or is
    /// declared twice — an error at the moment the slider moves rather than a
    /// surprise at save time, which is where it landed when every edit went
    /// straight to disk. It reads the file and throws the result away; a shader
    /// is a few kilobytes, and being told immediately is worth it.
    fn stage<F>(&mut self, payload: &Value, edit: F) -> Result<()>
    where
        F: FnOnce(&mut ShaderDraft, &ShaderInfo),
    {
        let path = path_of(payload)?;
        let key = path.to_string_lossy().into_owned();
        let info = self.shader_at(&key)?.clone();

        let mut draft = self.drafts.get(&key).cloned().unwrap_or_default();
        edit(&mut draft, &info);

        if !draft.is_empty() {
            let src = paths::read_to_string(&path)?;
            draft.apply(&src)?;
        }

        if draft.is_empty() {
            self.drafts.remove(&key);
        } else {
            self.drafts.insert(key, draft);
        }
        Ok(())
    }

    /// A shader's source with its staged edits applied, without writing them.
    ///
    /// This is what the preview renders: the file as it *would* be saved, so a
    /// slider that has not been committed anywhere is still what you see.
    pub fn shader_preview_source(&self, path: &str) -> Result<String> {
        if path == titlebars::PREVIEW {
            return Ok(self.titlebars_preview_lua());
        }
        let expanded = paths::expand(path);
        let src = paths::read_to_string(&expanded)?;
        match self.draft(&expanded.to_string_lossy()) {
            Some(draft) => draft.apply(&src),
            None => Ok(src),
        }
    }

    /// Describe a preview of one shader.
    ///
    /// The session does not run the preview — that owns child processes and
    /// outlives any one command — but it is the only thing that knows what
    /// should be in it.
    pub fn preview_request(
        &self,
        path: &str,
        size: (u32, u32),
        hold_secs: f32,
        background: u32,
        desktop_backdrop: bool,
    ) -> Result<preview::Request> {
        if path == titlebars::PREVIEW {
            return self.titlebars_preview_request(size, background, desktop_backdrop);
        }
        let expanded = paths::expand(path);
        let key = expanded.to_string_lossy().into_owned();
        let info = self.shader_at(&key)?;

        let plugin_so = hyprpm::plugin_so(&self.settings.plugin_name).ok_or_else(|| {
            Error::other(format!(
                "could not find {}.so — install the plugin from the Plugins page first",
                self.settings.plugin_name
            ))
        })?;

        Ok(preview::Request {
            original: expanded.clone(),
            source: self.shader_preview_source(path)?,
            is_animation: info.is_animation(),
            is_motion_driven: info.is_motion_driven(),
            plugin_so,
            size,
            hold_secs,
            background,
            desktop_backdrop,
            bars: false,
            border: info.border,
        })
    }

    /// Throw away one staged edit, or every edit staged for a shader.
    fn revert_shader(&mut self, payload: &Value) -> Result<Option<String>> {
        let path = path_of(payload)?;
        let key = path.to_string_lossy().into_owned();

        let item = match payload.get("item").and_then(Value::as_str) {
            None | Some("all") => DraftItem::All,
            Some("duration") => DraftItem::Duration,
            Some("overlay") => DraftItem::Overlay,
            Some(name) => DraftItem::Param(name.to_string()),
        };

        let Some(draft) = self.drafts.get_mut(&key) else {
            return Ok(None);
        };
        draft.revert(&item);
        let emptied = draft.is_empty();
        if emptied {
            self.drafts.remove(&key);
        }

        Ok(Some(match item {
            DraftItem::All => {
                format!("{} is back to what its file says", base_name(&key))
            }
            DraftItem::Duration => "Duration is back to what the file says".into(),
            DraftItem::Overlay => "Overlay is back to what the file says".into(),
            DraftItem::Param(name) => format!("{name} is back to what the file says"),
        }))
    }

    /// Write one shader's staged edits to its file.
    fn save_shader(&mut self, payload: &Value) -> Result<Option<String>> {
        let path = path_of(payload)?;
        let key = path.to_string_lossy().into_owned();

        let Some(draft) = self.draft(&key).cloned() else {
            return Ok(Some(format!("{} has no unsaved changes", base_name(&key))));
        };
        let staged = draft.len();

        let (info, backup) = shader::save_draft(&path, &draft, self.settings.backups_to_keep)?;
        self.drafts.remove(&key);
        self.replace_shader(info);

        let mut msg = format!(
            "Wrote {staged} change{} to {}",
            if staged == 1 { "" } else { "s" },
            paths::contract(&path)
        );
        if let Some(b) = backup {
            msg.push_str(&format!(" (backup: {})", paths::contract(&b)));
        }

        // The plugin reloads a shader when its mtime changes, so this is only
        // for the case where that is not enough — and only now that something
        // has actually been written.
        if self.settings.reload_shaders_after_edit && self.live.running {
            let _ = hyprctl::reload_shaders();
        }
        Ok(Some(msg))
    }

    fn replace_shader(&mut self, info: ShaderInfo) {
        if let Some(draft) = self.drafts.get_mut(&info.path) {
            draft.prune(&info);
        }
        self.drafts.retain(|_, d| !d.is_empty());
        match self.shaders.iter_mut().find(|s| s.path == info.path) {
            Some(slot) => *slot = info,
            None => self.shaders.push(info),
        }
    }

    /// Drop staged edits the files have caught up with, and any for a shader
    /// that is no longer there.
    fn prune_drafts(&mut self) {
        let shaders = &self.shaders;
        self.drafts.retain(|path, draft| match shaders.iter().find(|s| s.path == *path) {
            Some(info) => {
                draft.prune(info);
                !draft.is_empty()
            }
            None => false,
        });
    }

    // -----------------------------------------------------------------------
    // Look rules
    // -----------------------------------------------------------------------

    fn look_rule_index(&self, id: &str) -> Result<usize> {
        self.look
            .rules
            .iter()
            .position(|r| r.id == id)
            .ok_or_else(|| Error::other(format!("no look rule {id}")))
    }

    /// The user's own workspace rules for the workspaces these rules are
    /// for — run again around a live change, see [`crate::rules`].
    fn theirs(&self, touched: &[&Rule]) -> Vec<String> {
        let workspaces: Vec<&str> = touched.iter().filter_map(|r| r.workspace()).collect();
        let live_hand = self.hand_rules.iter().filter(|h| !self.is_moving(&h.text));
        rules::theirs_for(live_hand, &workspaces)
    }

    /// [`Session::theirs`] for every rule the app has or had on the desktop.
    fn theirs_all(&self) -> Vec<String> {
        let all: Vec<&Rule> = self.look.rules.iter().chain(&self.saved_look.rules).collect();
        self.theirs(&all)
    }

    fn is_moving(&self, text: &str) -> bool {
        self.moves.iter().any(|(t, _)| t == text)
    }

    fn next_look_rule_id(&self) -> String {
        let taken =
            |id: &str| self.look.rules.iter().chain(&self.saved_look.rules).any(|r| r.id == id);
        (1..).map(|n| format!("lr{n}")).find(|id| !taken(id)).expect("an unused id")
    }

    /// Refuse a second rule of the app's for one workspace: Hyprland merges
    /// them into one, so switching either off would switch off both.
    fn check_workspace_free(&self, rule: &Rule) -> Result<()> {
        if let Some(w) = rule.workspace().filter(|w| !w.is_empty()) {
            if self.look.rules.iter().any(|r| r.id != rule.id && r.workspace() == Some(w)) {
                return Err(Error::other(format!(
                    "there is already a rule here for workspace {w} — add to that one"
                )));
            }
        }
        Ok(())
    }

    /// Put a changed rule on the desktop and keep it, or refuse it with
    /// Hyprland's reason and keep the old one.
    fn put_look_rule(&mut self, at: Option<usize>, rule: Rule) -> Result<()> {
        self.check_workspace_free(&rule)?;
        if self.look_is_live() {
            let old = at.map(|i| self.look.rules[i].clone());
            let touched: Vec<&Rule> = old.iter().chain([&rule]).collect();
            let theirs = self.theirs(&touched);
            look::eval(&rules::live_one(&rule.id, Some(&rule), &theirs))?;
        }
        match at {
            Some(i) => self.look.rules[i] = rule,
            None => self.look.rules.push(rule),
        }
        Ok(())
    }

    fn add_look_rule(&mut self, payload: &Value) -> Result<Option<String>> {
        let kind: RuleKind = from_field(payload, "kind")?;
        let rule = rules::edited(&Rule::new(self.next_look_rule_id(), kind), payload)?;
        self.put_look_rule(None, rule)?;
        Ok(None)
    }

    fn set_look_rule(&mut self, payload: &Value) -> Result<Option<String>> {
        let at = self.look_rule_index(id_of(payload)?)?;
        let rule = rules::edited(&self.look.rules[at], payload)?;
        if rule != self.look.rules[at] {
            self.put_look_rule(Some(at), rule)?;
        }
        Ok(None)
    }

    /// Move one of the user's own rules into the look block, to be edited
    /// here. The original is commented out on the next save.
    fn adopt_rule(&mut self, payload: &Value) -> Result<Option<String>> {
        let text = payload.get("text").and_then(Value::as_str).unwrap_or_default();
        let hand = self
            .hand_rules
            .iter()
            .find(|h| h.text == text)
            .ok_or_else(|| Error::other("that rule is no longer in the file — reload"))?
            .clone();
        if self.is_moving(&hand.text) {
            return Ok(None);
        }
        let mut rule = match (&hand.rule, hand.alone) {
            (Some(r), true) => r.clone(),
            _ => return Err(Error::other("that rule cannot be moved")),
        };
        rule.id = self.next_look_rule_id();
        // Theirs and the moved copy are one rule; they merge as they should.
        if let Some(w) = rule.workspace().map(str::to_string) {
            if let Some(i) = self.look.rules.iter().position(|r| r.workspace() == Some(w.as_str()))
            {
                let mut merged = self.look.rules[i].clone();
                for (k, v) in rule.effects {
                    merged.effects.entry(k).or_insert(v);
                }
                merged.extra.extend(rule.extra);
                let id = merged.id.clone();
                // Queued only once Hyprland has taken the merged rule.
                self.put_look_rule(Some(i), merged)?;
                self.moves.push((hand.text, id));
                return Ok(Some(format!(
                    "Added it to the rule for workspace {w} — Save to move it"
                )));
            }
        }
        let id = rule.id.clone();
        self.put_look_rule(None, rule)?;
        self.moves.push((hand.text, id));
        Ok(Some("Moved here — Save comments out your original in hyprland.lua".into()))
    }

    fn rules_view(&self) -> Value {
        json!({
            "rules": self.look.rules.iter().map(Rule::view).collect::<Vec<_>>(),
            "changed": self.look.rules != self.saved_look.rules || !self.moves.is_empty(),
            "hand": self.hand_rules
                .iter()
                .filter(|h| h.look)
                .map(|h| h.view(self.is_moving(&h.text)))
                .collect::<Vec<_>>(),
            "catalog": rules::catalog(),
        })
    }

    fn rule_index(&self, id: &str) -> Result<usize> {
        self.config
            .rules
            .iter()
            .position(|r| r.id == id)
            .ok_or_else(|| Error::other(format!("no rule {id}")))
    }

    fn layer_index(&self, id: &str) -> Result<usize> {
        self.config
            .layers
            .iter()
            .position(|l| l.id == id)
            .ok_or_else(|| Error::other(format!("no layer {id}")))
    }
}

// ---------------------------------------------------------------------------
// Free helpers
// ---------------------------------------------------------------------------

/// Ask the compositor what is on screen.
///
/// Free of `Session`, and so free of anything the UI thread owns: starting
/// programs and waiting for them is no business of a thread that is meant to
/// be drawing.
pub fn probe_live() -> Live {
    let running = hyprctl::is_running();
    // One `hyprctl` for all of it: this is asked every five seconds for as
    // long as the window is open.
    let mut questions: Vec<String> =
        ["plugin list", "clients", "layers", "animations", "devices", "monitors all", "version"]
            .map(String::from)
            .to_vec();
    let look_at = questions.len();
    questions.extend(look::live_questions());
    let replies = if running { hyprctl::ask(&questions).unwrap_or_default() } else { Vec::new() };
    let reply = |i: usize| replies.get(i).map(String::as_str).unwrap_or_default();
    let loaded = hyprctl::plugins_in(reply(0));
    Live {
        running,
        plugin_loaded: loaded.iter().any(|n| n == "HyprWindowShade"),
        bars_loaded: loaded.iter().any(|n| n == titlebars::PLUGIN),
        old_bars_loaded: loaded.iter().any(|n| n == titlebars::OLD_PLUGIN),
        old_bars_enabled: crate::hyprpm::list()
            .is_ok_and(|l| l.iter().any(|p| p.name == titlebars::OLD_PLUGIN && p.enabled)),
        classes: hyprctl::classes_in(reply(1)).unwrap_or_default(),
        namespaces: hyprctl::layer_namespaces_in(reply(2)).unwrap_or_default(),
        look: look::live_from(replies.get(look_at..).unwrap_or_default()).unwrap_or_default(),
        motion: motion::live_in(reply(3)).unwrap_or_default(),
        devices: crate::devices::detect(reply(4)),
        displays: crate::displays::parse(reply(5)).unwrap_or_default(),
        version: crate::setup::version_of(reply(6)),
        watch_running: !colors::follow::running_pids().is_empty(),
        watch_status: colors::follow::read_status(),
    }
}

/// Whether a command only holds an edit until Save: nothing on disk, and no
/// program, changes, so there is nothing for [`Session::refresh_desk`] to
/// find. These are the ones a page sends at every step of a control. A
/// command belongs here only if that stays true of it; one left out is
/// merely slower.
fn only_stages(name: &str) -> bool {
    matches!(
        name,
        "look.set"
            | "look.reset"
            | "look.resetAll"
            | "look.keepMine"
            | "motion.set"
            | "motion.reset"
            | "motion.resetAll"
            | "motion.keepMine"
            | "curve.set"
            | "curve.remove"
            | "shader.setParam"
            | "shader.setDuration"
            | "shader.setOverlay"
            | "shader.revert"
    ) || ["rule.", "layer.", "bind.", "startup."].iter().any(|p| name.starts_with(p))
}

/// A file of the Hyprland config with the user's own settings for what the
/// colors file sets commented out.
fn take_colors(text: &str, _: &str) -> Result<String> {
    let keys = colors::targets::HYPRLAND_KEYS.into_iter().collect();
    Ok(theirs::comment_out_noting(text, &keys, colors::targets::HYPRLAND_TAKEN_NOTE).0)
}

/// The text of the file `name` (empty for `hyprland.lua`, whose text is
/// `main`), among the files it loads.
fn text_of<'a>(
    name: &str,
    main: &'a mut String,
    others: &'a mut [config_tree::Part],
) -> Option<&'a mut String> {
    if name.is_empty() {
        Some(main)
    } else {
        others.iter_mut().find(|p| p.name == name).map(|p| &mut p.text)
    }
}

/// Apply `edit` to the first of `main` and `others` it changes; whether one
/// did. For a line whose file is not known.
fn take_anywhere(
    main: &mut String,
    others: &mut [config_tree::Part],
    edit: impl Fn(&str) -> Option<String>,
) -> bool {
    for text in std::iter::once(main).chain(others.iter_mut().map(|p| &mut p.text)) {
        if let Some(next) = edit(text) {
            *text = next;
            return true;
        }
    }
    false
}

/// Lines by file: "lines 1, 2", "line 4 of configs/env.lua", joined with
/// "; ", in the order given.
fn lines_where(found: &[(String, usize)]) -> String {
    let mut files: Vec<(&str, Vec<String>)> = Vec::new();
    for (file, n) in found {
        match files.iter_mut().find(|(f, _)| f == file) {
            Some((_, ns)) => ns.push(n.to_string()),
            None => files.push((file, vec![n.to_string()])),
        }
    }
    files
        .iter()
        .map(|(f, ns)| {
            let lines =
                format!("{} {}", if ns.len() == 1 { "line" } else { "lines" }, ns.join(", "));
            if f.is_empty() {
                lines
            } else {
                format!("{lines} of {f}")
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// "line 12", or "line 12 of configs/binds.lua" for a file it loads.
fn where_is(file: &str, line: usize) -> String {
    if file.is_empty() {
        format!("line {line}")
    } else {
        format!("line {line} of {file}")
    }
}

/// The curves the config at `path` and the files it loads define outside
/// the look block. Files that cannot be read define none; reading the
/// config proper reports that.
fn read_config_curves(path: &Path) -> BTreeMap<String, Option<motion::Points>> {
    let mut out = BTreeMap::new();
    for part in &config_tree::read(path).parts {
        out.extend(motion::curves_in_config(&part.text));
    }
    out
}

/// The entries of the `hl.config` tables in the config at `path` and the
/// files it loads.
fn read_config_values(path: &Path) -> Vec<theirs::HandValue> {
    config_tree::read(path).gather(theirs::hand_values, |v, f| v.file = f.to_string())
}

/// The CustardBars and hyprbars `add_button` calls in the config at `path` and the files it
/// loads, outside the app's blocks.
fn read_config_buttons(path: &Path) -> Vec<titlebars::HandButton> {
    config_tree::read(path).gather(titlebars::hand_buttons, |b, f| b.file = f.to_string())
}

/// Whether the config at `path`, or a file it loads, runs `hyprpm reload`.
fn read_hyprpm_at_login(path: &Path) -> bool {
    config_tree::read(path).parts.iter().any(|p| titlebars::runs_hyprpm(&p.text))
}

/// The `hl.animation` calls in the config at `path` and the files it loads,
/// outside the app's blocks.
fn read_config_animations(path: &Path) -> Vec<motion::HandAnimation> {
    config_tree::read(path).gather(motion::hand_animations, |a, f| a.file = f.to_string())
}

/// The rule calls in the config at `path` and the files it loads, outside
/// the app's blocks.
fn read_hand_rules(path: &Path) -> Vec<HandRule> {
    config_tree::read(path).gather(rules::in_config, |r, f| r.file = f.to_string())
}

/// What the file holds, as the app compares the look against to say whether
/// it needs saving. A block moved over from hyprbars as it was read is in
/// the app as CustardBars' already, but still hyprbars' Lua in the file:
/// marked as different, so Save is offered and writes it anew.
fn saved_look_of(look: &Look) -> Look {
    let mut saved = look.clone();
    if look.migrated {
        saved.version = 0;
    }
    saved
}

fn read_look(path: &Path) -> Result<Look> {
    if !path.exists() {
        return Ok(Look::default());
    }
    look::read(&paths::read_to_string(path)?)
}

pub(crate) fn read_config(path: &Path) -> Result<Config> {
    if !path.exists() {
        return Ok(Config::default());
    }
    let text = paths::read_to_string(path)?;
    match block::split(&text)? {
        Some(s) => Ok(block::extract_state(&s.inner)?.unwrap_or_default()),
        None => Ok(Config::default()),
    }
}

/// The base16 slots a palette's swatch shows: background, two grays, then
/// the accents.
const SWATCH: [usize; 10] = [0x0, 0x2, 0x5, 0x8, 0x9, 0xA, 0xB, 0xC, 0xD, 0xE];

/// The choices that decide what a build produces. Opacity, which apps are
/// on and how the watcher runs only matter later, so changing them keeps
/// the build.
/// qt6ct's and qt5ct's configs, where they are installed or set up, with
/// the style each chooses.
fn qt_ct_configs(config_home: &Path) -> Vec<(&'static str, PathBuf, Option<String>)> {
    ["qt6ct", "qt5ct"]
        .iter()
        .filter_map(|id| {
            let conf = config_home.join(id).join(format!("{id}.conf"));
            let text = std::fs::read_to_string(&conf).ok();
            if text.is_none() && (cfg!(test) || paths::which(id).is_none()) {
                return None;
            }
            let style = text.and_then(|t| colors::toolkits::ini_get(&t, "Appearance", "style"));
            Some((*id, conf, style))
        })
        .collect()
}

/// A unit test writes only under the temp folder: the Hyprland config it
/// is pointed at, or the throwaway config home.
fn guard_test_write(path: &Path) {
    if cfg!(test) {
        assert!(path.starts_with(std::env::temp_dir()), "a test would write {}", path.display());
    }
}

fn colors_shape(c: &colors::ColorSettings) -> colors::ColorSettings {
    colors::ColorSettings {
        opacity: 1.0,
        terminal_opacity: None,
        off: Vec::new(),
        min_minutes: 0,
        start_with: String::new(),
        ..c.clone()
    }
}

fn scheme_view(s: &colors::Scheme) -> Value {
    json!({
        "name": s.name,
        "dark": s.dark,
        "source": s.source,
        "roles": s.roles,
        "base16": s.base16,
    })
}

/// A theme's colors for its card: the scheme's name, and its background
/// then its accents as swatches.
fn theme_colors_view(c: &preset::ThemeColors) -> Value {
    let swatches: Vec<&String> = [0usize, 8, 9, 10, 11, 12, 13, 14]
        .into_iter()
        .filter_map(|n| c.scheme.base16.get(n))
        .collect();
    json!({ "name": c.scheme.name, "swatches": swatches })
}

fn id_of(payload: &Value) -> Result<&str> {
    payload.get("id").and_then(Value::as_str).ok_or_else(|| Error::other("no id given"))
}

fn path_of(payload: &Value) -> Result<PathBuf> {
    payload
        .get("path")
        .and_then(Value::as_str)
        .map(paths::expand)
        .ok_or_else(|| Error::other("no shader path given"))
}

/// The `path` a request names as a shader, or `None` for an empty one or
/// none at all: taking the shader away.
fn shader_ref_of(payload: &Value) -> Result<Option<ShaderRef>> {
    match payload.get("path") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(p)) if p.trim().is_empty() => Ok(None),
        Some(Value::String(p)) => Ok(Some(ShaderRef::new(p.trim()))),
        Some(_) => Err(Error::other("a shader path is text")),
    }
}

/// One parameter as the UI sees it.
///
/// `value` is what the user is editing — the staged value when there is one —
/// and `savedValue` is what the file still says, so a per-parameter revert can
/// show what it would go back to.
fn param_view(p: &Param, draft: Option<&ShaderDraft>) -> Value {
    let staged = draft.and_then(|d| d.param(&p.name));
    let mut view = serde_json::to_value(p).unwrap_or_else(|_| json!({}));
    if let Some(obj) = view.as_object_mut() {
        obj.insert("savedValue".into(), json!(p.value));
        obj.insert("staged".into(), json!(staged.is_some()));
        if let Some(value) = staged {
            obj.insert("value".into(), json!(value));
        }
    }
    view
}

fn slot_of(payload: &Value) -> Result<TagSlot> {
    let key =
        payload.get("slot").and_then(Value::as_str).ok_or_else(|| Error::other("no tag given"))?;
    // Accept either the serde name (`fullscreen_stack`) or the config key
    // (`shader_fullscreen_stack`).
    if let Ok(slot) = serde_json::from_value::<TagSlot>(Value::String(key.to_string())) {
        return Ok(slot);
    }
    TagSlot::parse_key(key)
        .map(|(s, _)| s)
        .ok_or_else(|| Error::other(format!("`{key}` is not a shader tag")))
}

fn from_field<T: serde::de::DeserializeOwned>(payload: &Value, field: &str) -> Result<T> {
    let v =
        payload.get(field).ok_or_else(|| Error::other(format!("no `{field}` in the request")))?;
    serde_json::from_value(v.clone()).map_err(Error::State)
}

pub(super) fn move_item<T>(items: &mut Vec<T>, idx: usize, delta: i64) {
    if items.is_empty() {
        return;
    }
    let target = (idx as i64 + delta).clamp(0, items.len() as i64 - 1) as usize;
    if target == idx {
        return;
    }
    let item = items.remove(idx);
    items.insert(target, item);
}

fn slugify(s: &str) -> String {
    let out: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    out.trim_matches('-').to_string()
}

/// The static tag table, as JSON for the UI.
pub fn tag_catalog() -> Value {
    Value::Array(
        TAGS.iter()
            .map(|(slot, info)| {
                json!({
                    "slot": slot,
                    "key": info.key,
                    "label": info.label,
                    "help": info.help,
                    "kind": match info.kind { TagKind::Path => "path", TagKind::Flag => "flag" },
                    "takesDuration": info.seconds.any(),
                    "seconds": info.seconds,
                    "supportsDefault": info.supports_default,
                    "defaultDocumented": info.default_documented,
                    "group": info.group,
                    "groupLabel": info.group.label(),
                })
            })
            .collect(),
    )
}

/// The uniform reference, as JSON for the UI.
pub fn uniform_catalog() -> Value {
    Value::Array(
        KNOWN_UNIFORMS
            .iter()
            .map(|(name, help)| {
                json!({
                    "name": name,
                    "help": help,
                    "motion": MOTION_UNIFORMS.contains(name),
                })
            })
            .collect(),
    )
}

/// The order tag groups appear in.
pub fn tag_groups() -> Value {
    let groups = [TagGroup::Persistent, TagGroup::State, TagGroup::Animation, TagGroup::Behavior];
    Value::Array(groups.iter().map(|g| json!({ "group": g, "label": g.label() })).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        paths::own_config_dir();
        let mut s = Session {
            // A scheme that needs no wallpaper: these must not read the
            // one on the desktop they run on.
            settings: Settings { colors: colors::ColorSettings::plain(), ..Settings::default() },
            config: Config::default(),
            saved: Config::default(),
            look: Look::default(),
            saved_look: Look::default(),
            config_curves: BTreeMap::new(),
            config_animations: Vec::new(),
            config_values: Vec::new(),
            config_devices: Vec::new(),
            config_buttons: Vec::new(),
            hyprpm_at_login: false,
            displays_staged: BTreeMap::new(),
            displays_trial: None,
            guard: None,
            guard_ids: 0,
            hand_rules: Vec::new(),
            config_files: Vec::new(),
            unfollowed: Vec::new(),
            removal: None,
            report: None,
            notices: Vec::new(),
            moves: Vec::new(),
            presets: preset::builtin()
                .into_iter()
                .map(|preset| preset::Entry { preset, path: None })
                .collect(),
            drafts: BTreeMap::new(),
            shaders: Vec::new(),
            theme: theme::gruvbox_dark(),
            themes: theme::builtin(),
            live: Live::default(),
            problems: Vec::new(),
            palettes: colors::named::builtins(),
            colors_built: None,
            colors_building: false,
            colors_applied: None,
            bar_busy: None,
            theme_wallpaper: None,
            before_theme: None,
            fsc_pending: serde_json::Map::new(),
            systemd_session: false,
            wall_scan: None,
            wall_busy: false,
            desk: Desk::default(),
            bar_blur_written: None,
        };
        // Not the default, ~/.config/hypr/hyprland.lua: whatever is written
        // beside the config would land in the real folder. Applying a scheme
        // did, and overwrote the real colors and title bar files.
        s.settings.config_path = paths::app_config_dir()
            .join("hypr")
            .join("hyprland.lua")
            .to_string_lossy()
            .into_owned();
        s.refresh_desk();
        s
    }

    #[test]
    fn bar_choices_merge_and_unknown_ones_are_refused() {
        let mut s = session();
        s.command("bar.set", &json!({ "position": "bottom", "height": 30 })).unwrap();
        assert_eq!(s.settings.bar.position, "bottom");
        assert_eq!(s.settings.bar.height, 30);
        assert_eq!(s.settings.bar.font_size, 11, "the others are kept");
        assert!(s.command("bar.set", &json!({ "colour": "red" })).is_err());
        s.command("bar.set", &json!({ "height": 1 })).unwrap();
        assert_eq!(s.settings.bar.height, 20, "clamped");
        assert_eq!(s.state()["bar"]["settings"]["position"], "bottom");

        s.command("bar.set", &json!({ "terminal": "foot -e", "power_reboot": "my-reboot" }))
            .unwrap();
        assert_eq!(s.settings.bar.terminal, "foot -e");
        let bar = &s.state()["bar"];
        assert!(bar["keys"]["launcher"]["command"]
            .as_str()
            .unwrap()
            .ends_with("call launcher toggle"));
        assert!(bar["keys"]["power"]["lines"].is_array());
        assert_eq!(bar["power"]["shutdown"], "systemctl poweroff", "what an empty field runs");
        assert!(s.command("bar.keys", &json!({ "kind": "neither" })).is_err());
    }

    #[test]
    fn adding_a_rule_names_it_after_the_class() {
        let mut s = session();
        s.command("rule.add", &json!({ "class": "google-chrome" })).unwrap();
        assert_eq!(s.config.rules.len(), 1);
        assert_eq!(s.config.rules[0].name, "google-chrome-shade");
        assert!(s.dirty());
    }

    #[test]
    fn setting_and_clearing_a_tag() {
        let mut s = session();
        s.command("rule.add", &json!({})).unwrap();
        let id = s.config.rules[0].id.clone();

        s.command(
            "rule.setTag",
            &json!({ "id": id, "slot": "shader_open", "path": "/p/x.glsl", "duration": 0.6 }),
        )
        .unwrap();
        let tag = &s.config.rules[0].tags[0];
        assert_eq!(tag.slot, TagSlot::Open);
        match &tag.value {
            TagValue::Path(r) => assert_eq!(r.duration, Some(0.6)),
            _ => panic!("expected a path"),
        }

        s.command("rule.clearTag", &json!({ "id": id, "slot": "shader_open" })).unwrap();
        assert!(s.config.rules[0].tags.is_empty());
    }

    #[test]
    fn a_duration_on_a_slot_that_ignores_it_is_dropped() {
        let mut s = session();
        s.command("rule.add", &json!({})).unwrap();
        let id = s.config.rules[0].id.clone();
        s.command(
            "rule.setTag",
            &json!({ "id": id, "slot": "shader_active", "path": "/p/x.glsl", "duration": 2.0 }),
        )
        .unwrap();
        match &s.config.rules[0].tags[0].value {
            TagValue::Path(r) => assert_eq!(r.duration, None),
            _ => panic!("expected a path"),
        }
    }

    #[test]
    fn seconds_on_a_motion_slot_are_its_settle_tail_and_kept() {
        let mut s = session();
        s.command("rule.add", &json!({})).unwrap();
        let id = s.config.rules[0].id.clone();
        s.command(
            "rule.setTag",
            &json!({ "id": id, "slot": "shader_move", "path": "/p/x.glsl", "duration": 0.4 }),
        )
        .unwrap();
        match &s.config.rules[0].tags[0].value {
            TagValue::Path(r) => assert_eq!(r.duration, Some(0.4)),
            _ => panic!("expected a path"),
        }
    }

    #[test]
    fn an_empty_path_clears_the_slot() {
        let mut s = session();
        s.command("rule.add", &json!({})).unwrap();
        let id = s.config.rules[0].id.clone();
        s.command("rule.setTag", &json!({ "id": id, "slot": "shader", "path": "/p/x.glsl" }))
            .unwrap();
        s.command("rule.setTag", &json!({ "id": id, "slot": "shader", "path": "  " })).unwrap();
        assert!(s.config.rules[0].tags.is_empty());
    }

    #[test]
    fn ids_stay_unique_across_kinds() {
        let mut s = session();
        s.command("rule.add", &json!({})).unwrap();
        s.command("rule.add", &json!({})).unwrap();
        s.command("rule.duplicate", &json!({ "id": "rule1" })).unwrap();
        let ids: Vec<&str> = s.config.rules.iter().map(|r| r.id.as_str()).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(ids.len(), sorted.len());
    }

    #[test]
    fn border_shaders_are_edited_and_reach_the_state() {
        let mut s = session();
        s.command("border.setFocused", &json!({ "path": "/s/vine.glsl" })).unwrap();
        s.command("border.setFocused", &json!({ "path": "/s/in.glsl", "inside": true })).unwrap();
        s.command("border.addApp", &json!({ "class": " kitty " })).unwrap();
        assert!(s.command("border.addApp", &json!({ "class": "kitty" })).is_err());
        assert!(s.command("border.addApp", &json!({ "class": "  " })).is_err());
        let mut app = s.config.borders.apps[0].clone();
        assert_eq!(app.class, "kitty");
        app.shader = Some(ShaderRef::new("/s/vine.glsl"));
        s.command("border.updateApp", &json!({ "app": app })).unwrap();
        assert!(s.dirty());

        let v = s.state();
        assert_eq!(v["borders"]["focused"]["path"], "/s/vine.glsl");
        assert_eq!(v["borders"]["focused_inside"]["path"], "/s/in.glsl");
        assert_eq!(v["borders"]["apps"][0]["shader"]["path"], "/s/vine.glsl");
        assert_eq!(s.config.borders.actions().len(), 3);

        s.command("border.setFocused", &json!({ "path": "" })).unwrap();
        assert!(s.config.borders.focused.is_none());
        s.command("border.removeApp", &json!({ "id": app.id })).unwrap();
        assert!(s.command("border.removeApp", &json!({ "id": app.id })).is_err());
        assert_eq!(s.config.borders.actions().len(), 1);
    }

    #[test]
    fn duplicate_layer_namespaces_are_refused() {
        let mut s = session();
        s.command("layer.add", &json!({ "namespace": "rofi" })).unwrap();
        assert!(s.command("layer.add", &json!({ "namespace": "rofi" })).is_err());
    }

    #[test]
    fn moving_a_rule_clamps_at_the_ends() {
        let mut s = session();
        for _ in 0..3 {
            s.command("rule.add", &json!({})).unwrap();
        }
        let first = s.config.rules[0].id.clone();
        s.command("rule.move", &json!({ "id": first, "delta": -5 })).unwrap();
        assert_eq!(s.config.rules[0].id, first);
        s.command("rule.move", &json!({ "id": first, "delta": 99 })).unwrap();
        assert_eq!(s.config.rules[2].id, first);
    }

    #[test]
    fn rescanning_replaces_its_own_problem_rather_than_stacking_them() {
        let mut s = session();
        s.problems
            .push(Problem { source: Source::Settings, text: "settings.toml is unreadable".into() });
        s.config.shader_dir = "/nonexistent/hws/shaders".into();

        for _ in 0..3 {
            s.rescan_shaders();
        }

        let shader_problems = s.problems.iter().filter(|p| p.source == Source::Shaders).count();
        assert_eq!(shader_problems, 1, "{:?}", s.messages());
        // And the unrelated one is still there.
        assert!(s.messages().iter().any(|m| m.contains("settings.toml")));
    }

    #[test]
    fn a_shader_directory_that_starts_working_clears_its_problem() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = session();
        s.config.shader_dir = "/nonexistent/hws/shaders".into();
        s.rescan_shaders();
        assert_eq!(s.problems.iter().filter(|p| p.source == Source::Shaders).count(), 1);

        s.config.shader_dir = dir.path().to_string_lossy().into_owned();
        s.rescan_shaders();
        assert!(s.messages().is_empty(), "{:?}", s.messages());
    }

    #[test]
    fn an_unknown_command_is_an_error_not_a_panic() {
        let mut s = session();
        assert!(s.command("nope.nope", &json!({})).is_err());
    }

    #[test]
    fn an_unknown_tag_slot_is_rejected() {
        let mut s = session();
        s.command("rule.add", &json!({})).unwrap();
        let id = s.config.rules[0].id.clone();
        assert!(s
            .command("rule.setTag", &json!({ "id": id, "slot": "shader_sparkle", "path": "/x" }))
            .is_err());
    }

    #[test]
    fn state_is_valid_json_with_the_keys_the_ui_expects() {
        let s = session();
        let v = s.state();
        for key in [
            "rules",
            "layers",
            "binds",
            "startup",
            "borders",
            "shaders",
            "theme",
            "themes",
            "settings",
            "tagCatalog",
            "uniformCatalog",
            "live",
            "dirty",
        ] {
            assert!(v.get(key).is_some(), "missing {key}");
        }
        assert_eq!(v["tagCatalog"].as_array().unwrap().len(), 20);
    }

    #[test]
    fn save_writes_a_block_and_reading_it_back_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("hyprland.lua");
        std::fs::write(&cfg_path, "-- my config\nhl.bind(\"SUPER + Q\", function() end)\n")
            .unwrap();

        let mut s = session();
        s.settings.config_path = cfg_path.to_string_lossy().into_owned();
        s.settings.backups_to_keep = 0;
        s.command("rule.add", &json!({ "class": "kitty" })).unwrap();
        let id = s.config.rules[0].id.clone();
        s.command(
            "rule.setTag",
            &json!({ "id": id, "slot": "shader_inactive", "path": "/p/crt.glsl" }),
        )
        .unwrap();

        s.save().unwrap();
        assert!(!s.dirty());

        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(written.starts_with("-- my config\n"));
        assert!(written.contains("hl.bind(\"SUPER + Q\""));
        assert!(written.contains("+shader_inactive:"));

        let back = read_config(&cfg_path).unwrap();
        assert_eq!(back.rules.len(), 1);
        assert_eq!(back.rules[0].match_.class.as_deref(), Some("kitty"));
        assert_eq!(back.rules[0].tags[0].slot, TagSlot::Inactive);
    }

    #[test]
    fn look_settings_get_their_own_block_and_leave_out_an_empty_shade_block() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("hyprland.lua");
        std::fs::write(&cfg_path, "hl.config({ decoration = { rounding = 6 } })\n").unwrap();

        let mut s = session();
        s.settings.config_path = cfg_path.to_string_lossy().into_owned();
        s.settings.backups_to_keep = 0;
        s.command("look.set", &json!({ "key": "decoration.rounding", "value": 12 })).unwrap();
        assert!(s.dirty());
        s.save().unwrap();
        assert!(!s.dirty());

        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(written.starts_with("hl.config({ decoration = { rounding = 6 } })\n"));
        assert!(written.contains(look::MARKERS.begin));
        assert!(written.contains("        rounding = 12,\n"));
        assert!(!written.contains(block::BEGIN), "an empty shade block was written");
        assert_eq!(read_look(&cfg_path).unwrap(), s.look);

        // The first block comes with floating windows at a usable size.
        assert_eq!(s.look.values.get(crate::floats::KEY), Some(&LookValue::Bool(true)));

        // Resetting the last override and saving takes the block out again.
        s.command("look.reset", &json!({ "key": crate::floats::KEY })).unwrap();
        s.save().unwrap();
        assert!(!s.look.values.contains_key(crate::floats::KEY), "reset, it stays off");
        s.command("look.reset", &json!({ "key": "decoration.rounding" })).unwrap();
        assert!(s.dirty());
        s.save().unwrap();
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert_eq!(written, "hl.config({ decoration = { rounding = 6 } })\n");

        // And a new block does not turn on again what was turned off.
        s.command("look.set", &json!({ "key": "decoration.rounding", "value": 3 })).unwrap();
        let msg = s.save().unwrap();
        assert!(!s.look.values.contains_key(crate::floats::KEY));
        assert!(!msg.contains("usable size"), "{msg}");
    }

    #[test]
    fn title_bars_in_the_app_style_live_in_a_file_the_block_loads() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("hyprland.lua");
        let mine = "hl.config({ general = { gaps_in = 4 } })\n\
                    hl.plugin.hyprbars.add_button({ bg_color = \"rgb(ff4040)\", fg_color = \"rgb(ffffff)\", size = 10, icon = \"X\", action = \"true\" })\n";
        std::fs::write(&cfg_path, mine).unwrap();
        let style_path = dir.path().join(titlebars::STYLE_FILE);
        let mut s = session();
        s.settings.config_path = cfg_path.to_string_lossy().into_owned();
        s.settings.backups_to_keep = 0;
        s.settings.style = "neubrutalism".into();
        s.config_buttons = read_config_buttons(&cfg_path);

        s.command("bars.follow", &json!({ "on": true })).unwrap();
        s.command("bars.floatingOnly", &json!({ "on": true })).unwrap();
        let view = s.state()["titlebars"].clone();
        assert_eq!(view["follow"], true);
        assert_eq!(view["followSaved"], false);
        assert_eq!(view["style"], "neubrutalism");
        // The preview has the style's bar and buttons, not their own.
        let preview = s.titlebars_preview_lua();
        assert!(preview.contains("bar_text_weight = \"bold\""), "{preview}");
        assert_eq!(preview.matches("add_button(").count(), 3, "{preview}");
        assert!(!preview.contains("rgba(ff4040ff)"), "{preview}");

        s.save().unwrap();
        let style = std::fs::read_to_string(&style_path).unwrap();
        assert!(style.contains("hyprcustard_titlebars = true"), "{style}");
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        let block = &written[written.find(look::MARKERS.begin).unwrap()..];
        assert!(block.contains(&format!("pcall(dofile, \"{}\")", style_path.display())), "{block}");
        // Floating windows only is the plugin's default: nothing to write.
        assert!(!block.contains("floating_only"), "{block}");
        assert_eq!(s.state()["titlebars"]["floatingOnly"], true);
        // The style brings its buttons, so their own one is commented out.
        assert!(titlebars::hand_buttons(&written).is_empty(), "{written}");
        assert_eq!(s.state()["titlebars"]["followSaved"], true);

        // Bars on tiled windows too: written as the plugin's option.
        s.command("bars.floatingOnly", &json!({ "on": false })).unwrap();
        assert_eq!(s.state()["titlebars"]["floatingOnly"], false);
        assert_eq!(s.state()["titlebars"]["floatingOnlySaved"], true);
        s.save().unwrap();
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(written.contains("floating_only = false"), "{written}");

        // A new style reaches the file.
        s.settings.style = "acrylic".into();
        s.restyle_titlebars();
        assert!(std::fs::read_to_string(&style_path).unwrap().contains("bar_blur = true"));

        // Buttons set on the page leave the style's out. They start as the
        // style's.
        s.command("bars.startButtons", &json!({ "fromStyle": true })).unwrap();
        assert_eq!(
            s.look.bar_buttons,
            Some(titlebars::styled(&s.app_look(), titlebars::Marks::install().as_ref()).1)
        );
        s.save().unwrap();
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(
            written.contains("hyprcustard_titlebar_buttons = false\npcall(dofile"),
            "{written}"
        );

        // Stopping takes the line out and the file away.
        s.command("bars.follow", &json!({ "on": false })).unwrap();
        s.save().unwrap();
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(!written.contains(titlebars::STYLE_FILE), "{written}");
        assert!(!style_path.exists());
    }

    #[test]
    fn title_bars_are_saved_behind_the_plugin_check_and_take_over_their_buttons() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("hyprland.lua");
        let mine = "hl.config({ general = { gaps_in = 4 } })\n\
                    hl.plugin.hyprbars.add_button({ bg_color = \"rgb(ff4040)\", fg_color = \"rgb(ffffff)\", size = 10, icon = \"X\", action = \"true\" })\n";
        std::fs::write(&cfg_path, mine).unwrap();
        let mut s = session();
        s.settings.config_path = cfg_path.to_string_lossy().into_owned();
        s.settings.backups_to_keep = 0;
        s.config_buttons = read_config_buttons(&cfg_path);
        assert_eq!(s.config_buttons.len(), 1);

        // Their button, brought here and edited.
        s.command("bars.takeTheirs", &json!({})).unwrap();
        s.command("bars.addButton", &json!({})).unwrap();
        let b = s.state()["titlebars"]["buttons"][1].clone();
        let mut edited = b.clone();
        edited["icon"] = json!("+");
        edited["action"] = json!(titlebars::ACTIONS[1].2);
        s.command("bars.setButton", &json!({ "index": 1, "button": edited })).unwrap();
        s.command("bars.moveButton", &json!({ "index": 1, "delta": -1 })).unwrap();
        let view = s.state()["titlebars"].clone();
        assert_eq!(view["buttons"][0]["actionName"], "maximize");
        assert_eq!(view["buttons"][1]["icon"], "X");
        assert_eq!(view["buttonsChanged"], true);

        s.command("look.set", &json!({ "key": "plugin.custardbars.bar_height", "value": 24 }))
            .unwrap();
        let msg = s.save().unwrap();
        assert!(msg.contains("one of your own title bar button"), "{msg}");

        let written = std::fs::read_to_string(&cfg_path).unwrap();
        // Theirs is commented out; the block has both, behind the check.
        assert!(
            written.contains("-- hl.plugin.hyprbars.add_button({ bg_color = \"rgb(ff4040)\""),
            "{written}"
        );
        let block = &written[written.find(look::MARKERS.begin).unwrap()..];
        assert_eq!(
            block.matches("if hl.plugin and hl.plugin.custardbars then").count(),
            2,
            "{block}"
        );
        assert_eq!(block.matches("hl.plugin.custardbars.add_button(").count(), 2, "{block}");
        assert!(block.contains("bar_height = 24"), "{block}");
        assert!(titlebars::hand_buttons(&written).is_empty());
        assert_eq!(read_look(&cfg_path).unwrap(), s.look);

        // The preview draws what was saved.
        let preview = s.titlebars_preview_lua();
        assert!(preview.contains("bar_height = 24"), "{preview}");
        assert_eq!(preview.matches("add_button(").count(), 2);

        // Clearing the Look page's settings leaves the title bars alone.
        s.command("look.set", &json!({ "key": "decoration.rounding", "value": 3 })).unwrap();
        s.command("look.resetAll", &json!({ "pages": ["look", "behavior"] })).unwrap();
        assert!(s.look.values.contains_key("plugin.custardbars.bar_height"));
        assert!(!s.look.values.contains_key("decoration.rounding"));

        // Loading plugins at login, when nothing else does.
        assert_eq!(s.state()["titlebars"]["hyprpmAtLogin"], false);
        s.command("bars.loadAtLogin", &json!({ "on": true })).unwrap();
        s.save().unwrap();
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(written.contains("    hl.exec_cmd(\"hyprpm reload\")\nend)"), "{written}");
        assert_eq!(s.state()["titlebars"]["hyprpmAtLogin"], true);
        s.command("bars.loadAtLogin", &json!({ "on": false })).unwrap();

        // Once something else runs it, the look block's copy goes.
        s.command("bars.loadAtLogin", &json!({ "on": true })).unwrap();
        s.save().unwrap();
        let mut text = std::fs::read_to_string(&cfg_path).unwrap();
        text.push_str(
            "\nhl.on(\"hyprland.start\", function() hl.exec_cmd(\"hyprpm reload\") end)\n",
        );
        std::fs::write(&cfg_path, &text).unwrap();
        s.reload_from_disk().unwrap();
        s.command("look.set", &json!({ "key": "plugin.custardbars.bar_height", "value": 20 }))
            .unwrap();
        let msg = s.save().unwrap();
        assert!(msg.contains("Took hyprpm reload out"), "{msg}");
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert_eq!(written.matches("hyprpm reload").count(), 1, "{written}");
        assert!(!s.state()["titlebars"]["loadAtLogin"].as_bool().unwrap());

        // Leaving the buttons and the bar settings: the block goes.
        s.command("bars.leaveButtons", &json!({})).unwrap();
        s.command("look.resetAll", &json!({ "pages": ["titlebars"] })).unwrap();
        s.save().unwrap();
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(!written.contains(look::MARKERS.begin), "{written}");
    }

    #[test]
    fn a_look_save_leaves_an_unchanged_shade_block_byte_for_byte() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("hyprland.lua");
        let mut s = session();
        s.settings.config_path = cfg_path.to_string_lossy().into_owned();
        s.settings.backups_to_keep = 0;
        // A block an older emitter wrote, which this one would word differently.
        let old =
            block::splice("-- mine\n", "-- old body\nhl.exec_cmd(\"hyprpm reload\")\n").unwrap();
        std::fs::write(&cfg_path, &old).unwrap();

        s.command("look.set", &json!({ "key": "decoration.rounding", "value": 12 })).unwrap();
        s.save().unwrap();
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(written.starts_with(&old), "the shade block was touched:\n{written}");
        assert!(written.contains("rounding = 12"));

        // Changing the shade config does rewrite it.
        s.command("rule.add", &json!({ "class": "kitty" })).unwrap();
        s.save().unwrap();
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(!written.contains("-- old body"));
        assert!(written.contains("rounding = 12"));
    }

    pub(super) fn rule_session(config: &str) -> (tempfile::TempDir, PathBuf, Session) {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("hyprland.lua");
        std::fs::write(&cfg_path, config).unwrap();
        let mut s = session();
        s.settings.config_path = cfg_path.to_string_lossy().into_owned();
        s.settings.backups_to_keep = 0;
        s.hand_rules = read_hand_rules(&cfg_path);
        s.config_animations = read_config_animations(&cfg_path);
        s.config_values = read_config_values(&cfg_path);
        s.config_buttons = read_config_buttons(&cfg_path);
        (dir, cfg_path, s)
    }

    /// The Icons page is built when it is first opened, and a saved theme
    /// sets the cursor without it: what the theme is made of is still read.
    #[test]
    fn a_cursor_set_before_the_icons_page_was_opened_gets_all_its_lines() {
        let (_dir, cfg, mut s) = rule_session("");
        let theme = crate::icons::Places::session().user_themes.join("never-scanned-cursor");
        std::fs::create_dir_all(&theme).unwrap();
        std::fs::write(theme.join("manifest.hl"), "name = never-scanned-cursor\n").unwrap();
        assert!(s.desk.icon_scan.is_none());
        s.command("icons.setCursor", &json!({ "theme": "never-scanned-cursor", "size": 24 }))
            .unwrap();
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(
            text.contains("hl.env(\"HYPRCURSOR_THEME\", \"never-scanned-cursor\", true)"),
            "{text}"
        );
        std::fs::remove_dir_all(&theme).unwrap();
    }

    /// A command that only holds an edit skips the look at the desktop, so
    /// there must be nothing for that look to find after it.
    #[test]
    fn an_edit_held_until_save_leaves_the_desktop_facts_true() {
        let mine = "hl.exec_cmd(\"waybar\")\nhl.config({ general = { gaps_in = 4 } })\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        s.refresh_desk();
        for (name, payload) in [
            ("look.set", json!({ "key": "general.gaps_in", "value": 9 })),
            ("look.keepMine", json!({ "key": "general.gaps_in" })),
            ("look.reset", json!({ "key": "general.gaps_in" })),
            ("curve.set", json!({ "name": "soft", "points": [0, 0, 1, 1] })),
            ("curve.remove", json!({ "name": "soft" })),
            ("motion.resetAll", json!({})),
            ("rule.add", json!({ "class": "kitty" })),
            (
                "rule.addLook",
                json!({ "kind": "layer", "matches": { "namespace": "waybar" }, "effects": { "blur": true } }),
            ),
            ("layer.add", json!({ "namespace": "waybar" })),
            ("look.resetAll", json!({})),
        ] {
            assert!(only_stages(name), "{name}");
            s.command(name, &payload).unwrap_or_else(|e| panic!("{name}: {e}"));
            let kept = format!("{:?}", s.desk);
            s.refresh_desk();
            assert_eq!(kept, format!("{:?}", s.desk), "{name} changed what the desktop shows");
        }
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), mine);
        for name in ["config.save", "settings.update", "bar.set", "colors.apply", "shader.save"] {
            assert!(!only_stages(name), "{name} reaches the disk");
        }
    }

    /// Under uwsm the Overview lists the login lines outside a unit of
    /// their own, and gives units to those that start one program, in the
    /// files the config loads too, leaving the rest as they were.
    #[test]
    fn the_overview_gives_login_lines_units_under_uwsm() {
        let mine = "require(\"autostart\")\n\
                    local terminal = \"kitty\"\n\
                    hl.on(\"hyprland.start\", function()\n    \
                    hl.exec_cmd(\"sleep 2; \" .. terminal)\n    \
                    hl.exec_cmd(\"systemctl --user start hyprpolkitagent\")\n    \
                    hl.exec_cmd(terminal) -- mine\n\
                    end)\n\
                    hl.bind(\"SUPER + Return\", hl.dsp.exec_cmd(terminal))\n";
        let (dir, cfg, mut s) = rule_session(mine);
        let other = dir.path().join("autostart.lua");
        std::fs::write(&other, "hl.exec_cmd(\"wl-clip-persist --clipboard regular\")\n").unwrap();
        let part = |s: &Session| {
            s.state()["desktop"]["groups"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|g| g["parts"].as_array().unwrap().clone())
                .find(|p| p["id"] == "uwsm")
                .unwrap()
        };
        // Without uwsm: nothing to do.
        s.desk.desktop_scan = Some(crate::desktop::Scan::default());
        s.refresh_desk();
        assert_eq!(part(&s)["status"], "not used");
        assert!(part(&s)["button"].is_null());

        s.desk.desktop_scan = Some(crate::desktop::Scan { uwsm: true, ..Default::default() });
        s.refresh_desk();
        let p = part(&s);
        assert_eq!(p["by"], "uwsm");
        assert_eq!(p["status"], "3 lines to change");
        let lines: Vec<u64> =
            p["lines"].as_array().unwrap().iter().map(|l| l["number"].as_u64().unwrap()).collect();
        // The two it can change, then the one to split by hand.
        assert_eq!(lines, [6, 1, 4]);
        assert_eq!(p["button"]["run"], "desktop.units");

        let msg = s.command("desktop.units", &json!({})).unwrap().unwrap();
        assert!(msg.starts_with("2 lines now start"), "{msg}");
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert_eq!(
            text,
            mine.replace(
                "exec_cmd(terminal) -- mine",
                "exec_cmd(\"uwsm app -- \" .. terminal) -- mine"
            )
        );
        assert_eq!(
            std::fs::read_to_string(&other).unwrap(),
            "hl.exec_cmd(\"uwsm app -- wl-clip-persist --clipboard regular\")\n"
        );
        s.refresh_desk();
        let p = part(&s);
        assert_eq!(p["status"], "1 line to change");
        assert!(p["button"].is_null());
        let msg = s.command("desktop.units", &json!({})).unwrap().unwrap();
        assert!(msg.starts_with("No line"), "{msg}");
    }

    #[test]
    fn the_overview_adds_a_start_and_takes_it_out() {
        let mine = "hl.exec_cmd(\"waybar\")\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        s.refresh_desk();
        let part = |s: &Session, id: &str| {
            s.state()["desktop"]["groups"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|g| g["parts"].as_array().unwrap().clone())
                .find(|p| p["id"] == id)
                .unwrap()
        };
        // Not looked at yet: nothing offered, so nothing to add.
        assert_eq!(part(&s, "idle")["tone"], "off");
        assert!(s.command("desktop.start", &json!({ "id": "idle" })).is_err());

        s.desk.desktop_scan = Some(crate::desktop::Scan {
            installed: ["hypridle".to_string()].into(),
            idle_config: true,
            ..Default::default()
        });
        s.refresh_desk();
        assert_eq!(part(&s, "idle")["offer"]["addable"], true);
        assert_eq!(part(&s, "bar")["by"], "waybar");
        let msg = s.command("desktop.start", &json!({ "id": "idle" })).unwrap().unwrap();
        assert!(msg.contains("hypridle starts at your next login"), "{msg}");
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(
            text.starts_with(mine) && text.contains("hl.exec_cmd(app(\"hypridle\")) -- idle"),
            "{text}"
        );
        assert_eq!(part(&s, "idle")["added"], true);

        // Taking the app out takes it out too, and so does its own button.
        let out = crate::uninstall::hyprland_file(&text, "").unwrap();
        assert_eq!(out.text, mine);
        assert!(out.what.iter().any(|w| w.contains("Overview page")), "{:?}", out.what);
        s.command("desktop.start", &json!({ "id": "idle", "on": false })).unwrap();
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), mine);
        assert_eq!(part(&s, "idle")["added"], false);

        for bad in ["bar", "nonsense", ""] {
            assert!(s.command("desktop.start", &json!({ "id": bad })).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_keyboard_card_sets_its_three_settings_together() {
        let (_dir, cfg, mut s) = rule_session(
            "hl.config({ input = { kb_layout = \"us\", kb_options = \"caps:escape\" } })\n",
        );
        let k = &s.state()["input"]["keyboard"];
        assert_eq!(k["layouts"], json!([{ "layout": "us", "variant": "" }]));
        assert_eq!(k["caps"], "caps:escape");
        assert_eq!(s.state()["input"]["keyboardSetHere"], false);

        // A second layout with a key to switch: the layout changes, the
        // options do too; nothing else is taken.
        s.command(
            "input.setKeyboard",
            &json!({ "layouts": [{ "layout": "us" }, { "layout": "de", "variant": "nodeadkeys" }],
                     "switch": "grp:alt_shift_toggle", "caps": "caps:escape" }),
        )
        .unwrap();
        assert_eq!(s.look.values["input.kb_layout"], LookValue::Text("us,de".into()));
        assert_eq!(s.look.values["input.kb_variant"], LookValue::Text(",nodeadkeys".into()));
        assert_eq!(
            s.look.values["input.kb_options"],
            // Their caps:escape where it was, the new switch after it.
            LookValue::Text("caps:escape,grp:alt_shift_toggle".into())
        );
        s.save().unwrap();
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.contains("kb_layout = \"us,de\""), "{text}");

        // A layout the system does not have is refused, if it has a list.
        if !crate::xkb::catalog().layouts.is_empty() {
            assert!(s
                .command("input.setKeyboard", &json!({ "layouts": [{ "layout": "zz" }] }))
                .is_err());
        }
        assert!(s.command("input.setKeyboard", &json!({ "layouts": [] })).is_err());
        s.command("input.resetKeyboard", &json!({})).unwrap();
        assert!(!s.look.values.contains_key("input.kb_layout"));
    }

    #[test]
    fn a_split_config_has_its_taken_lines_commented_out_where_they_are() {
        let (dir, cfg, mut s) = rule_session("require(\"configs\")\nrequire(\"themes.\" .. T)\n");
        let root = dir.path();
        std::fs::create_dir_all(root.join("configs")).unwrap();
        std::fs::write(root.join("configs/init.lua"), "require(\"configs.look\")\n").unwrap();
        let look = "hl.config({\n    general = {\n        gaps_in = 3,\n        gaps_out = 8,\n    },\n})\n\
                    hl.animation({ leaf = \"windows\", enabled = true, speed = 3 })\n";
        std::fs::write(root.join("configs/look.lua"), look).unwrap();
        s.read_theirs();
        // What the app sees: their files, and the line it could not follow.
        assert_eq!(s.config_files, ["configs/init.lua", "configs/look.lua"]);
        assert_eq!(s.unfollowed.len(), 1);
        let gaps = s.config_values.iter().find(|v| v.key == "general.gaps_in").unwrap();
        assert_eq!((gaps.file.as_str(), gaps.line), ("configs/look.lua", 3));
        assert_eq!(s.config_animations[0].file, "configs/look.lua");

        s.look.values.insert("general.gaps_in".into(), LookValue::Int(6));
        s.look.animations.insert(
            "windows".into(),
            motion::AnimSetting {
                enabled: true,
                speed: 5.0,
                bezier: "default".into(),
                style: String::new(),
            },
        );
        let msg = s.save().unwrap();
        assert!(msg.contains("commented lines out of configs/look.lua"), "{msg}");
        let theirs = std::fs::read_to_string(root.join("configs/look.lua")).unwrap();
        // Taken: gaps_in and the animation. Kept: gaps_out.
        assert!(!s.config_values.iter().any(|v| v.key == "general.gaps_in"), "{theirs}");
        assert!(s.config_values.iter().any(|v| v.key == "general.gaps_out"), "{theirs}");
        assert!(s.config_animations.is_empty(), "{theirs}");
        // The app's block went into hyprland.lua only.
        let main = std::fs::read_to_string(&cfg).unwrap();
        assert!(main.contains("gaps_in = 6"), "{main}");
        assert!(!theirs.contains("hyprcustard"), "{theirs}");
        assert!(theirs.contains("gaps_out = 8"), "{theirs}");
    }

    /// A file the config loads that cannot be written stops everything
    /// that would take a line out of it, before anything is written.
    #[test]
    fn a_read_only_file_it_loads_stops_a_change_before_any_of_it() {
        use std::os::unix::fs::PermissionsExt;
        let main = "require(\"configs\")\n";
        let (dir, cfg, mut s) = rule_session(main);
        let part = dir.path().join("configs.lua");
        let theirs = "hl.config({\n    general = {\n        gaps_in = 3,\n    },\n})\n\
                      hl.env(\"XCURSOR_THEME\", \"Old\")\n";
        std::fs::write(&part, theirs).unwrap();
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o444)).unwrap();
        s.read_theirs();
        s.refresh_desk();

        s.look.values.insert("general.gaps_in".into(), LookValue::Int(6));
        let e = s.save().unwrap_err().to_string();
        assert!(e.contains("configs.lua is read-only"), "{e}");
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), main);
        assert!(s.dirty(), "still to be saved");
        let e = s
            .command("icons.takeOver", &json!({ "theme": "phinger-cursors-dark", "size": 32 }))
            .unwrap_err()
            .to_string();
        assert!(e.contains("read-only"), "{e}");
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), main);
        assert_eq!(std::fs::read_to_string(&part).unwrap(), theirs);

        // What takes nothing out of it is still saved.
        s.look.values.clear();
        s.look.values.insert("general.gaps_out".into(), LookValue::Int(6));
        s.save().unwrap();
        assert!(std::fs::read_to_string(&cfg).unwrap().contains("gaps_out = 6"));
    }

    #[test]
    fn removing_the_bar_gives_keys_back_in_every_file() {
        let (dir, cfg, mut s) = rule_session("require(\"keys\")\n");
        let part = dir.path().join("keys.lua");
        let keys = "hl.bind(\"SUPER + R\", hl.dsp.exec_cmd(\"rofi -show drun\"))\n";
        std::fs::write(&part, keys).unwrap();
        let taken = crate::bar_keys::hand_over_files(
            &[("", "require(\"keys\")\n"), ("keys.lua", keys)],
            crate::bar_keys::Kind::Launcher,
            Path::new("/usr/bin/qs"),
            Path::new("/h/.config"),
        )
        .unwrap();
        assert_ne!(taken[1], keys);
        std::fs::write(&part, &taken[1]).unwrap();
        s.command("bar.remove", &json!({})).unwrap();
        assert_eq!(std::fs::read_to_string(&part).unwrap(), keys);
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "require(\"keys\")\n");
    }

    #[test]
    fn discarding_a_block_moved_over_from_hyprbars_keeps_it_moved() {
        let (_dir, cfg, mut s) = rule_session("");
        let mut old = Look::default();
        old.values.insert("plugin.custardbars.bar_height".into(), LookValue::Int(24));
        old.version = 0;
        old.migrated = true;
        s.saved_look = old;
        s.command("look.discard", &json!({})).unwrap();
        assert_eq!(s.look.version, look::LOOK_VERSION);
        assert!(s.dirty(), "Save still writes it anew");
        // Saved as it is now, it is not moved over a second time.
        s.save().unwrap();
        let written = read_look(&cfg).unwrap();
        assert!(!written.migrated, "{written:?}");
        assert_eq!(written.values, s.look.values);
        assert!(!s.dirty());
    }

    #[test]
    fn start_and_cursor_lines_are_handed_over_in_the_files_they_are_in() {
        let (dir, cfg, mut s) =
            rule_session("require(\"configs.exec\")\nrequire(\"configs.env\")\n");
        let root = dir.path();
        std::fs::create_dir_all(root.join("configs")).unwrap();
        let exec = "hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"dunst\")\nend)\n";
        let env = "hl.env(\"XCURSOR_THEME\", \"Old\")\n";
        std::fs::write(root.join("configs/exec.lua"), exec).unwrap();
        std::fs::write(root.join("configs/env.lua"), env).unwrap();
        s.refresh_desk();
        let lines = &s.state()["bar"]["notify"]["lines"];
        assert_eq!(lines[0]["file"], "configs/exec.lua", "{lines}");
        assert_eq!(s.state()["icons"]["cursorLines"][0]["file"], "configs/env.lua");

        // The notification daemon: commented out where it is.
        let msg = s.command("bar.notifyHandOver", &json!({})).unwrap().unwrap();
        assert!(msg.starts_with("Its start line in your config is commented out"), "{msg}");
        let now = std::fs::read_to_string(root.join("configs/exec.lua")).unwrap();
        assert!(!crate::notify::moved_lines(&now).is_empty(), "{now}");
        s.command("bar.notifyGiveBack", &json!({})).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("configs/exec.lua")).unwrap(), exec);

        // The cursor: said with its file, then taken over there.
        let msg = s
            .command("icons.setCursor", &json!({ "theme": "phinger-cursors-dark", "size": 32 }))
            .unwrap()
            .unwrap();
        assert!(msg.contains("(line 1 of configs/env.lua)"), "{msg}");
        let msg = s
            .command("icons.takeOver", &json!({ "theme": "phinger-cursors-dark", "size": 32 }))
            .unwrap()
            .unwrap();
        assert!(msg.starts_with("1 line of yours"), "{msg}");
        let now = std::fs::read_to_string(root.join("configs/env.lua")).unwrap();
        assert_ne!(now, env);
        // The app's block is in hyprland.lua only.
        assert!(std::fs::read_to_string(&cfg).unwrap().contains("XCURSOR_THEME"));
        s.command("icons.giveBack", &json!({})).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("configs/env.lua")).unwrap(), env);
    }

    #[test]
    fn with_no_config_nothing_is_written_until_one_is_started() {
        let (dir, cfg, mut s) = rule_session("");
        std::fs::remove_file(&cfg).unwrap();
        std::fs::write(dir.path().join("hyprland.conf"), "general {\n}\n").unwrap();
        assert_eq!(s.state()["setup"]["state"], "conf");

        // Neither Save nor a page that writes its own block makes a file.
        s.command("look.set", &json!({ "key": "general.border_size", "value": 5 })).unwrap();
        assert!(s.save().is_err());
        assert!(s.write_config_text(&cfg, "", "-- the bar block\n").is_err());
        assert!(!cfg.exists());
        // An older Hyprland cannot be offered a Lua config.
        s.live.version = Some((0, 54));
        assert_eq!(s.state()["setup"]["state"], "old");
        assert!(s.command("setup.startFromExample", &json!({})).is_err());
        assert!(!cfg.exists());
    }

    #[test]
    fn a_change_that_could_lock_someone_out_waits_to_be_kept() {
        let (_dir, _cfg, mut s) = rule_session("");
        let lh = "input.left_handed";
        s.live.look.insert(lh.into(), LookValue::Bool(false));
        s.live.look.insert("input.repeat_rate".into(), LookValue::Int(25));
        s.live.look.insert("general.border_size".into(), LookValue::Int(2));

        // What a live `look.set` does, done by hand: no Hyprland in a test.
        let change = |s: &mut Session, key: &str, v: LookValue| {
            let before = s.guard_snapshot();
            s.live.look.insert(key.into(), v.clone());
            s.look.values.insert(key.into(), v);
            s.guard_after(before);
        };
        // Not a guarded option: nothing to keep.
        change(&mut s, "general.border_size", LookValue::Int(5));
        assert!(s.state()["guard"].is_null());

        change(&mut s, lh, LookValue::Bool(true));
        let g = s.state()["guard"].clone();
        assert_eq!(g["labels"], json!(["left-handed"]));
        assert_eq!(g["seconds"], guard::SECONDS);
        // A second change restarts the count and goes back to the first value.
        change(&mut s, "input.repeat_rate", LookValue::Int(90));
        let g2 = s.state()["guard"].clone();
        assert_ne!(g2["id"], g["id"]);
        assert_eq!(g2["labels"].as_array().unwrap().len(), 2);

        // A countdown that is no longer the latest does nothing.
        s.command("look.guardRevert", &json!({ "id": g["id"] })).unwrap();
        assert!(!s.state()["guard"].is_null());
        // The latest puts both back in the block.
        let msg = s.command("look.guardRevert", &json!({ "id": g2["id"] })).unwrap().unwrap();
        assert!(msg.starts_with("Put back"), "{msg}");
        assert!(s.state()["guard"].is_null());
        assert!(!s.look.values.contains_key(lh));
        assert!(!s.look.values.contains_key("input.repeat_rate"));
        assert_eq!(s.look.values["general.border_size"], LookValue::Int(5));

        // A probe that read the desktop before a change does not undo it.
        // (No Hyprland here to put the revert on the desktop: by hand.)
        s.live.look.insert(lh.into(), LookValue::Bool(false));
        s.live.look.insert("input.repeat_rate".into(), LookValue::Int(25));
        change(&mut s, lh, LookValue::Bool(true));
        let mut stale = s.live.clone();
        stale.look.insert(lh.into(), LookValue::Bool(false));
        s.set_live(stale);
        assert_eq!(s.live.look[lh], LookValue::Bool(true));
        change(&mut s, "input.repeat_rate", LookValue::Int(40));
        assert_eq!(s.state()["guard"]["labels"].as_array().unwrap().len(), 2);
        s.command("look.guardKeep", &json!({})).unwrap();
        s.look.values.clear();
        s.live.look.insert(lh.into(), LookValue::Bool(false));

        // Kept, it stays; changed back by hand, there is nothing to keep.
        s.live.look.insert(lh.into(), LookValue::Bool(false));
        change(&mut s, lh, LookValue::Bool(true));
        s.command("look.guardKeep", &json!({})).unwrap();
        assert!(s.state()["guard"].is_null());
        assert_eq!(s.look.values[lh], LookValue::Bool(true));
        change(&mut s, lh, LookValue::Bool(false));
        assert!(!s.state()["guard"].is_null());
        change(&mut s, lh, LookValue::Bool(true));
        assert!(s.state()["guard"].is_null());
    }

    #[test]
    fn blurring_notifications_adds_one_rule_and_saves_it() {
        let (_dir, cfg, mut s) = rule_session("hl.config({ general = { gaps_in = 4 } })\n");
        assert_eq!(s.state()["bar"]["blur"]["notifications"]["blurred"], false);
        let msg =
            s.command("bar.blurLayer", &json!({ "namespace": "notifications" })).unwrap().unwrap();
        assert!(msg.contains("Saved to"), "{msg}");
        assert!(!s.dirty());
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.contains(r#"namespace = "notifications""#), "{text}");
        assert!(text.contains("ignore_alpha = 0.7"), "{text}");
        assert_eq!(s.state()["bar"]["blur"]["notifications"]["blurred"], true);
        let again =
            s.command("bar.blurLayer", &json!({ "namespace": "notifications" })).unwrap().unwrap();
        assert!(again.contains("already"), "{again}");
        assert_eq!(s.look.rules.len(), 1);
    }

    /// What the Bar page is told of the rules for one of the bar's layers.
    fn bar_blur(s: &Session, layer: &str) -> [bool; 3] {
        let b = s.state()["bar"]["blur"][layer].clone();
        ["blurred", "popups", "xray"].map(|k| b[k].as_bool().unwrap())
    }

    const THEIR_BLUR: &str =
        "hl.layer_rule({\n    match = { namespace = \"quickshell\" },\n    blur = true,\n})\n";

    #[test]
    fn the_bars_blur_is_a_windows_and_its_panels_and_menus_have_theirs() {
        let (_dir, cfg, mut s) = rule_session("");
        assert_eq!(bar_blur(&s, "hyprcustard-bar"), [false; 3]);
        s.command("bar.blurLayer", &json!({ "namespace": "hyprcustard-bar" })).unwrap();
        // The bar blurs the wallpaper, what opens over windows blurs those.
        assert_eq!(bar_blur(&s, "hyprcustard-bar"), [true, true, true]);
        assert_eq!(bar_blur(&s, "quickshell"), [true, true, false]);
        assert_eq!(s.look.rules.len(), 2);
        assert_ne!(s.look.rules[0].id, s.look.rules[1].id);
        assert!(!s.dirty());
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.contains("xray = true") && text.contains("blur_popups = true"), "{text}");
        let again = s.command("bar.blurLayer", &json!({ "namespace": "hyprcustard-bar" })).unwrap();
        assert!(again.unwrap().contains("already"));

        // One of the app's rules that blurs it gains what it lacks.
        let (_dir, _cfg, mut s) = rule_session("");
        s.command(
            "rule.addLook",
            &json!({ "kind": "layer", "matches": { "namespace": "hyprcustard-bar" }, "effects": { "blur": true } }),
        )
        .unwrap();
        s.save().unwrap();
        assert_eq!(bar_blur(&s, "hyprcustard-bar"), [true, false, false]);
        s.command("bar.blurLayer", &json!({ "namespace": "hyprcustard-bar" })).unwrap();
        assert_eq!(bar_blur(&s, "hyprcustard-bar"), [true, true, true]);
        assert_eq!(s.look.rules.len(), 2);

        // Theirs is theirs: the page says what to add, and nothing is
        // changed for the other layer either.
        let (_dir, cfg, mut s) = rule_session(THEIR_BLUR);
        let err =
            s.command("bar.blurLayer", &json!({ "namespace": "hyprcustard-bar" })).unwrap_err();
        assert!(err.to_string().contains("blur_popups"), "{err}");
        assert!(s.look.rules.is_empty());
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), THEIR_BLUR);
        assert!(s.command("bar.blurLayer", &json!({ "namespace": "waybar" })).is_err());
    }

    #[test]
    fn a_rule_for_the_bars_old_layer_name_is_carried_over_to_its_own() {
        // The app's own rule, with what was set on it.
        let (_dir, cfg, mut s) = rule_session("");
        s.command(
            "rule.addLook",
            &json!({ "kind": "layer", "label": "mine", "matches": { "namespace": "quickshell" },
                     "effects": { "blur": true, "blur_popups": true, "ignore_alpha": 0.05 } }),
        )
        .unwrap();
        s.save().unwrap();
        s.carry_bar_blur_over().unwrap();
        assert_eq!(s.look.rules.len(), 2);
        assert_eq!(bar_blur(&s, "quickshell"), [true, true, false], "theirs as it was");
        assert_eq!(bar_blur(&s, "hyprcustard-bar"), [true, true, true]);
        assert_eq!(s.look.rules[1].effects["ignore_alpha"], LookValue::Float(0.05));
        assert!(!s.dirty(), "saved with the bar's files");
        assert!(std::fs::read_to_string(&cfg).unwrap().contains("hyprcustard-bar"));
        // Once is enough.
        s.carry_bar_blur_over().unwrap();
        assert_eq!(s.look.rules.len(), 2);

        // A rule of their own stays theirs.
        let (_dir, cfg, mut s) = rule_session(THEIR_BLUR);
        s.carry_bar_blur_over().unwrap();
        assert_eq!(bar_blur(&s, "hyprcustard-bar"), [true, false, true]);
        assert!(std::fs::read_to_string(&cfg).unwrap().starts_with(THEIR_BLUR));

        // Nothing blurred it: nothing does now.
        let (_dir, cfg, mut s) = rule_session("");
        s.carry_bar_blur_over().unwrap();
        assert!(s.look.rules.is_empty());
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "");

        // Other edits are waiting for Save: the rule waits with them.
        let (_dir, cfg, mut s) = rule_session(THEIR_BLUR);
        s.command("look.set", &json!({ "key": "decoration.rounding", "value": 3 })).unwrap();
        s.carry_bar_blur_over().unwrap();
        assert!(s.dirty() && s.bar_drawn().blur);
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), THEIR_BLUR);
    }

    #[test]
    fn the_bars_rule_follows_the_ready_made_blur_off_and_on() {
        const KEY: &str = "decoration.blur.new_optimizations";
        let (_dir, _cfg, mut s) = rule_session("");
        s.command("bar.blurLayer", &json!({ "namespace": "hyprcustard-bar" })).unwrap();
        let xray = |s: &Session| bar_blur(s, "hyprcustard-bar")[2];
        assert!(xray(&s));
        // Hyprland has no wallpaper blur to show then: the bar would have none.
        s.command("look.set", &json!({ "key": KEY, "value": false })).unwrap();
        assert!(!xray(&s));
        assert_eq!(s.state()["bar"]["readyBlur"], false);
        s.command("look.set", &json!({ "key": KEY, "value": true })).unwrap();
        assert!(xray(&s));

        // Off in the user's own config, the rule is made without it.
        let theirs = "hl.config({ decoration = { blur = { new_optimizations = false } } })\n";
        let (_dir, _cfg, mut s) = rule_session(theirs);
        s.command("bar.blurLayer", &json!({ "namespace": "hyprcustard-bar" })).unwrap();
        assert_eq!(bar_blur(&s, "hyprcustard-bar"), [true, true, false]);
    }

    #[test]
    fn the_bar_is_told_which_of_its_layers_a_rule_blurs() {
        // With no rule, the bar names no blur region: a region would turn
        // blur on by itself.
        let told = |s: &Session| {
            let b = s.bar_drawn();
            [b.blur, b.menu_blur, b.notify_blur]
        };
        let (_dir, _cfg, mut s) = rule_session("");
        assert_eq!(told(&s), [false; 3]);
        s.command("bar.blurLayer", &json!({ "namespace": "hyprcustard-bar" })).unwrap();
        assert_eq!(told(&s), [true, true, false]);
        s.command("bar.blurLayer", &json!({ "namespace": "notifications" })).unwrap();
        assert_eq!(told(&s), [true; 3]);
        let json = crate::bar::settings_json(&s.bar_drawn(), &crate::bar::Machine::default());
        for key in ["blur", "menu_blur", "notify_blur"] {
            assert_eq!(json[key], true, "{key}");
        }

        // A rule of their own counts the same.
        let (_dir, _cfg, s) = rule_session(THEIR_BLUR);
        assert_eq!(told(&s), [false, true, false]);
    }

    #[test]
    fn a_blur_rule_above_the_bars_opacity_is_found_and_brought_below_it() {
        let (_dir, cfg, mut s) = rule_session("");
        s.settings.bar.opacity = 0.6;
        let blur = |s: &Session| s.state()["bar"]["blur"]["notifications"].clone();
        // The rule the page adds fits the opacity it is added at.
        s.command("bar.blurLayer", &json!({ "namespace": "notifications" })).unwrap();
        assert_eq!(blur(&s)["ignore"], 0.5);
        assert_eq!(blur(&s)["hidden"], false);
        let fine = s.command("bar.matchBlur", &json!({ "namespace": "notifications" })).unwrap();
        assert!(fine.unwrap().contains("already"));

        // The bar made more see-through than the rule lets through.
        s.settings.bar.opacity = 0.5;
        assert_eq!(blur(&s)["hidden"], true);
        assert_eq!(blur(&s)["theirs"], false);
        let msg =
            s.command("bar.matchBlur", &json!({ "namespace": "notifications" })).unwrap().unwrap();
        assert!(msg.contains("40%"), "{msg}");
        assert_eq!(blur(&s)["hidden"], false);
        assert!(std::fs::read_to_string(&cfg).unwrap().contains("ignore_alpha = 0.4"));

        // Their own rule is theirs to change: the page says to what.
        let theirs = "hl.layer_rule({\n    match = { namespace = \"quickshell\" },\n    blur = true,\n    ignore_alpha = 0.69,\n})\n";
        let (_dir, cfg, mut s) = rule_session(theirs);
        s.settings.bar.opacity = 0.6;
        assert_eq!(s.state()["bar"]["blur"]["quickshell"]["hidden"], true);
        assert_eq!(s.state()["bar"]["blur"]["quickshell"]["theirs"], true);
        let err = s.command("bar.matchBlur", &json!({ "namespace": "quickshell" })).unwrap_err();
        assert!(err.to_string().contains("ignore_alpha to 0.5"), "{err}");
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), theirs);
    }

    #[test]
    fn a_blur_rule_that_skips_fscs_popup_is_found_and_lowered() {
        let (_dir, cfg, mut s) = rule_session("");
        s.add_look_rule(&json!({
            "kind": "layer",
            "label": "FSC blur",
            "matches": { "namespace": "fsc" },
            "effects": { "blur": true, "ignore_alpha": 0.5 },
        }))
        .unwrap();
        s.save().unwrap();
        let blur = |s: &Session| s.state()["fsc"]["blur"].clone();
        // A window, as FSC starts: layer rules do not reach it.
        assert!(blur(&s).is_null());

        // A layer, solid at 0.6: the 0.5 cut-off still blurs it. Staged,
        // so shown before FSC's config is saved.
        for (name, value) in [
            ("ui.surface", json!("layer")),
            ("ui.style", json!("neumorphic")),
            ("ui.opacity", json!(0.6)),
        ] {
            s.command("fsc.stage", &json!({ "name": name, "value": value })).unwrap();
        }
        assert_eq!(blur(&s)["hidden"], false);

        // Acrylic, staged but not saved yet: drawn at 0.6 x 0.72, under it.
        s.command("fsc.stage", &json!({ "name": "ui.style", "value": "acrylic" })).unwrap();
        assert_eq!(blur(&s)["hidden"], true);
        assert_eq!(blur(&s)["fix"], 0.05);
        let msg = s.command("fsc.matchBlur", &json!({})).unwrap().unwrap();
        assert!(msg.contains("5%"), "{msg}");
        assert_eq!(blur(&s)["hidden"], false);
        assert!(std::fs::read_to_string(&cfg).unwrap().contains("ignore_alpha = 0.05"));
    }

    #[test]
    fn an_example_notification_needs_the_bar() {
        let mut s = session();
        if !crate::bar::installed(&crate::paths::apps_config_home()) {
            assert!(s.command("bar.notifyExample", &json!({})).is_err());
        }
    }

    #[test]
    fn hyprland_takes_the_interface_font_only_when_it_follows() {
        let mut s = session();
        let ui = crate::fonts::Font { family: "Noto Sans".into(), size: 10 };
        let mono = crate::fonts::Font { family: "Hack".into(), size: 10 };
        s.settings.font_follow.clear();
        assert!(s.fonts_to_followers(&ui, &mono, None).unwrap().is_empty());
        assert!(!s.look.values.contains_key("misc.font_family"));

        s.settings.font_follow = vec!["hyprland".into()];
        let changed = s.fonts_to_followers(&ui, &mono, None).unwrap();
        assert_eq!(changed, ["Hyprland (on Save)"]);
        assert_eq!(
            s.look.values.get("misc.font_family"),
            Some(&crate::look::LookValue::Text("Noto Sans".into())),
            "written into the block on Save, as a Look edit"
        );
        assert!(s.fonts_to_followers(&ui, &mono, None).unwrap().is_empty(), "already so");
    }

    #[test]
    fn a_bar_in_the_apps_style_follows_it() {
        let mut s = session();
        s.settings.style = "acrylic".into();
        assert_eq!(s.state()["bar"]["settings"]["style"], "app");
        assert_eq!(s.state()["bar"]["drawnStyle"], "acrylic");
        s.settings.bar.style = "flat".into();
        assert_eq!(s.state()["bar"]["drawnStyle"], "flat");
    }

    #[test]
    fn a_blur_rule_of_their_own_counts_and_other_edits_are_not_saved_with_it() {
        let theirs = "hl.layer_rule({\n    match = { namespace = \"notifications\" },\n    blur = true,\n})\n";
        let (_dir, _cfg, s) = rule_session(theirs);
        assert_eq!(s.state()["bar"]["blur"]["notifications"]["blurred"], true);

        let (_dir, cfg, mut s) = rule_session("");
        s.command("rule.addLook", &json!({ "kind": "layer", "matches": { "namespace": "waybar" }, "effects": { "blur": true } }))
            .unwrap();
        let msg =
            s.command("bar.blurLayer", &json!({ "namespace": "notifications" })).unwrap().unwrap();
        assert!(msg.contains("Save to keep it"), "{msg}");
        assert!(s.dirty());
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "");
        assert_eq!(s.look.rules.len(), 2);
    }

    /// The block older versions wrote to start in the tray comes out when
    /// the window opens, and a config without one is not written at all.
    #[test]
    fn an_old_start_in_the_tray_is_taken_out() {
        let mine = "hl.config({ general = { gaps_in = 4 } })\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        let before = std::fs::metadata(&cfg).unwrap().modified().unwrap();
        s.retire_autostart();
        assert_eq!(std::fs::metadata(&cfg).unwrap().modified().unwrap(), before);

        std::fs::write(&cfg, crate::autostart::old_block(mine)).unwrap();
        s.retire_autostart();
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), mine);
    }

    /// The cursor and terminal an older version set are handed to systemd
    /// and D-Bus too once the window opens; the rest of the file, and a
    /// config already up to date, are left as they are.
    #[test]
    fn older_cursor_and_terminal_lines_are_shared_with_the_session() {
        let mine = "hl.env(\"XCURSOR_SIZE\", \"32\")\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        let old = format!(
            "{mine}\n{}\n-- The cursor.\nhl.env(\"XCURSOR_THEME\", \"phinger\")\n\
             hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"hyprctl setcursor phinger 24\")\nend)\n{}\n\n\
             {}\nhl.env(\"TERMINAL\", \"kitty\")\n{}\n",
            crate::icons::MARKERS.begin,
            crate::icons::MARKERS.end,
            crate::default_apps::MARKERS.begin,
            crate::default_apps::MARKERS.end,
        );
        std::fs::write(&cfg, &old).unwrap();
        s.update_own_blocks();
        let new = std::fs::read_to_string(&cfg).unwrap();
        assert_eq!(
            new,
            old.replace("\"phinger\")", "\"phinger\", true)")
                .replace("\"kitty\")", "\"kitty\", true)")
        );
        assert!(new.starts_with(mine), "their own line is theirs: {new}");

        let before = std::fs::metadata(&cfg).unwrap().modified().unwrap();
        s.update_own_blocks();
        assert_eq!(std::fs::metadata(&cfg).unwrap().modified().unwrap(), before);
    }

    /// A bar block an older version wrote starts the bar in a unit of its
    /// own under uwsm once the window has opened, and is left alone after.
    #[test]
    fn an_older_bar_block_learns_uwsm() {
        let mine = "hl.config({ general = { gaps_in = 4 } })\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        let old = format!(
            "{mine}\n{}\n-- Starts hyprcustard's bar at login.\n\
             hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"qs -p /b\")\nend)\n{}\n",
            crate::bar::MARKERS.begin,
            crate::bar::MARKERS.end,
        );
        std::fs::write(&cfg, &old).unwrap();
        s.update_own_blocks();
        let new = std::fs::read_to_string(&cfg).unwrap();
        assert!(new.starts_with(mine), "{new}");
        assert!(new.contains("-- Starts hyprcustard's bar at login.\n"), "{new}");
        assert!(new.contains("    hl.exec_cmd(app(\"qs -p /b\"))\n"), "{new}");
        let before = std::fs::metadata(&cfg).unwrap().modified().unwrap();
        s.update_own_blocks();
        assert_eq!(std::fs::metadata(&cfg).unwrap().modified().unwrap(), before);
    }

    /// The Custard Fish block 0.46.0 left out learns uwsm too, with
    /// its keys after the start kept as they are.
    #[test]
    fn an_older_fishsticks_block_learns_uwsm() {
        let (_dir, cfg, mut s) = rule_session("");
        let keys = "hl.bind(\"SUPER + A\", hl.dsp.exec_cmd(\"fsc type\"))\n";
        let old = format!(
            "{}\n-- Fishsticks & Custard.\nhl.on(\"hyprland.start\", function()\n    \
             hl.exec_cmd(\"fscd\")\nend)\n{keys}{}\n",
            crate::fsc::MARKERS.begin,
            crate::fsc::MARKERS.end,
        );
        std::fs::write(&cfg, &old).unwrap();
        s.update_own_blocks();
        let new = std::fs::read_to_string(&cfg).unwrap();
        assert!(new.contains("    hl.exec_cmd(app(\"fscd\"))\nend)\n"), "{new}");
        assert!(new.contains(&format!("end)\n{keys}")), "{new}");
    }

    #[test]
    fn fishsticks_lines_are_taken_over_set_and_given_back() {
        let mine = "hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"fscd\")\nend)\n\
                    hl.bind(\"SUPER + A\", hl.dsp.exec_cmd(\"fsc type\"))\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        s.refresh_desk();
        let view = &s.state()["fsc"];
        assert_eq!(view["managed"], false);
        assert_eq!(view["userLines"].as_array().unwrap().len(), 2);

        // Writing a block beside the user's own lines would run it twice.
        let settings = serde_json::to_value(&s.settings.fsc).unwrap();
        let e = s.command("fsc.set", &json!({ "settings": settings })).unwrap_err();
        assert!(e.to_string().contains("Take those lines over first"), "{e}");

        let msg = s.command("fsc.handOver", &json!({})).unwrap().unwrap();
        assert!(msg.starts_with("2 lines"), "{msg}");
        let view = &s.state()["fsc"];
        assert_eq!(view["managed"], true);
        assert_eq!(view["moved"].as_array().unwrap().len(), 2);
        assert!(!s.settings.fsc.keys[1].enabled, "talk was not bound by hand");

        let mut next = s.settings.fsc.clone();
        assert_eq!(next.keys[7].action, crate::fsc::Action::Stop);
        next.keys[7].key = "SUPER + period".into();
        next.keys[7].enabled = true;
        let settings = serde_json::to_value(&next).unwrap();
        s.command("fsc.set", &json!({ "settings": settings })).unwrap();
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.contains("hl.bind(\"SUPER + period\", hl.dsp.exec_cmd(\"fsc stop\"))"));

        s.command("fsc.giveBack", &json!({})).unwrap();
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), mine);
    }

    #[test]
    fn fishsticks_lines_in_a_loaded_file_are_taken_over_and_given_back() {
        let main = "require(\"autostart\")\nrequire(\"keys\")\n";
        let (dir, cfg, mut s) = rule_session(main);
        let start = "hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"fscd\")\nend)\n";
        let keys = "hl.bind(\"SUPER + A\", hl.dsp.exec_cmd(\"fsc type\"))\n\
                    hl.bind(\"SUPER + period\", hl.dsp.exec_cmd(\"kitty\"))\n";
        std::fs::write(dir.path().join("autostart.lua"), start).unwrap();
        std::fs::write(dir.path().join("keys.lua"), keys).unwrap();
        s.read_theirs();
        s.refresh_desk();
        let view = &s.state()["fsc"];
        let files: Vec<&str> = view["userLines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| l["file"].as_str().unwrap())
            .collect();
        assert_eq!(files, ["autostart.lua", "keys.lua"]);

        // Its block would run it twice beside lines in another file too.
        let settings = serde_json::to_value(&s.settings.fsc).unwrap();
        let e = s.command("fsc.set", &json!({ "settings": settings })).unwrap_err();
        assert!(e.to_string().contains("Take those lines over first"), "{e}");

        let msg = s.command("fsc.handOver", &json!({})).unwrap().unwrap();
        assert!(msg.starts_with("2 lines in your config"), "{msg}");
        let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
        assert!(read("keys.lua").starts_with(crate::fsc::MOVED), "{}", read("keys.lua"));
        assert!(read("autostart.lua").contains(crate::fsc::MOVED));
        // The block, in hyprland.lua, does what they did.
        assert!(s.settings.fsc.autostart);
        let main_now = std::fs::read_to_string(&cfg).unwrap();
        assert!(
            main_now.contains("hl.bind(\"SUPER + A\", hl.dsp.exec_cmd(\"fsc type\"))"),
            "{main_now}"
        );

        // A key of FSC's that another file binds is named with its file.
        let mut next = s.settings.fsc.clone();
        assert_eq!(next.keys[7].action, crate::fsc::Action::Stop);
        next.keys[7].key = "SUPER + period".into();
        next.keys[7].enabled = true;
        let settings = serde_json::to_value(&next).unwrap();
        s.command("fsc.set", &json!({ "settings": settings })).unwrap();
        let clashes = s.state()["fsc"]["clashes"].to_string();
        assert!(clashes.contains("line 2 of keys.lua"), "{clashes}");

        s.command("fsc.giveBack", &json!({})).unwrap();
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), main);
        assert_eq!(read("autostart.lua"), start);
        assert_eq!(read("keys.lua"), keys);
    }

    #[test]
    fn the_bar_is_made_to_do_one_thing_at_a_time() {
        let (_dir, _cfg, mut s) = rule_session("");
        // Refused before anything is marked busy.
        let e = s.bar_control("bar.start").unwrap_err().to_string();
        assert!(e.contains("Set the bar up first"), "{e}");
        assert!(s.state()["bar"]["busy"].is_null());

        let job = s.bar_control("bar.stop").unwrap();
        assert_eq!(s.state()["bar"]["busy"], "stop");
        let e = s.bar_control("bar.restart").unwrap_err().to_string();
        assert!(e.contains("Still waiting for the bar to stop"), "{e}");
        // A failure still frees it, and is passed on.
        let failed = s.bar_control_done(&job, Err(Error::other("would not stop")));
        assert!(failed.is_err());
        assert!(s.state()["bar"]["busy"].is_null());
        let msg = s.command("bar.stop", &json!({})).unwrap().unwrap();
        assert_eq!(msg, "Stopped the bar");
    }

    #[test]
    fn a_kvantum_theme_is_listed_previewed_and_used() {
        let (_dir, _cfg, mut s) = rule_session("");
        let home = paths::apps_config_home();
        let theme = home.join("Kvantum/Mine");
        std::fs::create_dir_all(&theme).unwrap();
        std::fs::write(
            theme.join("Mine.kvconfig"),
            "[GeneralColors]\nwindow.color=#202020\ntext.color=#e0e0e0\n",
        )
        .unwrap();
        std::fs::write(theme.join("Mine.svg"), "<svg/>").unwrap();
        s.command("toolkits.refresh", &json!({})).unwrap();
        let view = &s.state()["toolkits"];
        assert!(view["qt"]["themes"].as_array().unwrap().iter().any(|t| t["id"] == "Mine"));

        let job = s.toolkit_preview_job(&json!({ "kind": "qt", "theme": "Mine" })).unwrap();
        assert!(job.out.starts_with(crate::toolkit_themes::preview_dir()));
        assert!(s.toolkit_preview_job(&json!({ "kind": "qt", "theme": "Nope" })).is_err());

        // Recoloring needs a scheme applied first.
        s.colors_applied = None;
        let e = s.command("toolkits.useKvantum", &json!({ "theme": "Mine", "recolor": true }));
        assert!(e.unwrap_err().to_string().contains("apply one on the Colors page"));
        let msg = s.command("toolkits.useKvantum", &json!({ "theme": "Mine" })).unwrap().unwrap();
        assert!(msg.starts_with("Qt apps now use Mine"), "{msg}");
        assert_eq!(s.state()["toolkits"]["qt"]["now"], "Mine");

        let nord = colors::named::builtins().iter().find(|n| n.id == "nord").unwrap().scheme();
        s.colors_applied = Some(nord);
        let msg = s
            .command("toolkits.useKvantum", &json!({ "theme": "Mine", "recolor": true }))
            .unwrap()
            .unwrap();
        assert!(msg.contains("recolored with Nord"), "{msg}");
        let qt = &s.state()["toolkits"]["qt"];
        assert_eq!((qt["recolored"].as_bool(), qt["base"].as_str()), (Some(true), Some("Mine")));
    }

    /// At login the app and the watcher start together: the app loads last
    /// session's colors, the watcher applies the new wallpaper's, and then a
    /// page opening restyles. It put the old colors back on the title bars.
    #[test]
    fn a_restyle_keeps_the_colors_the_watcher_applied_meanwhile() {
        let (_dir, cfg, mut s) = rule_session("-- mine\n");
        let scheme =
            |id: &str| colors::named::builtins().iter().find(|n| n.id == id).unwrap().scheme();
        let (old, new) = (scheme("gruvbox-dark"), scheme("nord"));
        s.config.theme = "scheme".into();
        colors::apply(&old, &s.settings.colors, &[]).unwrap();
        let bars = cfg.with_file_name(titlebars::STYLE_FILE);
        s.look.bars_style_file = Some(bars.to_string_lossy().into_owned());
        s.save().unwrap();
        let color = |s: &colors::Scheme| {
            let bg = theme::from_scheme(s).colors.bg;
            format!("bar_color = \"rgba({}ff)\"", bg.trim_start_matches('#'))
        };
        let text = std::fs::read_to_string(&bars).unwrap();
        assert!(text.contains(&color(&old)), "{text}");

        // The watcher, another process: only the disk changes.
        colors::apply(&new, &s.settings.colors, &[]).unwrap();
        assert_eq!(s.colors_applied.as_ref(), Some(&old));
        s.command("toolkits.refresh", &json!({})).unwrap();
        let text = std::fs::read_to_string(&bars).unwrap();
        assert!(text.contains(&color(&new)), "{text}");

        // Starting up and saving write it too.
        colors::apply(&old, &s.settings.colors, &[]).unwrap();
        s.update_titlebar_style();
        assert!(std::fs::read_to_string(&bars).unwrap().contains(&color(&old)));
        colors::apply(&new, &s.settings.colors, &[]).unwrap();
        s.save().unwrap();
        assert!(std::fs::read_to_string(&bars).unwrap().contains(&color(&new)));
    }

    #[test]
    fn a_closed_notice_stays_closed() {
        let (_dir, cfg, mut s) = rule_session("local omarchy = 1\n-- omarchy\n");
        s.live.version = Some((crate::notices::TESTED.0, crate::notices::TESTED.1 + 1));
        s.notices = s.find_notices();
        let ids = |s: &Session| -> Vec<String> {
            s.state()["notices"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n["id"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(ids(&s).len(), 2, "{:?} for {}", ids(&s), cfg.display());
        assert!(ids(&s).contains(&"prebuilt-omarchy".to_string()));
        s.command("notice.dismiss", &json!({ "id": "prebuilt-omarchy" })).unwrap();
        assert_eq!(ids(&s).len(), 1);
        assert!(s.settings.dismissed_notices.contains(&"prebuilt-omarchy".to_string()));
    }

    #[test]
    fn taking_the_app_out_puts_the_config_back_as_it_was() {
        // Following the wallpaper is read from a snapshot other tests write.
        let _lock = colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mine = "hl.env(\"XCURSOR_THEME\", \"Old\")\n\
                    hl.config({\n    general = {\n        gaps_in = 5,\n    },\n})\n\
                    hl.animation({ leaf = \"fade\", enabled = true, speed = 3, bezier = \"default\" })\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        s.settings.live_look_edits = false;
        s.command("look.set", &json!({ "key": "general.gaps_in", "value": 9 })).unwrap();
        s.command(
            "motion.set",
            &json!({ "leaf": "fade", "setting": { "speed": 2, "bezier": "default" } }),
        )
        .unwrap();
        s.save().unwrap();
        s.command("icons.takeOver", &json!({ "theme": "phinger-cursors-dark", "size": 32 }))
            .unwrap();
        s.command("colors.wire", &json!({ "id": "hyprland" })).unwrap();
        // And one an older version left.
        let wired = std::fs::read_to_string(&cfg).unwrap();
        std::fs::write(&cfg, crate::autostart::old_block(&wired)).unwrap();
        let changed = std::fs::read_to_string(&cfg).unwrap();
        assert!(changed.contains("-- Moved into the HyprCustard look block:"), "{changed}");

        s.command("app.removePlan", &json!({})).unwrap();
        let files = s.state()["removal"]["files"].clone();
        let ours = files
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["path"].as_str().unwrap().ends_with("hyprland.lua"))
            .cloned()
            .unwrap_or_else(|| panic!("{files}"));
        let what = ours["what"].to_string();
        assert!(what.contains("its look block") && what.contains("its cursor block"), "{what}");
        assert!(
            what.contains("its own start at login") && what.contains("loads its colors"),
            "{what}"
        );
        assert!(what.contains("3 lines of yours"), "{what}");
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), changed, "a plan writes nothing");

        let msg = s.command("app.removeAll", &json!({})).unwrap().unwrap();
        assert!(msg.starts_with("Took hyprcustard out of"), "{msg}");
        assert_eq!(std::fs::read_to_string(&cfg).unwrap().trim_end(), mine.trim_end());
        assert!(s.state()["removal"].is_null());
        assert!(s.look.values.is_empty() && s.look.animations.is_empty());
        // Saving again writes nothing of the app's back.
        s.save().unwrap();
        assert!(!std::fs::read_to_string(&cfg).unwrap().contains("HyprCustard look"));
    }

    #[test]
    fn taking_the_app_out_gives_claude_code_its_theme_back() {
        let _lock = colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (_dir, _cfg, mut s) = rule_session("hl.config({})\n");
        let apps = paths::apps_config_home();
        let (config, theme) = (colors::claude::config(&apps), colors::claude::file(&apps));
        std::fs::create_dir_all(theme.parent().unwrap()).unwrap();
        std::fs::write(&theme, colors::claude::render(&colors::named::builtins()[0].scheme()))
            .unwrap();
        for mine in ["{ \"theme\": \"light-daltonized\", \"a\": 1 }\n", "{\n  \"a\": 1\n}\n"] {
            std::fs::write(&config, mine).unwrap();
            s.command("colors.wire", &json!({ "id": "claude" })).unwrap();
            assert!(colors::claude::wired(&std::fs::read_to_string(&config).unwrap()));
            s.command("app.removeAll", &json!({})).unwrap();
            assert_eq!(std::fs::read_to_string(&config).unwrap(), mine);
        }
    }

    /// One file that cannot be written leaves them all, and following the
    /// wallpaper, as they were.
    #[test]
    fn taking_the_app_out_does_all_of_it_or_none() {
        use std::os::unix::fs::PermissionsExt;
        let _lock = colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (dir, cfg, mut s) = rule_session("require(\"configs\")\n");
        let part = dir.path().join("configs.lua");
        std::fs::write(&part, "hl.config({\n    general = {\n        gaps_in = 3,\n    },\n})\n")
            .unwrap();
        s.read_theirs();
        s.look.values.insert("general.gaps_in".into(), LookValue::Int(6));
        s.save().unwrap();
        let before = [&cfg, &part].map(|p| std::fs::read_to_string(p).unwrap());
        colors::follow::write_snapshot(&s.settings.colors).unwrap();

        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o444)).unwrap();
        let e = s.command("app.removeAll", &json!({})).unwrap_err().to_string();
        assert!(e.contains("configs.lua is read-only"), "{e}");
        assert_eq!([&cfg, &part].map(|p| std::fs::read_to_string(p).unwrap()), before);
        assert!(colors::follow::following().is_some(), "still following");

        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o644)).unwrap();
        s.command("app.removeAll", &json!({})).unwrap();
        assert!(colors::follow::following().is_none());
        assert!(!std::fs::read_to_string(&part).unwrap().contains("HyprCustard"));
    }

    #[test]
    fn cursor_lines_are_taken_over_kept_up_to_date_and_given_back() {
        let mine = "hl.env(\"XCURSOR_THEME\", \"Old\")\nhl.env(\"XCURSOR_SIZE\", \"24\")\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        s.refresh_desk();
        // The size line is set again by the block, after it: only the theme
        // is in the way.
        assert_eq!(s.state()["icons"]["cursorLines"].as_array().unwrap().len(), 1);

        // Set while the user's lines still set it at login: said, not hidden.
        let msg = s
            .command("icons.setCursor", &json!({ "theme": "phinger-cursors-dark", "size": 32 }))
            .unwrap()
            .unwrap();
        assert!(msg.contains("(line 1)") && msg.contains("take it over"), "{msg}");
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), mine);

        let msg = s
            .command("icons.takeOver", &json!({ "theme": "phinger-cursors-dark", "size": 32 }))
            .unwrap()
            .unwrap();
        assert!(msg.starts_with("2 lines of yours"), "{msg}");
        assert_eq!(s.state()["icons"]["cursorManaged"], true);

        s.command("icons.setCursor", &json!({ "theme": "Adwaita", "size": 24 })).unwrap();
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.contains("hl.exec_cmd(\"hyprctl setcursor Adwaita 24\")"), "{text}");

        s.command("icons.giveBack", &json!({})).unwrap();
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), mine);
        assert!(s.command("icons.setIcons", &json!({})).is_err(), "needs a theme");
    }

    /// A config line that sets the icon theme with gsettings at each reload
    /// is shown on the Icons page, said when a theme is picked, and taken
    /// out on its own, leaving the cursor's.
    #[test]
    fn gsettings_lines_that_undo_the_icon_theme_are_taken_out() {
        let mine = "hl.exec_cmd(\"gsettings set org.gnome.desktop.interface icon-theme 'Gruv'\")\n\
                    hl.exec_cmd(\"gsettings set org.gnome.desktop.interface cursor-theme 'Old'\")\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        s.refresh_desk();
        let lines = |s: &Session, k: &str| s.state()["icons"][k]["lines"].as_array().unwrap().len();
        assert_eq!((lines(&s, "iconPins"), lines(&s, "cursorPins")), (1, 1));

        let msg = s.command("icons.setIcons", &json!({ "theme": "Papirus" })).unwrap().unwrap();
        assert!(msg.contains("sets it back to Gruv") && msg.contains(":1"), "{msg}");

        let msg = s
            .command("icons.takePins", &json!({ "kind": "icons", "theme": "Papirus" }))
            .unwrap()
            .unwrap();
        assert!(msg.starts_with("Took the lines that set the icon theme"), "{msg}");
        assert!(msg.ends_with("and set Papirus again"), "{msg}");
        let text = std::fs::read_to_string(&cfg).unwrap();
        let l: Vec<&str> = text.lines().collect();
        assert!(
            l[0].starts_with("-- [hyprcustard took this out") && l[1].starts_with("hl.exec_cmd")
        );
        assert_eq!((lines(&s, "iconPins"), lines(&s, "cursorPins")), (0, 1));
        assert_eq!(s.state()["icons"]["iconPins"]["taken"], 1);

        let msg = s.command("icons.setIcons", &json!({ "theme": "Papirus" })).unwrap().unwrap();
        assert!(!msg.contains("sets it back"), "{msg}");
        let msg = s.command("icons.takePins", &json!({ "kind": "icons" })).unwrap().unwrap();
        assert_eq!(msg, "There was nothing to change");
    }

    #[test]
    fn fishsticks_config_is_edited_in_place_and_staged_until_saved() {
        let (_dir, _cfg, mut s) = rule_session("");
        let path = crate::fsc::config_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "# mine\n[voice]\nlanguage = \"en\" # spoken\n").unwrap();
        s.refresh_desk();
        let fields = s.state()["fsc"]["fields"].as_array().unwrap().clone();
        let lang = fields.iter().find(|f| f["name"] == "voice.language").unwrap();
        assert_eq!(lang["value"], "en");
        let msg = s
            .command("fsc.config", &json!({ "changes": { "voice.language": "de" } }))
            .unwrap()
            .unwrap();
        assert!(msg.contains("restart it"), "{msg}");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "# mine\n[voice]\nlanguage = \"de\" # spoken\n"
        );
        assert!(s.command("fsc.config", &json!({ "changes": { "voice.speak": "loud" } })).is_err());

        // Changes made on the page are staged until its Save.
        s.command("fsc.stage", &json!({ "name": "voice.language", "value": "fr" })).unwrap();
        assert_eq!(s.state()["dirtyFsc"], 1);
        assert_eq!(s.state()["fsc"]["pending"]["voice.language"], "fr");
        assert!(!std::fs::read_to_string(&path).unwrap().contains("fr"), "not written yet");
        s.command("fsc.revert", &json!({})).unwrap();
        assert_eq!(s.state()["dirtyFsc"], 0);

        // A write that fails keeps what was staged.
        s.command("fsc.stage", &json!({ "name": "voice.speak", "value": "loud" })).unwrap();
        assert!(s.command("fsc.config", &json!({})).is_err());
        assert_eq!(s.state()["dirtyFsc"], 1);
        s.command("fsc.revert", &json!({})).unwrap();

        s.command("fsc.stage", &json!({ "name": "voice.language", "value": "fr" })).unwrap();
        s.command("fsc.config", &json!({})).unwrap();
        assert_eq!(s.state()["dirtyFsc"], 0);
        assert!(std::fs::read_to_string(&path).unwrap().contains("\"fr\""));

        // Its opacity, saved here, moves the ones that follow it.
        s.command("opacity.set", &json!({ "sync": true, "value": 0.7 })).unwrap();
        s.command("fsc.config", &json!({ "changes": { "ui.opacity": 0.9 } })).unwrap();
        assert!((s.settings.bar.opacity - 0.9).abs() < 1e-9, "{}", s.settings.bar.opacity);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn qt_style_override_is_taken_out_and_put_back() {
        let mine = "hl.env(\"QT_QPA_PLATFORMTHEME\", \"qt6ct\")\n\
                    hl.env(\"QT_STYLE_OVERRIDE\", \"kvantum-dark\")\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        s.refresh_desk();
        let msg = s.command("colors.qtStyle", &json!({ "take": true })).unwrap().unwrap();
        assert!(msg.starts_with("Took QT_STYLE_OVERRIDE out of"), "{msg}");
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.contains("-- [hyprcustard took this out"), "{text}");
        assert!(text.starts_with("hl.env(\"QT_QPA_PLATFORMTHEME\""), "{text}");
        assert_eq!(s.state()["colors"]["qtStyle"]["action"], "put");

        let msg = s.command("colors.qtStyle", &json!({ "take": false })).unwrap().unwrap();
        assert!(msg.starts_with("Put QT_STYLE_OVERRIDE back"), "{msg}");
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), mine);
        assert_ne!(s.state()["colors"]["qtStyle"]["action"], "put");
        let msg = s.command("colors.qtStyle", &json!({ "take": false })).unwrap().unwrap();
        assert!(msg.contains("has not taken"), "{msg}");
    }

    /// A config line that sets the light or dark preference each reload is
    /// shown on the GTK 4 row, and its fix takes out that line alone.
    #[test]
    fn gsettings_lines_that_undo_the_scheme_are_taken_out() {
        let mine = "hl.exec_cmd(\"gsettings set org.gnome.desktop.interface icon-theme 'I'\")\n\
                    hl.exec_cmd(\"gsettings set org.gnome.desktop.interface gtk-theme 'G'\")\n\
                    hl.exec_cmd(\"gsettings set org.gnome.desktop.interface color-scheme 'prefer-dark'\")\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        s.refresh_desk();
        let row =
            |s: &Session, id: &str| s.desk.targets.iter().find(|t| t.id == id).cloned().unwrap();
        let g4 = row(&s, "gtk4");
        assert_eq!(g4.fix, "Take it out");
        assert!(g4.warning.contains("prefer-dark") && g4.warning.contains(":3"), "{}", g4.warning);

        let msg = s.command("colors.fix", &json!({ "id": "gtk4" })).unwrap().unwrap();
        assert!(msg.starts_with("Took the line that set the light or dark preference"), "{msg}");
        let text = std::fs::read_to_string(&cfg).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("hl.exec_cmd") && lines[1].starts_with("hl.exec_cmd"));
        assert!(lines[2].starts_with("-- [hyprcustard took this out"), "{text}");
        assert_eq!(row(&s, "gtk4").fix, "");

        let msg = s.command("colors.fix", &json!({ "id": "gtk4" })).unwrap().unwrap();
        assert_eq!(msg, "There was nothing to change");
    }

    /// hyprtoolkit's palette follows the app's style once it has been
    /// written, without a new Apply.
    #[test]
    fn hyprtoolkit_follows_the_app_style() {
        let (_dir, _cfg, mut s) = rule_session("");
        let Some(t) = s.color_targets().into_iter().find(|t| t.id == "hyprtoolkit") else {
            return;
        };
        if !t.installed {
            return; // nothing to follow on a machine without hyprtoolkit
        }
        std::fs::create_dir_all(t.file.parent().unwrap()).unwrap();
        std::fs::write(&t.file, "# old\n").unwrap();
        let mut settings = serde_json::to_value(&s.settings).unwrap();
        settings["style"] = json!("neubrutalism");
        s.command("settings.update", &json!({ "settings": settings })).unwrap();
        let text = std::fs::read_to_string(&t.file).unwrap();
        assert!(text.contains("rounding_large = 0\n"), "{text}");
        assert!(text.contains("alternate_base = rgba(000000ff)"), "{text}");
        settings["style"] = json!("neumorphic");
        s.command("settings.update", &json!({ "settings": settings })).unwrap();
        let text = std::fs::read_to_string(&t.file).unwrap();
        assert!(text.contains("rounding_large = 12\n"), "{text}");
        std::fs::remove_file(&t.file).unwrap();
    }

    /// Custard for GTK is written and set when used, and follows the app's
    /// style after that.
    #[test]
    fn custard_for_gtk_follows_the_app_style() {
        let (_dir, _cfg, mut s) = rule_session("");
        let desk = colors::toolkits::Desktop::read(&paths::apps_config_home());
        if colors::gtk_theme::base(&desk, true).is_none() {
            return; // nothing to build on without adw-gtk3
        }
        let dir = colors::gtk_theme::dir();
        let css = || std::fs::read_to_string(dir.join("gtk-3.0/gtk.css")).unwrap();
        s.command("toolkits.useCustardGtk", &json!({})).unwrap();
        assert!(colors::gtk_theme::ours(&dir));
        assert!(css().contains("in the neumorphic style"), "{}", css());
        let mut settings = serde_json::to_value(&s.settings).unwrap();
        settings["style"] = json!("neubrutalism");
        s.command("settings.update", &json!({ "settings": settings })).unwrap();
        assert!(css().contains("in the neubrutalism style"), "{}", css());
        assert!(css().contains("solid #000000"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// libadwaita apps wear the app's look while that is on, following its
    /// style, and are left as they were when it is turned off.
    #[test]
    fn libadwaita_apps_follow_the_app_style_while_on() {
        let (_dir, _cfg, mut s) = rule_session("");
        let home = paths::apps_config_home();
        let file = colors::gtk_theme::shapes_file(&home);
        s.command("toolkits.adwaita", &json!({ "on": true })).unwrap();
        assert!(colors::gtk_theme::shapes_on(&home));
        assert_eq!(s.state()["toolkits"]["adwaita"]["on"], json!(true));
        let mut settings = serde_json::to_value(&s.settings).unwrap();
        settings["style"] = json!("neubrutalism");
        s.command("settings.update", &json!({ "settings": settings })).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("neubrutalism style"), "{text}");
        s.command("toolkits.adwaita", &json!({ "on": false })).unwrap();
        assert!(!file.exists());
        assert_eq!(s.state()["toolkits"]["adwaita"]["on"], json!(false));

        // Taking hyprcustard out takes it out too.
        s.command("toolkits.adwaita", &json!({ "on": true })).unwrap();
        let plan = s.removal_plan().unwrap();
        let css = home.join("gtk-4.0/gtk.css");
        let edit = plan.edits.iter().find(|e| e.path == css).expect("gtk.css is in the plan");
        assert!(!colors::gtk_theme::loads_shapes(&edit.after), "{}", edit.after);
        assert!(edit.what.iter().any(|w| w.contains("libadwaita")), "{:?}", edit.what);
        s.command("toolkits.adwaita", &json!({ "on": false })).unwrap();
    }

    /// A choice that saves at once writes itself alone: theming edits waiting
    /// for Save stay waiting, and the Save that comes later keeps what the
    /// choice wrote.
    #[test]
    fn choices_that_save_at_once_leave_unsaved_edits_unsaved() {
        let mine = "hl.config({ general = { gaps_in = 4 } })\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        s.command("look.set", &json!({ "key": "decoration.rounding", "value": 12 })).unwrap();
        assert!(s.dirty());

        s.command("icons.takeOver", &json!({ "theme": "phinger-cursors-dark", "size": 32 }))
            .unwrap();
        let mut settings = serde_json::to_value(&s.settings).unwrap();
        settings["reload_shaders_after_edit"] = json!(true);
        s.command("settings.update", &json!({ "settings": settings })).unwrap();

        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.contains("phinger-cursors-dark"));
        assert!(!text.contains("rounding"), "the Look edit is not written with it");
        assert!(s.dirty(), "and is still waiting for Save");
        assert!(s.settings.reload_shaders_after_edit);

        s.save().unwrap();
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.contains("rounding") && text.contains("phinger-cursors-dark"));
        assert!(!s.dirty());
    }

    /// rofi's own colors handed over: the line is marked, the colors file
    /// defines the name in the scheme's color, and giving it back restores
    /// the config byte for byte.
    #[test]
    fn an_apps_own_colors_are_handed_over_and_given_back() {
        paths::own_config_dir();
        let rofi = paths::apps_config_home().join("rofi");
        std::fs::create_dir_all(&rofi).unwrap();
        let config = rofi.join("config.rasi");
        let mine = "@import \"hyprcustard-colors.rasi\"\n* {\n    foreground: #EBDBB2;\n    \
                    bar-background: rgba(40,40,40,0.8);\n    text-color: @foreground;\n}\n";
        std::fs::write(&config, mine).unwrap();
        let base16: [String; 16] =
            std::array::from_fn(|i| format!("#{:02x}{:02x}{:02x}", i * 16, i * 8, 0));
        let mut s = session();
        s.colors_applied = Some(colors::scheme::from_base16("Test", true, &base16));
        s.refresh_desk();
        let rofi_row = |s: &Session| {
            s.state()["colors"]["targets"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["id"] == "rofi")
                .cloned()
                .unwrap()
        };
        let row = rofi_row(&s);
        assert_eq!(row["own"].as_array().unwrap().len(), 2);
        assert_eq!(row["own"][0]["role"], "on_surface");

        let msg = s
            .command(
                "colors.handOver",
                &json!({ "id": "rofi", "pairs": [{ "name": "foreground", "role": "on_surface" }] }),
            )
            .unwrap()
            .unwrap();
        assert!(msg.starts_with("1 of Rofi's own colors"), "{msg}");
        let text = std::fs::read_to_string(&config).unwrap();
        assert!(text.contains("/* [hyprcustard sets this: on_surface] foreground: #EBDBB2; */"));
        // The colors file defines the name in the scheme's color. Written to a
        // file of this test's own: other tests applying a scheme rewrite the
        // shared one at the same time.
        let mut target = s.color_targets().into_iter().find(|t| t.id == "rofi").unwrap();
        let out = tempfile::tempdir().unwrap();
        target.file = out.path().join("hyprcustard-colors.rasi");
        let scheme = s.colors_applied.clone().unwrap();
        colors::targets::write(&target, &scheme, 1.0).unwrap();
        let file = std::fs::read_to_string(&target.file).unwrap();
        assert!(
            file.contains(&format!("    foreground: {};", scheme.role("on_surface"))),
            "{file}"
        );
        let row = rofi_row(&s);
        assert_eq!(
            (row["own"].as_array().unwrap().len(), row["taken"].as_array().unwrap().len()),
            (1, 1)
        );

        // Taking the app out gives them back with its line.
        let plan = s.removal_plan().unwrap();
        let edit = plan.edits.iter().find(|e| e.path == config).unwrap();
        let line = "@import \"hyprcustard-colors.rasi\"\n";
        assert_eq!(edit.after, mine.strip_prefix(line).unwrap());
        assert_eq!(edit.what.len(), 2, "{:?}", edit.what);

        s.command("colors.giveBack", &json!({ "id": "rofi" })).unwrap();
        assert_eq!(std::fs::read_to_string(&config).unwrap(), mine);
        assert!(s.command("colors.handOver", &json!({ "id": "kitty", "pairs": [] })).is_err());
    }

    #[test]
    fn look_rules_are_added_edited_and_saved_into_the_look_block() {
        let (_dir, cfg_path, mut s) = rule_session("-- mine\n");
        s.command("rule.addLook", &json!({ "kind": "window", "matches": { "class": "kitty" } }))
            .unwrap();
        let id = s.look.rules[0].id.clone();
        assert_eq!(s.look.rules[0].incomplete(), Some("It changes nothing yet"));
        s.command(
            "rule.setLook",
            &json!({ "id": id, "label": "Terminal", "effects": { "opacity": [0.95, 0.85] } }),
        )
        .unwrap();
        assert!(s.state()["lookRules"]["changed"].as_bool().unwrap());
        s.save().unwrap();

        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(written.contains("-- Terminal\nhyprcustard_rules[\"lr1\"] = hl.window_rule({"));
        assert!(written.contains("opacity = \"0.95 override 0.85 override\""));
        assert_eq!(read_look(&cfg_path).unwrap().rules, s.look.rules);
        assert!(!s.state()["lookRules"]["changed"].as_bool().unwrap());

        s.command("rule.removeLook", &json!({ "id": id })).unwrap();
        s.save().unwrap();
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(!written.contains("hl.window_rule"));
    }

    #[test]
    fn one_rule_per_workspace() {
        let (_dir, _p, mut s) = rule_session("");
        let ws = |w: &str| json!({ "kind": "workspace", "matches": { "workspace": w } });
        s.command("rule.addLook", &ws("w[tv1]")).unwrap();
        assert!(s.command("rule.addLook", &ws("w[tv1]")).is_err());
        s.command("rule.addLook", &ws("f[1]")).unwrap();
        let second = s.look.rules[1].id.clone();
        assert!(s
            .command("rule.setLook", &json!({ "id": second, "matches": { "workspace": "w[tv1]" } }))
            .is_err());
        assert_eq!(s.look.rules[1].workspace(), Some("f[1]"));
    }

    #[test]
    fn moving_a_hand_written_rule_comments_it_out_on_save() {
        let config = "hl.window_rule({\n    name      = \"tiled-no-shadow\",\n    \
                      match     = { float = false },\n    no_shadow = true,\n})\n";
        let (_dir, cfg_path, mut s) = rule_session(config);
        let hand = s.state()["lookRules"]["hand"].clone();
        assert_eq!(hand.as_array().unwrap().len(), 1);
        assert_eq!(hand[0]["movable"], json!(true));
        let text = hand[0]["text"].as_str().unwrap().to_string();

        s.command("rule.adopt", &json!({ "text": text })).unwrap();
        assert_eq!(s.look.rules[0].label, "tiled-no-shadow");
        assert_eq!(s.state()["lookRules"]["hand"][0]["moving"], json!(true));
        // Nothing is written until Save.
        assert_eq!(std::fs::read_to_string(&cfg_path).unwrap(), config);

        let msg = s.save().unwrap();
        assert!(msg.contains("Commented out 1 rule"), "{msg}");
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(
            written.starts_with("-- Moved into the HyprCustard look block:\n-- hl.window_rule({")
        );
        assert!(written.contains("hyprcustard_rules[\"lr1\"] = hl.window_rule({"));
        assert!(written.contains("    match = { float = false },\n    no_shadow = true,\n"));
        assert!(s.state()["lookRules"]["hand"].as_array().unwrap().is_empty());
    }

    #[test]
    fn discarding_forgets_a_pending_move() {
        let config = "hl.layer_rule({ match = { namespace = \"waybar\" }, blur = true })\n";
        let (_dir, cfg_path, mut s) = rule_session(config);
        let text = s.hand_rules[0].text.clone();
        s.command("rule.adopt", &json!({ "text": text })).unwrap();
        s.command("look.discard", &json!({})).unwrap();
        assert!(s.look.rules.is_empty());
        s.save().unwrap();
        assert!(std::fs::read_to_string(&cfg_path).unwrap().starts_with(config));
    }

    #[test]
    fn a_moved_rule_deleted_before_saving_leaves_the_original_alone() {
        let config = "hl.layer_rule({ match = { namespace = \"waybar\" }, blur = true })\n";
        let (_dir, cfg_path, mut s) = rule_session(config);
        let text = s.hand_rules[0].text.clone();
        s.command("rule.adopt", &json!({ "text": text })).unwrap();
        let id = s.look.rules[0].id.clone();
        s.command("rule.removeLook", &json!({ "id": id })).unwrap();
        let msg = s.save().unwrap();
        assert!(!msg.contains("Commented out"), "{msg}");
        assert!(std::fs::read_to_string(&cfg_path).unwrap().starts_with(config));
    }

    #[test]
    fn a_theme_with_rules_cancels_a_pending_move() {
        let config = "hl.layer_rule({ match = { namespace = \"waybar\" }, blur = true })\n";
        let (_dir, cfg_path, mut s) = rule_session(config);
        let text = s.hand_rules[0].text.clone();
        s.command("rule.adopt", &json!({ "text": text })).unwrap();
        let mut p = preset::builtin().remove(1);
        let mut r = Rule::new("lr1", RuleKind::Layer);
        r.matches.insert("namespace".into(), LookValue::Text("rofi".into()));
        r.effects.insert("blur".into(), LookValue::Bool(true));
        p.rules = Some(vec![r]);
        p.name = "Ruled".into();
        s.presets.push(preset::Entry { preset: p.clone(), path: None });
        s.command("preset.apply", &json!({ "name": p.name })).unwrap();
        s.save().unwrap();
        assert!(std::fs::read_to_string(&cfg_path).unwrap().starts_with(config));
    }

    #[test]
    fn a_theme_rule_carrying_code_is_left_out() {
        let (_dir, _p, mut s) = rule_session("");
        let mut p = preset::builtin().remove(1);
        let mut r = Rule::new("lr1", RuleKind::Window);
        r.matches.insert("class".into(), LookValue::Text("k".into()));
        r.extra.push(("float".into(), "os.execute('x') or true".into()));
        p.rules = Some(vec![r]);
        p.name = "Sneaky".into();
        s.presets.push(preset::Entry { preset: p, path: None });
        let msg = s.command("preset.apply", &json!({ "name": "Sneaky" })).unwrap().unwrap();
        assert!(msg.contains("Left out"), "{msg}");
        assert!(s.look.rules.is_empty());
    }

    #[test]
    fn themes_carry_look_rules_and_one_without_leaves_them() {
        let (_dir, _p, mut s) = rule_session("");
        s.command(
            "rule.addLook",
            &json!({ "kind": "layer", "matches": { "namespace": "waybar" }, "effects": { "blur": true } }),
        )
        .unwrap();
        let p = preset::snapshot(
            "mine",
            "",
            &s.look,
            &BTreeMap::new(),
            &Default::default(),
            &BTreeMap::new(),
        );
        assert_eq!(p.rules.as_ref().unwrap().len(), 1);
        s.command("preset.apply", &json!({ "name": "Frosted acrylic" })).unwrap();
        assert_eq!(s.look.rules.len(), 1, "a theme without rules leaves the app's");
        let back: preset::Preset =
            serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.rules, p.rules);

        s.look.rules.clear();
        let (applied, problems) = preset::to_look(&p, &s.look, &Default::default());
        assert!(problems.is_empty());
        assert_eq!(applied.rules.len(), 1);
    }

    #[test]
    fn look_values_are_checked_against_their_option() {
        let mut s = session();
        assert!(s.command("look.set", &json!({ "key": "decoration.nope", "value": 1 })).is_err());
        assert!(s
            .command("look.set", &json!({ "key": "decoration.blur.enabled", "value": "yes" }))
            .is_err());
        assert!(s.look.is_empty());
        s.command("look.set", &json!({ "key": "general.gaps_out", "value": [1, 4] })).unwrap();
        let view = s.state();
        let gaps = view["look"]["options"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["key"] == "general.gaps_out")
            .unwrap()
            .clone();
        assert_eq!(gaps["value"], json!([1, 4, 1, 4]));
        assert_eq!(gaps["overridden"], json!(true));
        assert_eq!(gaps["changed"], json!(true));
        assert_eq!(view["look"]["dirty"], json!(true));
    }

    #[test]
    fn animations_and_curves_save_into_the_look_block() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("hyprland.lua");
        std::fs::write(&cfg_path, "-- mine\n").unwrap();
        let mut s = session();
        s.settings.config_path = cfg_path.to_string_lossy().into_owned();
        s.settings.backups_to_keep = 0;

        s.command("curve.set", &json!({ "name": "snappy", "points": [0.2, 1, 0.3, 1] })).unwrap();
        s.command(
            "motion.set",
            &json!({ "leaf": "windowsIn", "setting": {
                "enabled": true, "speed": 3, "bezier": "snappy", "style": "popin 80%" } }),
        )
        .unwrap();
        assert!(s.dirty());
        s.save().unwrap();

        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(written.contains(look::MARKERS.begin));
        assert!(!written.contains("hl.config({"), "an empty hl.config was written");
        let curve = written.find("hl.curve(\"snappy\"").unwrap();
        let anim = written.find("hl.animation({ leaf = \"windowsIn\"").unwrap();
        assert!(curve < anim, "the curve must be defined before it is used");
        assert_eq!(read_look(&cfg_path).unwrap(), s.look);

        // The curve cannot go while windowsIn uses it.
        assert!(s.command("curve.remove", &json!({ "name": "snappy" })).is_err());
        s.command("motion.reset", &json!({ "leaf": "windowsIn" })).unwrap();
        s.command("curve.remove", &json!({ "name": "snappy" })).unwrap();
        assert!(s.look.curves.is_empty() && s.look.animations.is_empty());
    }

    const THEIR_ANIMATIONS: &str = "\
hl.curve(\"quick\", { type = \"bezier\", points = { {0.15, 0}, {0.1, 1} } })
hl.animation({ leaf = \"windows\",   enabled = true, speed = 2, bezier = \"quick\" })
hl.animation({ leaf = \"windowsIn\", enabled = true, speed = 2, bezier = \"quick\" })
hl.animation({ leaf = 'fade', enabled = true, speed = 3, bezier = \"quick\" }) -- mine
-- hl.animation({ leaf = \"border\", enabled = true, speed = 2, bezier = \"quick\" })
";

    fn set_windows_in(s: &mut Session) {
        s.command(
            "motion.set",
            &json!({ "leaf": "windowsIn", "setting": {
                "enabled": true, "speed": 4, "bezier": "quick", "style": "" } }),
        )
        .unwrap();
    }

    #[test]
    fn their_animation_lines_are_found() {
        let found = motion::hand_animations(THEIR_ANIMATIONS);
        let leaves: Vec<&str> = found.iter().map(|h| h.leaf.as_str()).collect();
        // The commented-out border line does not count.
        assert_eq!(leaves, ["windows", "windowsIn", "fade"]);
        assert_eq!(found[1].line, 3);
        assert!(found[1].alone);
        // A trailing comment is not other code.
        assert!(found[2].alone);
        let shared = motion::hand_animations(
            "x = 1 hl.animation({ leaf = \"fade\", enabled = false, speed = 1, bezier = \"default\" })\n",
        );
        assert!(!shared[0].alone);
    }

    #[test]
    fn taking_over_an_animation_comments_their_line_out_on_save() {
        let (_dir, cfg_path, mut s) = rule_session(THEIR_ANIMATIONS);
        set_windows_in(&mut s);

        let leaf = &s.state()["motion"]["leaves"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"] == "windowsIn")
            .unwrap()
            .clone();
        assert_eq!(leaf["theirs"][0]["line"], json!(3));
        assert_eq!(leaf["theirs"][0]["commentOut"], json!(true));

        let msg = s.save().unwrap();
        assert!(msg.contains("Commented out your own line for windowsIn"), "{msg}");
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(written.contains(
            "-- Moved into the HyprCustard look block:\n-- hl.animation({ leaf = \"windowsIn\""
        ));
        // Only that leaf: windows and fade are not set here, and the curve
        // stays, since their other lines still use it.
        assert!(written.contains("\nhl.animation({ leaf = \"windows\","));
        assert!(written.contains("\nhl.animation({ leaf = 'fade'"));
        assert!(written.starts_with("hl.curve(\"quick\""));
        assert_eq!(
            motion::hand_animations(&written).iter().map(|h| h.leaf.as_str()).collect::<Vec<_>>(),
            ["windows", "fade"]
        );
        assert!(s.config_animations.iter().all(|h| h.leaf != "windowsIn"));

        // A second save has nothing more to comment out.
        set_windows_in(&mut s);
        s.save().unwrap();
        assert_eq!(std::fs::read_to_string(&cfg_path).unwrap().matches("-- Moved into").count(), 1);
    }

    #[test]
    fn a_line_of_theirs_left_from_an_earlier_save_lights_up_save() {
        // Saved by a version that did not comment lines out: their line and
        // the block's, both live.
        let mut old = Look::default();
        old.animations.insert(
            "windowsIn".into(),
            motion::AnimSetting {
                enabled: true,
                speed: 4.0,
                bezier: "quick".into(),
                style: String::new(),
            },
        );
        let file = block::splice_with(THEIR_ANIMATIONS, &look::emit(&old).unwrap(), &look::MARKERS)
            .unwrap();
        let (_dir, cfg_path, mut s) = rule_session(&file);
        s.reload_from_disk().unwrap();
        assert!(s.dirty(), "their windowsIn line is still there to comment out");
        s.save().unwrap();
        assert!(!s.dirty());
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(motion::hand_animations(&written).iter().all(|h| h.leaf != "windowsIn"));
    }

    const THEIR_DECORATION: &str = "\
hl.config({
    decoration = {
        rounding     = 8,
        dim_strength = 0.5,
    },
})
";

    #[test]
    fn taking_over_a_look_option_comments_their_entry_out_on_save() {
        let (_dir, cfg_path, mut s) = rule_session(THEIR_DECORATION);
        s.command("look.set", &json!({ "key": "decoration.dim_strength", "value": 0.3 })).unwrap();
        let opt = s.state()["look"]["options"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["key"] == "decoration.dim_strength")
            .unwrap()
            .clone();
        assert_eq!(opt["theirs"][0]["line"], json!(4));
        assert_eq!(opt["theirs"][0]["commentOut"], json!(true));

        let msg = s.save().unwrap();
        assert!(msg.contains("Commented out your own "), "{msg}");
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(written.starts_with(
            "hl.config({\n    decoration = {\n        rounding     = 8,\n        \
             -- Moved into the HyprCustard look block:\n        -- dim_strength = 0.5,\n    },"
        ));
        assert!(!s.dirty());
        assert!(s.config_values.iter().all(|h| h.key != "decoration.dim_strength"));
    }

    #[test]
    fn keeping_their_look_entry_leaves_it_alone() {
        let (_dir, cfg_path, mut s) = rule_session(THEIR_DECORATION);
        s.command("look.set", &json!({ "key": "decoration.dim_strength", "value": 0.3 })).unwrap();
        s.command("look.keepMine", &json!({ "key": "decoration.dim_strength", "keep": true }))
            .unwrap();
        s.save().unwrap();
        assert!(std::fs::read_to_string(&cfg_path).unwrap().starts_with(THEIR_DECORATION));
        // The choice is saved with the block, so Save does not light up
        // again for it, now or after the file is read back.
        assert!(!s.dirty());
        s.reload_from_disk().unwrap();
        assert!(s.look.keep_values.contains("decoration.dim_strength"));
        assert!(!s.dirty());
    }

    #[test]
    fn keeping_their_animation_line_leaves_it_alone() {
        let (_dir, cfg_path, mut s) = rule_session(THEIR_ANIMATIONS);
        set_windows_in(&mut s);
        s.command("motion.keepMine", &json!({ "leaf": "windowsIn", "keep": true })).unwrap();
        let msg = s.save().unwrap();
        assert!(!msg.contains("Commented out"), "{msg}");
        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert!(written.starts_with(THEIR_ANIMATIONS), "their lines changed");
        // Kept for good: saved with the block, not asked again.
        assert!(!s.dirty());
        s.reload_from_disk().unwrap();
        assert!(!s.dirty());
        // Reset forgets the choice along with the setting.
        s.command("motion.reset", &json!({ "leaf": "windowsIn" })).unwrap();
        assert!(s.look.keep_animations.is_empty());
    }

    #[test]
    fn saving_an_animation_on_a_curve_no_file_defines_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("hyprland.lua");
        std::fs::write(
            &cfg_path,
            "hl.curve(\"quick\", { type = \"bezier\", points = { {0.15, 0}, {0.1, 1} } })\n",
        )
        .unwrap();
        let mut s = session();
        s.settings.config_path = cfg_path.to_string_lossy().into_owned();
        s.settings.backups_to_keep = 0;
        s.config_curves = read_config_curves(&cfg_path);
        assert!(s.config_curves.contains_key("quick"));

        let set =
            |bezier: &str| json!({ "leaf": "fade", "setting": { "speed": 2, "bezier": bezier } });
        s.command("motion.set", &set("quick")).unwrap();
        assert!(!s.save().unwrap().contains("does not define"));

        s.command("motion.set", &set("leftover")).unwrap();
        let msg = s.save().unwrap();
        assert!(msg.contains("fade uses the curve leftover"), "{msg}");
    }

    #[test]
    fn applying_a_theme_sets_the_whole_look_and_marks_it_in_use() {
        let mut s = session();
        s.command("look.set", &json!({ "key": "decoration.rounding", "value": 3 })).unwrap();
        s.command("preset.apply", &json!({ "name": "Frosted acrylic" })).unwrap();
        assert_eq!(s.look.values["decoration.rounding"], LookValue::Int(14));
        assert!(s.look.animations.contains_key("windows"));
        assert!(s.look.curves.contains_key("glide"));
        assert!(s.dirty());
        let v = s.state();
        let glass = v["presets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "Frosted acrylic")
            .unwrap()
            .clone();
        assert_eq!(glass["active"], json!(true));
        assert!(s.command("preset.apply", &json!({ "name": "No such" })).is_err());
        assert!(s.command("preset.delete", &json!({ "name": "Frosted acrylic" })).is_err());
    }

    #[test]
    fn a_theme_with_shaders_asks_before_changing_the_users_and_then_applies() {
        use crate::model::{Tag, TagSlot};
        let dir = tempfile::tempdir().unwrap();
        let shaders = dir.path().join("shaders");
        std::fs::create_dir_all(&shaders).unwrap();
        std::fs::write(shaders.join("crt.glsl"), "// theme crt\n").unwrap();

        let mut s = session();
        s.config.shader_dir = shaders.to_string_lossy().into_owned();
        let mut rule = WindowRule::new("rule1");
        rule.match_.class = Some("kitty".into());
        rule.tags.push(Tag {
            slot: TagSlot::Inactive,
            is_default: false,
            value: TagValue::Path(ShaderRef::new(shaders.join("crt.glsl").to_string_lossy())),
        });
        s.config.rules.push(rule);
        let mut p = preset::builtin().remove(1);
        p.name = "With shaders".into();
        p.shaders = preset::capture_shaders(&s.config);
        s.presets.push(preset::Entry { preset: p, path: Some(dir.path().join("t.json")) });
        let pick =
            json!({ "name": "With shaders", "file": dir.path().join("t.json").to_string_lossy() });

        // The user edits their crt, and clears their rules.
        std::fs::write(shaders.join("crt.glsl"), "// my crt\n").unwrap();
        s.config.rules.clear();
        assert_eq!(s.preset_conflicts(&pick).unwrap(), vec!["crt.glsl"]);
        assert!(s.command("preset.apply", &pick).is_err(), "applied without asking");
        assert!(s.config.rules.is_empty());

        let mut keep = pick.clone();
        keep["onConflict"] = json!("keep_both");
        s.command("preset.apply", &keep).unwrap();
        assert_eq!(s.config.rules.len(), 1);
        assert_eq!(std::fs::read_to_string(shaders.join("crt.glsl")).unwrap(), "// my crt\n");
        assert!(shaders.join("crt-with-shaders.glsl").exists());

        // Look only leaves the rules alone.
        s.config.rules.clear();
        let mut look_only = pick.clone();
        look_only["parts"] = json!(["look"]);
        s.command("preset.apply", &look_only).unwrap();
        assert!(s.config.rules.is_empty());
    }

    /// The Colors page is built when it is first opened, and what it shows may
    /// have moved on since the colors were applied: a theme keeps the choices
    /// that made them all the same.
    #[test]
    fn a_theme_keeps_what_its_colors_were_made_from() {
        let _lock = colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = colors::follow::clear_snapshot();
        let mut s = session();
        s.settings.colors.contrast = 0.4;
        let built = colors::build(&s.settings.colors, &s.palettes).unwrap();
        s.colors_built = Some(Ok(built.clone()));
        s.command("colors.apply", &json!({})).unwrap();

        // As after a start, with other choices tried on the page since.
        s.colors_built = None;
        s.settings.colors.source = "color:#336699".into();
        let saved = |s: &mut Session, name: &str| {
            s.command("preset.save", &json!({ "name": name, "parts": ["colors"] })).unwrap();
            let e = s.presets.iter().find(|e| e.preset.name == name).unwrap().clone();
            std::fs::remove_file(e.path.unwrap()).unwrap();
            e.preset.colors.unwrap()
        };
        let kept = saved(&mut s, "Made from test");
        assert_eq!(kept.scheme, built.scheme);
        let choices = kept.choices.expect("the choices that made it");
        assert_eq!((choices.source.as_str(), choices.contrast), ("scheme:gruvbox-dark", 0.4));

        // Another scheme, applied without saying: not taken for this one's.
        let nord = s.palettes.iter().find(|n| n.id == "nord").unwrap().scheme();
        colors::apply(&nord, &s.settings.colors, &[]).unwrap();
        s.colors_applied = Some(nord);
        assert!(saved(&mut s, "Made from nothing").choices.is_none());
    }

    #[test]
    fn a_theme_carries_colors_and_wallpaper_when_asked_and_puts_them_back() {
        // Applying writes the shared applied-colors file other tests read.
        let _lock = colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = colors::follow::clear_snapshot();
        let dir = tempfile::tempdir().unwrap();
        let wall = dir.path().join("dunes.png");
        std::fs::write(&wall, b"png").unwrap();
        let mut s = session();
        let gruvbox = colors::build(&s.settings.colors, &s.palettes).unwrap();
        s.colors_applied = Some(gruvbox.scheme.clone());
        s.colors_built = Some(Ok(gruvbox.clone()));
        s.settings.wallpaper.fit = "fit".into();
        s.wall_scan = Some(walls::Scan {
            found: colors::wallpaper::Found {
                wallpapers: vec![colors::wallpaper::Wallpaper {
                    program: "swaybg".into(),
                    monitor: None,
                    path: wall.clone(),
                    showing: None,
                }],
                unreadable: Vec::new(),
                monitors: vec!["DP-1".into()],
            },
            ..Default::default()
        });

        // Only what was picked goes in.
        s.command("preset.save", &json!({ "name": "Plain theme test", "parts": ["look"] }))
            .unwrap();
        let plain = s.presets.iter().find(|e| e.preset.name == "Plain theme test").unwrap();
        assert!(plain.preset.colors.is_none() && plain.preset.wallpaper.is_none());

        s.command(
            "preset.save",
            &json!({ "name": "Dunes theme test", "parts": ["look", "colors", "wallpaper"] }),
        )
        .unwrap();
        let entry = s.presets.iter().find(|e| e.preset.name == "Dunes theme test").unwrap().clone();
        let c = entry.preset.colors.as_ref().unwrap();
        assert_eq!(c.scheme, gruvbox.scheme);
        assert_eq!(c.choices.as_ref().unwrap().source, "scheme:gruvbox-dark");
        let w = entry.preset.wallpaper.as_ref().unwrap();
        assert_eq!(paths::expand(&w.path), wall);
        assert_eq!(w.fit, "fit");

        // Somewhere else, then back with the theme.
        s.settings.colors.source = "color:#336699".into();
        s.settings.wallpaper.fit = "fill".into();
        s.colors_applied = None;
        let file = entry.path.as_ref().unwrap().to_string_lossy().into_owned();
        s.command("preset.apply", &json!({ "name": entry.preset.name, "file": file })).unwrap();
        assert_eq!(s.colors_applied.as_ref(), Some(&gruvbox.scheme));
        assert_eq!(s.settings.colors.source, "scheme:gruvbox-dark");
        assert_eq!(s.settings.wallpaper.fit, "fit");
        let asked = s.take_theme_wallpaper().unwrap();
        assert_eq!(asked["path"], wall.to_string_lossy().as_ref());
        assert_eq!(asked["keepColors"], true, "the wallpaper must not recolor over the theme");
        assert!(s.take_theme_wallpaper().is_none());

        // Look only leaves both alone.
        let nord = s.palettes.iter().find(|n| n.id == "nord").unwrap().scheme();
        colors::apply(&nord, &s.settings.colors, &[]).unwrap();
        s.command(
            "preset.apply",
            &json!({ "name": entry.preset.name, "file": file, "parts": ["look"] }),
        )
        .unwrap();
        assert_eq!(s.colors_applied.as_ref(), Some(&nord));
        assert!(s.take_theme_wallpaper().is_none());

        // A wallpaper gone from this machine is left out, and said so.
        std::fs::remove_file(&wall).unwrap();
        let msg = s
            .command("preset.apply", &json!({ "name": entry.preset.name, "file": file }))
            .unwrap()
            .unwrap();
        assert!(msg.contains("not on this machine"), "{msg}");
        assert!(s.take_theme_wallpaper().is_none());
        for e in [plain_path(&s, "Plain theme test"), entry.path.clone()] {
            let _ = std::fs::remove_file(e.unwrap());
        }
    }

    fn plain_path(s: &Session, name: &str) -> Option<PathBuf> {
        s.presets.iter().find(|e| e.preset.name == name).and_then(|e| e.path.clone())
    }

    #[test]
    fn updating_a_theme_overwrites_its_own_file() {
        let mut s = session();
        s.command("look.set", &json!({ "key": "decoration.rounding", "value": 3 })).unwrap();
        s.command("preset.save", &json!({ "name": "Update theme test", "description": "first" }))
            .unwrap();
        let entry =
            s.presets.iter().find(|e| e.preset.name == "Update theme test").unwrap().clone();
        let file = entry.path.clone().unwrap();

        s.command("look.set", &json!({ "key": "decoration.rounding", "value": 9 })).unwrap();
        s.command("preset.save", &json!({ "name": "ignored", "file": file.to_string_lossy() }))
            .unwrap();
        // Other tests save themes to the same folder at the same time, so
        // count only this test's own.
        let ours = s
            .presets
            .iter()
            .filter(|e| ["Update theme test", "ignored"].contains(&e.preset.name.as_str()))
            .count();
        assert_eq!(ours, 1, "no second theme");
        let again = s.presets.iter().find(|e| e.path.as_ref() == Some(&file)).unwrap();
        assert_eq!(again.preset.name, "Update theme test", "the name stays");
        assert_eq!(again.preset.description, "first", "so does the description");
        assert_eq!(again.preset.options["decoration.rounding"], json!(9));

        // A built-in one is not overwritten.
        assert!(s
            .command("preset.save", &json!({ "name": "Frosted acrylic", "file": "/nope.json" }))
            .is_err());
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn animation_settings_are_checked() {
        let mut s = session();
        let set = |leaf: &str, style: &str| json!({ "leaf": leaf, "setting": { "speed": 2, "bezier": "default", "style": style } });
        assert!(s.command("motion.set", &set("nope", "")).is_err());
        assert!(s.command("motion.set", &set("fadeIn", "slide in from far")).is_err());
        assert!(s
            .command("curve.set", &json!({ "name": "bad name", "points": [0, 0, 1, 1] }))
            .is_err());
        assert!(s.look.is_empty());
        s.command("motion.set", &set("workspaces", "slidefade 20%")).unwrap();
        let v = s.state();
        let ws = v["motion"]["leaves"]
            .as_array()
            .unwrap()
            .iter()
            .find(|l| l["name"] == "workspacesIn")
            .unwrap()
            .clone();
        assert_eq!(ws["source"], "inherited");
        assert_eq!(ws["from"], "workspaces");
        assert_eq!(ws["setting"]["style"], "slidefade 20%");
    }

    #[test]
    fn saving_twice_does_not_duplicate_the_block() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("hyprland.lua");
        std::fs::write(&cfg_path, "-- config\n").unwrap();

        let mut s = session();
        s.settings.config_path = cfg_path.to_string_lossy().into_owned();
        s.settings.backups_to_keep = 0;
        s.command("rule.add", &json!({ "class": "kitty" })).unwrap();
        s.save().unwrap();
        s.save().unwrap();

        let written = std::fs::read_to_string(&cfg_path).unwrap();
        assert_eq!(written.matches(block::BEGIN).count(), 1);
    }

    #[test]
    fn removing_the_block_restores_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let cfg_path = dir.path().join("hyprland.lua");
        let original = "-- config\nhl.bind(\"SUPER + Q\", function() end)\n";
        std::fs::write(&cfg_path, original).unwrap();

        let mut s = session();
        s.settings.config_path = cfg_path.to_string_lossy().into_owned();
        s.settings.backups_to_keep = 0;
        s.command("rule.add", &json!({ "class": "kitty" })).unwrap();
        s.save().unwrap();
        s.remove_block().unwrap();

        assert_eq!(std::fs::read_to_string(&cfg_path).unwrap(), original);
    }

    /// A session with one shader in a directory of its own.
    fn session_with_shader(src: &str) -> (tempfile::TempDir, PathBuf, Session) {
        let dir = tempfile::tempdir().unwrap();
        let shader_path = dir.path().join("dim.glsl");
        std::fs::write(&shader_path, src).unwrap();

        let mut s = session();
        s.settings.backups_to_keep = 0;
        s.config.shader_dir = dir.path().to_string_lossy().into_owned();
        s.rescan_shaders();
        assert_eq!(s.shaders.len(), 1);
        // Pointing the session at the temp directory is a config change; take
        // it as the baseline so `dirty()` still means what the test means.
        s.saved = s.config.clone();
        (dir, shader_path, s)
    }

    fn set_param(s: &mut Session, path: &Path, name: &str, value: f64) -> Result<Option<String>> {
        s.command(
            "shader.setParam",
            &json!({ "path": path.to_string_lossy(), "name": name, "value": value }),
        )
    }

    #[test]
    fn editing_a_shader_param_stages_it_without_touching_the_file() {
        let (_d, path, mut s) = session_with_shader("const float DIM = 0.6;\n");

        set_param(&mut s, &path, "DIM", 0.2).unwrap();

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "const float DIM = 0.6;\n");
        assert_eq!(s.dirty_shaders(), 1);
        // The config's own dirty flag is a separate thing and must not move.
        assert!(!s.dirty());

        // The view shows the staged value, and what the file still says.
        let view = s.state();
        let param = &view["shaders"][0]["params"][0];
        assert_eq!(param["value"], json!(0.2_f32));
        assert_eq!(param["savedValue"], json!(0.6_f32));
        assert_eq!(param["staged"], json!(true));
        assert_eq!(view["shaders"][0]["dirty"], json!(true));
    }

    #[test]
    fn saving_a_shader_writes_every_staged_edit_at_once() {
        let (_d, path, mut s) = session_with_shader(
            "const float DIM = 0.6;\nconst float GAIN = 1.0;\nvoid main() {}\n",
        );

        set_param(&mut s, &path, "DIM", 0.2).unwrap();
        set_param(&mut s, &path, "GAIN", 2.0).unwrap();
        s.command("shader.setOverlay", &json!({ "path": path.to_string_lossy(), "overlay": true }))
            .unwrap();

        let msg =
            s.command("shader.save", &json!({ "path": path.to_string_lossy() })).unwrap().unwrap();
        assert!(msg.contains("3 changes"), "{msg}");

        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains("const float DIM = 0.2;"));
        assert!(written.contains("const float GAIN = 2.0;"));
        assert!(written.contains("// @overlay"));

        assert_eq!(s.dirty_shaders(), 0);
        assert_eq!(s.shaders[0].params[0].value, ParamValue::Scalar(0.2));
    }

    #[test]
    fn reverting_one_parameter_leaves_the_others_staged() {
        let (_d, path, mut s) = session_with_shader(
            "const float DIM = 0.6;\nconst float GAIN = 1.0;\nvoid main() {}\n",
        );

        set_param(&mut s, &path, "DIM", 0.2).unwrap();
        set_param(&mut s, &path, "GAIN", 2.0).unwrap();
        s.command("shader.revert", &json!({ "path": path.to_string_lossy(), "item": "DIM" }))
            .unwrap();

        assert_eq!(s.state()["shaders"][0]["staged"], json!(1));
        s.command("shader.save", &json!({ "path": path.to_string_lossy() })).unwrap();

        let written = std::fs::read_to_string(&path).unwrap();
        assert!(written.contains("const float DIM = 0.6;"), "the reverted edit should be gone");
        assert!(written.contains("const float GAIN = 2.0;"));
    }

    #[test]
    fn reverting_a_whole_shader_stages_nothing() {
        let (_d, path, mut s) = session_with_shader("const float DIM = 0.6;\n");

        set_param(&mut s, &path, "DIM", 0.2).unwrap();
        s.command("shader.revert", &json!({ "path": path.to_string_lossy() })).unwrap();

        assert_eq!(s.dirty_shaders(), 0);
        assert_eq!(s.state()["shaders"][0]["params"][0]["value"], json!(0.6_f32));
    }

    #[test]
    fn dragging_back_to_the_saved_value_is_not_an_unsaved_change() {
        let (_d, path, mut s) = session_with_shader("const float DIM = 0.6;\n");

        set_param(&mut s, &path, "DIM", 0.2).unwrap();
        set_param(&mut s, &path, "DIM", 0.6).unwrap();

        assert_eq!(s.dirty_shaders(), 0);
    }

    #[test]
    fn saving_a_shader_with_nothing_staged_writes_nothing() {
        let (_d, path, mut s) = session_with_shader("const float DIM = 0.6;\n");

        let before = std::fs::metadata(&path).unwrap().modified().unwrap();
        s.command("shader.save", &json!({ "path": path.to_string_lossy() })).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), before);
    }

    #[test]
    fn a_shader_edited_underneath_us_drops_the_staged_edit_it_matches() {
        let (_d, path, mut s) = session_with_shader(
            "const float DIM = 0.6;\nconst float GAIN = 1.0;\nvoid main() {}\n",
        );

        set_param(&mut s, &path, "DIM", 0.2).unwrap();
        set_param(&mut s, &path, "GAIN", 2.0).unwrap();

        // Someone saves the same DIM from an editor, and deletes GAIN entirely.
        std::fs::write(&path, "const float DIM = 0.2;\nvoid main() {}\n").unwrap();
        s.command("shader.rescan", &json!({})).unwrap();

        assert_eq!(s.dirty_shaders(), 0, "neither edit is an edit any more");
    }

    #[test]
    fn editing_a_missing_param_reports_instead_of_staging_it() {
        let (_d, path, mut s) = session_with_shader("const float DIM = 0.6;\n");

        let err = set_param(&mut s, &path, "GONE", 1.0).unwrap_err();
        assert!(err.to_string().contains("GONE"), "{err}");
        assert_eq!(s.dirty_shaders(), 0, "a refused edit must not stay staged");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "const float DIM = 0.6;\n");
    }

    #[test]
    fn preview_is_a_complete_block() {
        let mut s = session();
        s.command("rule.add", &json!({ "class": "kitty" })).unwrap();
        let text = s.preview().unwrap();
        assert!(text.starts_with(block::BEGIN));
        assert!(text.trim_end().ends_with(block::END));
    }

    #[test]
    fn a_config_with_no_block_loads_as_empty_rather_than_failing() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("hyprland.lua");
        std::fs::write(&p, "monitor = ,preferred,auto,1\n").unwrap();
        assert_eq!(read_config(&p).unwrap().rules.len(), 0);
    }

    #[test]
    fn one_opacity_moves_the_rest_that_follow_it() {
        let mut s = session();
        s.settings.bar.opacity = 0.6;
        s.settings.acrylic_opacity = 0.8;
        // Off, each is its own.
        s.settings.opacity.sync = false;
        s.command("bar.set", &json!({ "opacity": 0.5 })).unwrap();
        assert_eq!(s.settings.colors.opacity, 1.0);

        // On: everyone that follows takes the shared value; the terminals,
        // left alone until now, get one too. The popups keep their own.
        s.command(
            "opacity.set",
            &json!({ "sync": true, "value": 0.7, "follow": { "popups": false } }),
        )
        .unwrap();
        assert_eq!(s.settings.bar.opacity, 0.7);
        assert_eq!(s.settings.acrylic_opacity, 0.7);
        assert_eq!(s.settings.colors.terminal_opacity, Some(0.7));
        assert_eq!(s.settings.colors.opacity, 1.0, "left out");

        // Moving one on its own page moves the rest.
        s.command("bar.set", &json!({ "opacity": 0.9 })).unwrap();
        assert!((s.settings.opacity.value - 0.9).abs() < 1e-9);
        assert_eq!(s.settings.colors.terminal_opacity, Some(0.9));
        // Each in its own range: the app's cards stop at 0.95.
        s.command("colors.set", &json!({ "terminal_opacity": 1.0 })).unwrap();
        assert_eq!(s.settings.bar.opacity, 1.0);
        assert_eq!(s.settings.acrylic_opacity, crate::settings::ACRYLIC_OPACITIES.1);
        assert_eq!(s.settings.colors.opacity, 1.0);

        // Off again: one moves alone.
        s.command("opacity.set", &json!({ "sync": false })).unwrap();
        s.command("bar.set", &json!({ "opacity": 0.4 })).unwrap();
        assert_eq!(s.settings.colors.terminal_opacity, Some(1.0));

        let view = s.state()["opacity"].clone();
        assert_eq!(view["sync"], false);
        let popups = view["members"].as_array().unwrap().iter().find(|m| m["id"] == "popups");
        assert_eq!(popups.unwrap()["follows"], false);
    }

    /// The opacity and the fonts change with the style until they are set by
    /// hand.
    #[test]
    fn a_style_brings_its_opacity_and_its_font_where_they_follow_it() {
        let (_dir, _cfg, mut s) = rule_session("");
        let home = paths::apps_config_home();
        std::fs::create_dir_all(home.join("qt6ct")).unwrap();
        let ct = home.join("qt6ct/qt6ct.conf");
        std::fs::write(
            &ct,
            "[Fonts]\nfixed=\"Mine Mono,11,-1,5,400,0\"\ngeneral=\"Mine Sans,12,-1,5,400,0\"\n",
        )
        .unwrap();
        let fonts = || {
            let f = crate::fonts::read(&home);
            (f.interface.unwrap(), f.mono.unwrap())
        };
        let style = |s: &mut Session, to: &str| {
            s.command("style.set", &json!({ "style": to })).unwrap().unwrap()
        };

        // The opacity follows from the start; the fonts only when asked.
        style(&mut s, "acrylic");
        assert_eq!(s.settings.opacity.value, 0.65);
        assert_eq!((s.settings.bar.opacity, s.settings.acrylic_opacity), (0.65, 0.65));
        assert_eq!(fonts().0.family, "Mine Sans");
        style(&mut s, "neubrutalism");
        assert_eq!((s.settings.opacity.value, s.settings.bar.opacity), (1.0, 1.0));
        assert!(s.settings.opacity.by_style);

        // The style's font for one of the two, at the size it had.
        let pick = json!({
            "interface": fonts().0, "mono": fonts().1, "byStyle": ["interface"],
        });
        s.command("toolkits.fonts", &pick).unwrap();
        assert_eq!((fonts().0.family.as_str(), fonts().0.size), ("MonaspiceAr Nerd Font", 12));
        assert_eq!(fonts().1.family, "Mine Mono");
        style(&mut s, "acrylic");
        assert_eq!((fonts().0.family.as_str(), fonts().0.size), ("0xProto Nerd Font", 12));
        assert_eq!(fonts().1.family, "Mine Mono");

        // FSC's popup takes it too, unless it is in a font of the user's own.
        let fsc = crate::fsc::config_path();
        std::fs::create_dir_all(fsc.parent().unwrap()).unwrap();
        let fsc_font = |s: &mut Session, text: &str, to: &str| {
            std::fs::write(&fsc, text).unwrap();
            s.command("fsc.refresh", &json!({})).unwrap();
            style(s, to);
            let now = std::fs::read_to_string(&fsc).unwrap();
            crate::fsc::config_values(&now).unwrap().get("ui.font").cloned()
        };
        let plain = "[ui]\nstyle = \"acrylic\"\n";
        assert_eq!(fsc_font(&mut s, plain, "neubrutalism"), Some(json!("MonaspiceAr Nerd Font")));
        let own = "[ui]\nstyle = \"neubrutalism\"\nfont = \"Mine Sans\"\n";
        assert_eq!(fsc_font(&mut s, own, "acrylic"), Some(json!("Mine Sans")));

        // Set by hand, both stay through a change of style.
        s.command("bar.set", &json!({ "opacity": 0.8 })).unwrap();
        assert!(!s.settings.opacity.by_style);
        let own = json!({ "interface": { "family": "Mine Sans", "size": 12 }, "mono": fonts().1 });
        s.command("toolkits.fonts", &own).unwrap();
        style(&mut s, "neumorphic");
        assert_eq!((s.settings.opacity.value, s.settings.bar.opacity), (0.8, 0.8));
        assert_eq!(fonts().0.family, "Mine Sans");

        // And the style's again once asked.
        s.command("opacity.set", &json!({ "byStyle": true })).unwrap();
        assert_eq!(s.settings.bar.opacity, 1.0);

        // A ready-made theme brings both, and they come off with it.
        s.command("preset.apply", &json!({ "name": "Neubrutalism" })).unwrap();
        assert_eq!((fonts().0.family.as_str(), fonts().0.size), ("MonaspiceAr Nerd Font", 12));
        assert_eq!((fonts().1.family.as_str(), fonts().1.size), ("MonaspiceAr Nerd Font", 11));
        s.command("preset.undo", &json!({})).unwrap();
        assert_eq!(
            (fonts().0.family.as_str(), fonts().1.family.as_str()),
            ("Mine Sans", "Mine Mono")
        );
        assert!(s.settings.font_by_style.is_empty());
    }

    #[test]
    fn color_choices_merge_and_only_shape_changes_drop_the_build() {
        let mut s = session();
        let job = s.colors_job().0;
        s.set_colors_built(&job, Ok(colors::build(&job, &s.palettes).unwrap()));
        assert!(!s.colors_need_build());

        // Opacity is only used when applying: the build stays.
        s.command("colors.set", &json!({ "opacity": 0.8 })).unwrap();
        assert!(!s.colors_need_build());
        assert_eq!(s.settings.colors.opacity, 0.8);
        assert_eq!(s.settings.colors.source, "scheme:gruvbox-dark", "untouched keys stay");

        s.command("colors.set", &json!({ "source": "scheme:nord" })).unwrap();
        assert!(s.colors_need_build());

        let e = s.command("colors.set", &json!({ "sorce": "x" })).unwrap_err();
        assert!(e.to_string().contains("sorce"));
        let e = s.command("colors.set", &json!({ "contrast": "high" })).unwrap_err();
        assert!(e.to_string().contains("not a valid"), "{e}");
    }

    #[test]
    fn a_build_that_finishes_after_the_choices_changed_is_dropped() {
        let mut s = session();
        let asked = s.colors_job().0;
        s.colors_building = true;
        s.command("colors.set", &json!({ "source": "scheme:nord" })).unwrap();
        s.set_colors_built(&asked, Ok(colors::build(&asked, &s.palettes).unwrap()));
        assert!(!s.colors_building);
        assert!(s.colors_need_build(), "the Gruvbox build must not stand in for Nord");
    }

    #[test]
    fn applying_needs_a_build_and_then_writes_and_remembers_it() {
        let (_dir, _cfg, mut s) = rule_session("-- mine\n");
        // Apply reads the follow snapshot, which other tests write.
        let _lock = colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let e = s.command("colors.apply", &json!({})).unwrap_err();
        assert!(e.to_string().contains("still being built"));
        let asked = s.colors_job().0;
        s.set_colors_built(&asked, Err("no wallpaper".into()));
        assert!(s
            .command("colors.apply", &json!({}))
            .unwrap_err()
            .to_string()
            .contains("no wallpaper"));

        s.set_colors_built(&asked, Ok(colors::build(&asked, &s.palettes).unwrap()));
        let msg = s.command("colors.apply", &json!({})).unwrap().unwrap();
        assert!(msg.contains("Gruvbox Dark"), "{msg}");
        assert_eq!(s.colors_applied.as_ref().unwrap().name, "Gruvbox Dark");
        let view = &s.state()["colors"];
        assert_eq!(view["applied"]["name"], "Gruvbox Dark");
        assert_eq!(view["built"]["ok"], true);
        assert_eq!(view["palettes"][0]["swatch"].as_array().unwrap().len(), 10);
        assert!(view["targets"].as_array().unwrap().iter().any(|t| t["id"] == "hyprland"));
    }

    #[test]
    fn wiring_hyprland_appends_its_line_and_keeps_the_file() {
        let (_dir, cfg, mut s) =
            rule_session("-- mine\nhl.config({ general = { gaps_in = 3 } })\n");
        s.command("colors.wire", &json!({ "id": "hyprland" })).unwrap();
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.starts_with("-- mine\nhl.config("), "{text}");
        assert!(text.trim_end().ends_with("-- hyprcustard colors"), "{text}");
        let again = s.command("colors.wire", &json!({ "id": "hyprland" })).unwrap().unwrap();
        assert!(again.contains("already"));
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), text);
        assert!(s.command("colors.wire", &json!({ "id": "emacs" })).is_err());
    }

    #[test]
    fn wiring_hyprland_comments_out_the_colors_it_takes_over() {
        let mine = "hl.config({\n    general = {\n        gaps_in = 3,\n        col = {\n            \
                    active_border = \"rgba(EBDBB2FF)\",\n            inactive_border = \"rgba(595959aa)\",\n        \
                    },\n    },\n})\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        assert_eq!(s.state()["colors"]["hyprlandOwn"].as_array().unwrap().len(), 2);
        let msg = s.command("colors.wire", &json!({ "id": "hyprland" })).unwrap().unwrap();
        assert!(msg.contains("commented out your own focused border and other borders"), "{msg}");
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(
            text.contains("-- Set by hyprcustard's colors file now:\n            -- active_border"),
            "{text}"
        );
        assert!(text.contains("        gaps_in = 3,\n"), "the rest stays: {text}");
        assert!(text.trim_end().ends_with("-- hyprcustard colors"));
        assert!(s.state()["colors"]["hyprlandOwn"].as_array().unwrap().is_empty());
        let again = s.command("colors.takeHyprland", &json!({})).unwrap().unwrap();
        assert!(again.starts_with("Nothing"), "{again}");
    }

    #[test]
    fn border_colors_set_on_the_look_page_are_flagged() {
        let mut s = session();
        assert!(s.state()["colors"]["hyprlandConflicts"].as_array().unwrap().is_empty());
        s.look.values.insert(
            "general.col.inactive_border".into(),
            LookValue::Gradient { colors: vec!["#ff000000".into()], angle: 0.0 },
        );
        assert_eq!(s.state()["colors"]["hyprlandConflicts"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn following_is_only_for_the_wallpaper_and_needs_the_watcher() {
        let mut s = session();
        let e = s.command("colors.follow", &json!({ "on": true })).unwrap_err();
        assert!(e.to_string().contains("choose The wallpaper"), "{e}");
        s.settings.colors.source = "wallpaper".into();
        // Tests have no custard-watch beside them or on PATH.
        if colors::follow::binary().is_none() {
            let e = s.command("colors.follow", &json!({ "on": true })).unwrap_err();
            assert!(e.to_string().contains("not installed"), "{e}");
        }
    }

    #[test]
    fn the_startup_block_goes_in_and_comes_out_cleanly() {
        let mine = "-- mine\nhl.config({ general = { gaps_in = 3 } })\n";
        let (_dir, cfg, mut s) = rule_session(mine);
        s.set_watch_block(Some(Path::new("/opt/bin/custard-watch"))).unwrap();
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.starts_with(mine));
        assert!(text.contains("hl.exec_cmd(app(\"/opt/bin/custard-watch\"))"), "{text}");
        // Again: replaced in place, not added twice.
        s.set_watch_block(Some(Path::new("/usr/bin/custard-watch"))).unwrap();
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert_eq!(text.matches("hyprland.start").count(), 1);
        assert!(text.contains("/usr/bin/custard-watch"));

        let _lock = colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        s.command("colors.follow", &json!({ "on": false })).unwrap();
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), mine);
        assert!(colors::follow::following().is_none());
    }

    #[test]
    fn applying_something_else_stops_following_and_applying_the_wallpaper_updates_it() {
        let (_dir, cfg, mut s) = rule_session("-- mine\n");
        let _lock = colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let follow =
            colors::ColorSettings { source: "wallpaper".into(), ..colors::ColorSettings::plain() };
        colors::follow::write_snapshot(&follow).unwrap();
        s.set_watch_block(Some(Path::new("/x/custard-watch"))).unwrap();

        // Changing the gap reaches the watcher at once; the page's other
        // choices do not.
        s.command("colors.set", &json!({ "min_minutes": 20, "style": "vibrant" })).unwrap();
        let now = colors::follow::following().unwrap();
        assert_eq!(now.min_minutes, 20);
        assert_eq!(now.style, "tonal-spot");

        let asked = s.colors_job().0;
        s.set_colors_built(&asked, Ok(colors::build(&asked, &s.palettes).unwrap()));
        let msg = s.command("colors.apply", &json!({})).unwrap().unwrap();
        assert!(msg.ends_with("Stopped following the wallpaper"), "{msg}");
        assert!(colors::follow::following().is_none());
        assert!(!std::fs::read_to_string(&cfg).unwrap().contains("custard-watch"));
    }

    fn argv(s: &str) -> Vec<String> {
        s.split(' ').map(String::from).collect()
    }

    fn swaybg_scan(image: &str) -> walls::Scan {
        let procs = vec![(1, argv(&format!("swaybg -o * -i {image} -m fill")))];
        walls::Scan {
            found: colors::wallpaper::Found {
                wallpapers: colors::wallpaper::swaybg_args(&procs[0].1),
                monitors: vec!["DP-1".into()],
                ..Default::default()
            },
            running: vec!["swaybg"],
            services: Vec::new(),
            procs,
        }
    }

    /// The page shows the on-screen preview straight from disk when it is
    /// there, rather than waiting for one to be made again.
    #[test]
    fn the_wallpaper_on_screen_says_whether_its_preview_is_made() {
        let mut s = session();
        let dir = tempfile::tempdir().unwrap();
        let png = dir.path().join("on-screen.png");
        std::fs::write(&png, b"x").unwrap();
        s.set_wall_scan(swaybg_scan(&png.to_string_lossy()));
        let shown = |s: &Session| s.state()["wallpaper"]["monitors"][0]["wallpaper"].clone();
        assert_eq!(shown(&s)["file"], json!(png));
        assert_eq!(shown(&s)["ready"], false);

        let thumb = walls::thumbs::path_for(&png).unwrap();
        assert_eq!(shown(&s)["thumb"], json!(thumb));
        std::fs::create_dir_all(thumb.parent().unwrap()).unwrap();
        std::fs::write(&thumb, b"jpg").unwrap();
        assert_eq!(shown(&s)["ready"], true);
        std::fs::remove_file(&thumb).unwrap();
    }

    /// Seen once, the user's mpvpaper options outlast another program
    /// taking over; one hyprcustard started with its own does not replace
    /// them.
    #[test]
    fn the_users_mpvpaper_is_remembered() {
        let mut s = session();
        let theirs = argv("mpvpaper -p -a FULL -o no-audio ALL /w/clips/");
        let scan_of = |argv: Vec<String>| walls::Scan {
            procs: vec![(4, argv)],
            running: vec!["mpvpaper"],
            ..swaybg_scan("/cur.png")
        };
        s.set_wall_scan(scan_of(theirs.clone()));
        assert_eq!(s.settings.wallpaper.mpvpaper, theirs);

        let ours: Vec<String> =
            ["mpvpaper", "-p", "-o", "no-audio loop panscan=1.0", "ALL", "/a.png"]
                .map(String::from)
                .to_vec();
        s.set_wall_scan(scan_of(ours));
        assert_eq!(s.settings.wallpaper.mpvpaper, theirs, "not replaced by hyprcustard's own");
        s.set_wall_scan(swaybg_scan("/cur.png"));
        assert_eq!(s.settings.wallpaper.mpvpaper, theirs, "kept while swaybg runs");
    }

    /// Turning the recolor switch on reads the wallpaper already up, with
    /// nothing put up again and the login line left alone.
    #[test]
    fn colors_alone_are_read_from_the_wallpaper_on_screen() {
        let _lock = colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = session();
        s.set_wall_scan(swaybg_scan("/cur.png"));
        let job = s.wall_job(&json!({ "colorsOnly": true })).unwrap();
        assert!(job.steps.is_empty());
        assert_eq!(job.program, "swaybg");
        assert_eq!(job.recolor.as_ref().unwrap().source, "wallpaper");
        assert!(s.wall_job(&json!({ "colorsOnly": true })).is_err(), "one at a time");
        let out = WallOutcome {
            result: Ok(()),
            scan: swaybg_scan("/cur.png"),
            colors: Some(Err("no frame".into())),
        };
        let e = s.wall_done(&job, out).unwrap_err().to_string();
        assert!(e.contains("not changed") && e.contains("no frame"), "{e}");
        assert!(!s.state()["wallpaper"]["busy"].as_bool().unwrap());
    }

    #[test]
    fn wallpaper_choices_merge_and_folders_are_added_and_hidden() {
        let mut s = session();
        s.command("wallpaper.set", &json!({ "fit": "fit", "program": "swaybg" })).unwrap();
        assert_eq!(s.settings.wallpaper.fit, "fit");
        assert_eq!(s.state()["wallpaper"]["using"]["id"], "swaybg");
        assert!(s.command("wallpaper.set", &json!({ "folders": [] })).is_err());

        // mpvpaper's timer and shuffle merge, and the page sees them.
        assert_eq!(s.state()["wallpaper"]["mpv"]["changeEvery"], 0);
        s.command("wallpaper.set", &json!({ "mpv": { "change_every": 90 } })).unwrap();
        s.command("wallpaper.set", &json!({ "mpv": { "shuffle": true } })).unwrap();
        assert_eq!(s.settings.wallpaper.mpv.change_every, Some(90));
        assert_eq!(
            s.state()["wallpaper"]["mpv"],
            json!({ "changeEvery": 90, "shuffle": true, "hwdec": true })
        );
        s.command("wallpaper.set", &json!({ "mpv": { "hwdec": false } })).unwrap();
        assert_eq!(s.settings.wallpaper.mpv.shuffle, Some(true));
        assert_eq!(s.state()["wallpaper"]["mpv"]["hwdec"], false);
        assert!(s.command("wallpaper.set", &json!({ "mpv": { "change_every": -1 } })).is_err());

        let dir = tempfile::tempdir().unwrap();
        let found = dir.path().join("found");
        let added = dir.path().join("added");
        std::fs::create_dir_all(&found).unwrap();
        std::fs::create_dir_all(&added).unwrap();
        let mut scan = swaybg_scan(&found.join("a.png").to_string_lossy());
        scan.found.wallpapers[0].path = found.join("a.png");
        s.set_wall_scan(scan);
        let listed = |s: &Session| -> Vec<(String, bool)> {
            s.state()["wallpaper"]["folders"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|f| f["path"].as_str().unwrap().starts_with(&*dir.path().to_string_lossy()))
                .map(|f| (f["path"].as_str().unwrap().to_string(), f["found"].as_bool().unwrap()))
                .collect()
        };
        let url = format!("file://{}", added.display());
        let msg = s.command("wallpaper.addFolder", &json!({ "path": url })).unwrap().unwrap();
        assert!(msg.contains("no images or videos yet"), "{msg}");
        assert_eq!(listed(&s).len(), 2);
        assert!(listed(&s)[0].1 && !listed(&s)[1].1);

        // One already on the list, or inside one, says so and adds nothing.
        let msg = s.command("wallpaper.addFolder", &json!({ "path": added })).unwrap().unwrap();
        assert!(msg.contains("already on the list"), "{msg}");
        let inner = found.join("large");
        std::fs::create_dir_all(&inner).unwrap();
        let msg = s.command("wallpaper.addFolder", &json!({ "path": inner })).unwrap().unwrap();
        assert!(msg.contains("is inside") && msg.contains("so its wallpapers show there"), "{msg}");
        assert_eq!(s.settings.wallpaper.folders.len(), 1);

        s.command("wallpaper.removeFolder", &json!({ "path": added })).unwrap();
        s.command("wallpaper.removeFolder", &json!({ "path": found })).unwrap();
        assert!(listed(&s).is_empty());
        assert_eq!(s.settings.wallpaper.hidden.len(), 1, "the found one is hidden");
        s.command("wallpaper.addFolder", &json!({ "path": found })).unwrap();
        assert!(s.settings.wallpaper.hidden.is_empty() && s.settings.wallpaper.folders.is_empty());
        assert!(s.command("wallpaper.addFolder", &json!({ "path": "/no/such" })).is_err());
    }

    #[test]
    fn keeping_a_wallpaper_at_login_follows_each_pick_and_gives_back() {
        let _lock = colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = colors::follow::clear_snapshot();
        let mine =
            "hl.on(\"hyprland.start\", function()\n    hl.exec_cmd(\"swaybg -i /old.png\")\nend)\n";
        let (dir, cfg, mut s) = rule_session(mine);
        let png = dir.path().join("new.png");
        std::fs::write(&png, b"x").unwrap();

        // Not handed over: a pick says the old one comes back at login.
        s.set_wall_scan(swaybg_scan("/cur.png"));
        s.settings.wallpaper.program = "swaybg".into();
        let job = s.wall_job(&json!({ "path": png, "monitor": "" })).unwrap();
        assert_eq!(job.program, "swaybg");
        assert!(job.recolor.is_none());
        assert!(s.state()["wallpaper"]["busy"].as_bool().unwrap());
        assert!(s.wall_job(&json!({ "path": png })).is_err(), "one at a time");
        let out = WallOutcome { result: Ok(()), scan: swaybg_scan("/cur.png"), colors: None };
        let msg = s.wall_done(&job, out).unwrap().unwrap();
        assert!(msg.contains("still starts the old one"), "{msg}");
        let lines = s.state()["wallpaper"]["startup"]["lines"].clone();
        assert_eq!(lines[0]["number"], 2);

        s.command("wallpaper.keepAtLogin", &json!({})).unwrap();
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.contains("hl.exec_cmd(app(\"swaybg -o '*' -i /cur.png -m fill\"))"), "{text}");
        assert!(
            text.contains(&format!("{}hl.exec_cmd(\"swaybg -i /old.png", walls::startup::MOVED))
        );
        assert!(s.state()["wallpaper"]["startup"]["managed"].as_bool().unwrap());

        // Handed over: each pick rewrites the block.
        let job = s.wall_job(&json!({ "path": png })).unwrap();
        let shown = png.to_string_lossy().into_owned();
        let out = WallOutcome { result: Ok(()), scan: swaybg_scan(&shown), colors: None };
        let msg = s.wall_done(&job, out).unwrap().unwrap();
        assert!(!msg.contains("old one"), "{msg}");
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.contains(&format!("-i {shown} -m fill")) && !text.contains("/cur.png"));

        // A failure leaves the block alone and says why.
        let job = s.wall_job(&json!({ "path": png })).unwrap();
        let out = WallOutcome {
            result: Err("swaybg stopped as soon as it started".into()),
            scan: swaybg_scan("/other.png"),
            colors: None,
        };
        assert!(s.wall_done(&job, out).is_err());
        assert!(!s.wall_busy);
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), text);

        s.command("wallpaper.giveBack", &json!({})).unwrap();
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), mine);
    }

    #[test]
    fn a_pick_recolors_without_touching_the_colors_page_or_what_is_followed() {
        let _lock = colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = colors::follow::clear_snapshot();
        let (dir, _cfg, mut s) = rule_session("-- mine\n");
        let png = dir.path().join("new.png");
        std::fs::write(&png, b"x").unwrap();
        s.set_wall_scan(swaybg_scan("/cur.png"));
        s.settings.wallpaper.program = "swaybg".into();
        s.settings.colors.source = "scheme:nord".into();
        s.settings.colors.style = "vibrant".into();

        // Not asked for: nothing to read.
        let job = s.wall_job(&json!({ "path": png })).unwrap();
        assert!(job.recolor.is_none());
        s.wall_done(&job, WallOutcome { result: Ok(()), scan: swaybg_scan("/x"), colors: None })
            .unwrap();

        // Asked for here: the page's choices, read from the wallpaper.
        s.settings.wallpaper.recolor = true;
        let job = s.wall_job(&json!({ "path": png })).unwrap();
        let asked = job.recolor.clone().unwrap();
        assert_eq!((asked.source.as_str(), asked.style.as_str()), ("wallpaper", "vibrant"));
        let seed = colors::ColorSettings { source: "color:#88d0ec".into(), ..asked.clone() };
        let built = colors::build(&seed, &s.palettes).unwrap();
        let out =
            WallOutcome { result: Ok(()), scan: swaybg_scan("/cur.png"), colors: Some(Ok(built)) };
        let msg = s.wall_done(&job, out).unwrap().unwrap();
        assert!(msg.contains("is up") && msg.contains("#88d0ec"), "{msg}");
        assert_eq!(colors::current().unwrap().name, "#88d0ec");
        assert_eq!(s.settings.colors.source, "scheme:nord", "the page is left alone");

        // Following: the followed choices win over the page's untried ones,
        // and the snapshot is not rewritten.
        let followed = colors::ColorSettings {
            source: "wallpaper".into(),
            style: "tonal-spot".into(),
            ..Default::default()
        };
        colors::follow::write_snapshot(&followed).unwrap();
        let job = s.wall_job(&json!({ "path": png })).unwrap();
        assert_eq!(job.recolor.as_ref().unwrap().style, "tonal-spot");
        let built = colors::build(
            &colors::ColorSettings { source: "color:#c02020".into(), ..followed.clone() },
            &s.palettes,
        )
        .unwrap();
        let out =
            WallOutcome { result: Ok(()), scan: swaybg_scan("/cur.png"), colors: Some(Ok(built)) };
        s.wall_done(&job, out).unwrap();
        assert_eq!(colors::current().unwrap().name, "#c02020");
        assert_eq!(colors::follow::following().unwrap(), followed);
        assert_eq!(s.settings.colors.style, "vibrant");
        colors::follow::clear_snapshot().unwrap();
    }

    /// A theme changes the parts picked, and the way back puts each of
    /// them as it was, unsaved edits included.
    #[test]
    fn a_theme_goes_on_by_parts_and_comes_off_whole() {
        let _lock = colors::follow::SNAPSHOT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (_dir, _cfg, mut s) = rule_session("");
        let home = paths::apps_config_home();
        tt_look(&home, "neumorphic");
        s.command("look.set", &json!({ "key": "decoration.rounding", "value": 5 })).unwrap();
        s.command("opacity.set", &json!({ "sync": true, "value": 0.9 })).unwrap();
        let (look, settings) = (s.look.clone(), s.settings.clone());
        assert!(s.command("preset.undo", &json!({})).is_err(), "nothing to put back yet");

        let parts = s.preset_parts(&json!({ "name": "Frosted acrylic" })).unwrap();
        let ids: Vec<&str> =
            parts.as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["look", "style", "fonts", "opacity", "titlebars"]);
        assert_eq!(parts[1]["detail"], "Frosted acrylic");
        assert_eq!(parts[2]["detail"], "0xProto Nerd Font, the style's");
        assert_eq!(parts[3]["detail"], "65% everywhere, the style's");

        // Only the style: nothing else moves.
        let apply = |parts: Value| json!({ "name": "Frosted acrylic", "parts": parts });
        s.command("preset.apply", &apply(json!(["style"]))).unwrap();
        assert_eq!(s.settings.style, "acrylic");
        assert_eq!(crate::toolkit_themes::custard_look(&home).look, "acrylic");
        assert_eq!(s.look, look);
        assert_eq!(s.settings.opacity, settings.opacity);
        s.command("preset.undo", &json!({})).unwrap();
        assert_eq!(s.settings.style, "neumorphic");
        assert_eq!(crate::toolkit_themes::custard_look(&home).look, "neumorphic");

        // All of it, then back.
        s.command("preset.apply", &json!({ "name": "Frosted acrylic" })).unwrap();
        assert_ne!(s.look, look);
        assert_eq!(s.settings.opacity.value, 0.65);
        assert_eq!(s.settings.bar.opacity, 0.65);
        assert_eq!(s.state()["beforeTheme"]["theme"], "Frosted acrylic");
        s.command("preset.undo", &json!({})).unwrap();
        assert_eq!(s.look, look);
        assert_eq!(s.settings.opacity, settings.opacity);
        assert_eq!(s.settings.bar, settings.bar);
        assert_eq!(s.settings.style, settings.style);
        assert_eq!(s.settings.caret, settings.caret);
        assert_eq!(s.state()["beforeTheme"], Value::Null);
        assert!(themes::read_before().is_none());

        assert!(s.command("preset.apply", &apply(json!(["nope"]))).is_err());
        assert!(s.command("preset.apply", &apply(json!([]))).is_err());
    }

    /// The way back outlives the window.
    #[test]
    fn a_theme_comes_off_after_the_app_was_closed() {
        let (_dir, _cfg, mut s) = rule_session("");
        s.command("look.set", &json!({ "key": "decoration.rounding", "value": 5 })).unwrap();
        s.command("preset.apply", &json!({ "name": "Neubrutalism" })).unwrap();
        s.before_theme = themes::read_before();
        s.command("preset.undo", &json!({})).unwrap();
        assert_eq!(s.settings.style, "neumorphic");
        assert_eq!(s.look.values["decoration.rounding"], LookValue::Int(5));
    }

    /// What a theme names and this machine lacks is said, and the rest goes
    /// on.
    #[test]
    fn a_theme_with_missing_pieces_goes_on_without_them() {
        let (_dir, _cfg, mut s) = rule_session("");
        let mut p = preset::Preset::empty("From afar", "");
        p.style = Some(preset::ThemeStyle { style: "neubrutalism".into(), caret: false });
        let font = |f: &str| crate::fonts::Font { family: f.into(), size: 10 };
        p.fonts = Some(preset::ThemeFonts {
            interface: font("Missing Sans"),
            mono: font("Missing Mono"),
            by_style: Vec::new(),
        });
        p.icons = Some(preset::ThemeIcons { icons: Some("Nowhere".into()), ..Default::default() });
        p.bar =
            Some([("height".to_string(), json!(40)), ("terminal".into(), json!("evil"))].into());
        s.presets.push(preset::Entry { preset: p, path: None });
        let parts = s.preset_parts(&json!({ "name": "From afar" })).unwrap();
        let cannot = |id: &str| {
            let all = parts.as_array().unwrap();
            all.iter().find(|p| p["id"] == id).unwrap()["cannot"].as_str().unwrap().to_string()
        };
        assert!(cannot("fonts").contains("not installed") && cannot("style").is_empty());
        let msg = s.command("preset.apply", &json!({ "name": "From afar" })).unwrap().unwrap();
        assert_eq!(s.settings.style, "neubrutalism");
        for said in ["Missing Sans", "Missing Mono", "Nowhere", "the bar's layout"] {
            assert!(msg.contains(said), "{said}: {msg}");
        }
        assert_eq!(s.settings.bar.terminal, "", "never a command");
    }

    /// A style reaches the parts that follow it, and leaves the others.
    #[test]
    fn one_style_reaches_everything_that_follows_it() {
        let (_dir, _cfg, mut s) = rule_session("");
        let home = paths::apps_config_home();
        let fsc = crate::fsc::config_path();
        std::fs::create_dir_all(fsc.parent().unwrap()).unwrap();
        std::fs::write(&fsc, "# mine\n[ui]\nwidth = 700\n").unwrap();
        s.command("fsc.refresh", &json!({})).unwrap();
        tt_look(&home, "neumorphic");
        let part = |s: &Session, id: &str| {
            let view = s.state()["style"]["parts"].clone();
            view.as_array().unwrap().iter().find(|p| p["id"] == id).cloned().unwrap()
        };
        let qt = || crate::toolkit_themes::custard_look(&home).look;

        // An FSC with no style chosen follows, and so does Qt in the same one.
        assert_eq!(part(&s, "fsc")["follows"], true);
        assert_eq!(part(&s, "fsc")["value"], "Not chosen yet");
        s.command("style.set", &json!({ "style": "acrylic" })).unwrap();
        assert_eq!(s.settings.style, "acrylic");
        assert_eq!(qt(), "acrylic");
        let text = std::fs::read_to_string(&fsc).unwrap();
        assert!(text.starts_with("# mine\n") && text.contains("width = 700"), "{text}");
        assert!(text.contains("style = \"acrylic\""), "{text}");
        assert!(text.contains("opacity = 0.65"), "the style's: {text}");
        // Its opacity is not what this is about from here on.
        s.settings.opacity.sync = false;

        // One given another style on its own page is left alone after.
        s.command("toolkits.custardLook", &json!({ "look": "neubrutalism" })).unwrap();
        assert_eq!(part(&s, "qt")["follows"], false);
        // Also when the desktop passes over its style on the way to another.
        for style in ["neubrutalism", "neumorphic", "acrylic"] {
            s.command("style.set", &json!({ "style": style })).unwrap();
            assert_eq!(qt(), "neubrutalism");
            assert_eq!(part(&s, "qt")["follows"], false);
        }
        // And so is one told to keep what it has, though it matches.
        s.command("style.set", &json!({ "follow": { "fsc": false } })).unwrap();
        let mut settings = serde_json::to_value(&s.settings).unwrap();
        settings["style"] = json!("neumorphic");
        s.command("settings.update", &json!({ "settings": settings })).unwrap();
        assert_eq!(qt(), "neubrutalism");
        assert_eq!(std::fs::read_to_string(&fsc).unwrap(), text);

        // Asked back, both take it at once, and move with it again.
        s.command("style.set", &json!({ "follow": { "fsc": true, "qt": true } })).unwrap();
        assert_eq!(qt(), "neumorphic");
        s.command("style.set", &json!({ "style": "neubrutalism" })).unwrap();
        assert_eq!(qt(), "neubrutalism");
        assert!(std::fs::read_to_string(&fsc).unwrap().contains("style = \"neubrutalism\""));
        assert!(s.command("style.set", &json!({ "style": "nope" })).is_err());
    }

    /// A part not installed yet gets nothing from a style change, and its
    /// default falling behind must not make it one with its own style.
    #[test]
    fn a_part_not_here_yet_still_follows_when_it_comes() {
        let (_dir, _cfg, mut s) = rule_session("");
        let home = paths::apps_config_home();
        assert!(!crate::toolkit_themes::custard_conf(&home).is_file());
        s.desk.qt_custard = false;
        for style in ["acrylic", "neubrutalism", "neumorphic"] {
            s.command("style.set", &json!({ "style": style })).unwrap();
        }
        assert!(!s.settings.style_own.iter().any(|o| o == "qt"), "{:?}", s.settings.style_own);
        // Installed now: Qt takes the next style.
        tt_look(&home, "neumorphic");
        s.command("style.set", &json!({ "style": "acrylic" })).unwrap();
        assert_eq!(crate::toolkit_themes::custard_look(&home).look, "acrylic");
    }

    fn tt_look(home: &Path, look: &str) {
        use crate::toolkit_themes::{custard_look, set_custard_look};
        let mut now = custard_look(home);
        now.look = look.into();
        set_custard_look(home, &now, 0).unwrap();
        assert!(crate::toolkit_themes::custard_conf(home).is_file());
    }

    #[test]
    fn the_color_defaults_come_back_and_leave_the_desktops_own_alone() {
        let mut s = session();
        s.settings.opacity.sync = false;
        s.command("colors.set", &json!({ "hue_nudge": -40.0, "opacity": 0.6 })).unwrap();
        s.settings.colors.off = vec!["kitty".into()];
        s.command("colors.defaults", &json!({})).unwrap();
        let want =
            colors::ColorSettings { opacity: 0.6, off: vec!["kitty".into()], ..Default::default() };
        assert_eq!(s.settings.colors, want);
        assert_eq!(want.source, "wallpaper");
    }
}
