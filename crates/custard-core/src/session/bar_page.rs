//! The Bar page's half of the session: hyprcustard's own Quickshell bar.
//!
//! Its choices save at once: into the app's settings, and into the bar's
//! `bar.json`, which a running bar follows without restarting. What depends
//! on the machine (fonts, a mixer, monitors, whether Quickshell is there)
//! starts processes to find out, so it is read when the page asks.

use serde_json::{json, Value};

use super::Session;
use crate::error::{Error, Result};
use crate::look::LookValue;
use crate::{bar, bar_keys, colors, hyprctl, notify, paths, rules};

/// The layer namespace the bar's notification popups and list use.
const NOTIFY_LAYER: &str = "notifications";
/// The layer namespace of the bar, its launcher and its power menu.
const BAR_LAYER: &str = "quickshell";

/// Whether a layer is blurred, and its popups too.
#[derive(Debug, Default, serde::Serialize)]
pub(super) struct LayerBlur {
    pub blurred: bool,
    popups: bool,
    /// The highest `ignore_alpha` of the rules that blur it.
    pub ignore: f64,
    /// That is at or above the layer's own opacity, so Hyprland skips it
    /// and nothing shows blurred.
    pub hidden: bool,
    /// And a rule of the user's own, in hyprland.lua, is one that does.
    pub theirs: bool,
}

/// The `ignore_alpha` a blur rule for the bar gets: below the sheets' own
/// opacity, so they blur and the clear room around them does not. Their
/// shadows are kept out by the bar itself, which names its sheets as the
/// region to blur (`BlurArea.qml`) once it knows a rule blurs it.
fn blur_ignore(opacity: f64) -> f64 {
    ((opacity - 0.1).clamp(0.0, 0.79) * 100.0).round() / 100.0
}

/// Whether a rule skipping pixels at or below `ignore` skips sheets drawn at
/// `opacity`, compared in hundredths as both are set.
pub(super) fn blur_hides(ignore: f64, opacity: f64) -> bool {
    (ignore * 100.0).round() >= (opacity * 100.0).round()
}

/// A rule's `ignore_alpha`, 0 when it has none.
fn ignore_alpha(rule: &rules::Rule) -> f64 {
    match rule.effects.get("ignore_alpha") {
        Some(LookValue::Float(f)) => *f,
        Some(LookValue::Int(i)) => *i as f64,
        _ => 0.0,
    }
}

/// What the page last found about the machine.
#[derive(Debug, Clone, Default)]
pub(super) struct BarScan {
    pub machine: bar::Machine,
    pub monitors: Vec<String>,
    /// Who serves notifications, and the other daemons running.
    pub serving: notify::Serving,
    pub others: Vec<String>,
}

impl Session {
    pub(super) fn bar_command(&mut self, name: &str, payload: &Value) -> Result<Option<String>> {
        let home = paths::apps_config_home();
        match name {
            "bar.refresh" => {
                self.desk.bar_scan = Some(BarScan {
                    machine: bar::Machine::detect(),
                    monitors: if cfg!(test) {
                        Vec::new()
                    } else {
                        hyprctl::monitors()
                            .map(|ms| ms.into_iter().map(|m| m.name).collect())
                            .unwrap_or_default()
                    },
                    serving: notify::serving(),
                    others: if cfg!(test) { Vec::new() } else { notify::running() },
                });
                Ok(None)
            }
            "bar.notifyHandOver" => {
                let path = self.settings.resolved_config_path();
                let text =
                    if path.exists() { paths::read_to_string(&path)? } else { String::new() };
                let next = notify::hand_over(&text)?;
                let others = self.edit_others(notify::take_lines)?;
                let moved = notify::moved_lines(&next).len() - notify::moved_lines(&text).len()
                    + others
                        .iter()
                        .map(|(p, n)| {
                            notify::moved_lines(n).len() - notify::moved_lines(&p.text).len()
                        })
                        .sum::<usize>();
                self.write_split(&path, &text, &next, &others)?;
                let stopped = if cfg!(test) { Vec::new() } else { notify::stop_others() };
                self.rescan_serving();
                let lines = match moved {
                    0 => String::new(),
                    1 => "Its start line in your config is commented out. ".to_string(),
                    n => format!("{n} start lines in your config are commented out. "),
                };
                Ok(Some(match stopped.as_slice() {
                    [] => format!("{lines}The bar shows notifications now"),
                    names => format!(
                        "{lines}{} stopped, and the bar shows notifications now",
                        names.join(" and ")
                    ),
                }))
            }
            "bar.notifyGiveBack" => {
                let path = self.settings.resolved_config_path();
                let text = paths::read_to_string(&path)?;
                let tree = crate::config_tree::read(&path);
                let mut daemons: Vec<&str> = tree
                    .parts
                    .iter()
                    .flat_map(|p| notify::moved_lines(&p.text))
                    .filter_map(|l| notify::daemon_of(&l.text))
                    .collect();
                daemons.dedup();
                let next = notify::give_back(&text);
                let others = self.edit_others(|t, _| Ok(notify::give_back(t)))?;
                self.write_split(&path, &text, &next, &others)?;
                // Started again now only when the bar no longer serves; while
                // it does, the daemon would only wait behind it.
                let mut started = Vec::new();
                if !self.settings.bar.notifications && !cfg!(test) {
                    for d in daemons {
                        if crate::procs::named(d).is_empty() && notify::start(d).is_ok() {
                            started.push(d);
                        }
                    }
                }
                self.rescan_serving();
                Ok(Some(match started.as_slice() {
                    [] => "Your notification daemon's start line is back as it was".into(),
                    names => format!(
                        "Your start line is back as it was, and {} is running again",
                        names.join(" and ")
                    ),
                }))
            }
            "bar.blurLayer" => self.blur_layer(payload),
            "bar.matchBlur" => self.match_blur(payload),
            "bar.notifyExample" => {
                self.bar_ready()?;
                let sent = notify::example(payload.get("n").and_then(Value::as_u64).unwrap_or(0))?;
                Ok(Some(sent))
            }
            "bar.notifyTrySound" => {
                let machine = self.bar_machine();
                let Some(player) = machine.sound_player else {
                    return Err(Error::other(
                        "Nothing here can play it: install pipewire (pw-play) or libpulse (paplay)",
                    ));
                };
                let file = bar::dir(&home).join(bar::NOTIFY_SOUND);
                if !file.exists() {
                    return Err(Error::other("Set the bar up first; the sound comes with it"));
                }
                if !cfg!(test) {
                    let mut child = std::process::Command::new(&player)
                        .arg(&file)
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                        .map_err(|e| Error::other(format!("could not run {player}: {e}")))?;
                    // Reaped when it ends, so it leaves no zombie behind.
                    std::thread::spawn(move || child.wait());
                }
                Ok(None)
            }
            "bar.set" => self.set_bar_choices(payload),
            "bar.install" => {
                let scheme = colors::current().map(Ok).unwrap_or_else(|| {
                    colors::build(&colors::ColorSettings::plain(), &colors::named::builtins())
                        .map(|b| b.scheme)
                })?;
                bar::install(&home, &self.bar_drawn(), &self.bar_machine(), &scheme)?;
                Ok(Some(format!(
                    "The bar is set up in {}. Start it now, or have it start at login",
                    paths::contract(&bar::dir(&home))
                )))
            }
            "bar.start" | "bar.stop" | "bar.restart" | "bar.remove" => {
                // The window runs these on a thread (bar_control, then
                // bar_control_done); here they run in one go.
                let job = self.bar_control(name)?;
                let outcome = job.run();
                self.bar_control_done(&job, outcome)
            }
            "bar.login" => {
                let on = payload.get("on").and_then(Value::as_bool).unwrap_or(true);
                let path = self.settings.resolved_config_path();
                let text =
                    if path.exists() { paths::read_to_string(&path)? } else { String::new() };
                if on {
                    let program = self.bar_program()?;
                    self.bar_ready()?;
                    let next = bar::add_block(&text, &bar::start_command(&program, &home))?;
                    self.write_config_text(&path, &text, &next)?;
                    let others = self.count_anywhere(bar::user_lines);
                    Ok(Some(if others > 0 {
                        format!(
                            "The bar starts at login, from {}. Your config still starts \
                             another bar too",
                            paths::contract(&path)
                        )
                    } else {
                        format!("The bar starts at login, from {}", paths::contract(&path))
                    }))
                } else {
                    let moved = self.count_anywhere(bar::moved_lines);
                    let next = bar::give_back(&text)?;
                    let others = self.edit_others(|t, _| bar::give_back(t))?;
                    self.write_split(&path, &text, &next, &others)?;
                    Ok(Some(match moved {
                        0 => "The bar no longer starts at login".into(),
                        1 => "The bar no longer starts at login, and your own line is back".into(),
                        n => format!(
                            "The bar no longer starts at login, and your {n} lines are back"
                        ),
                    }))
                }
            }
            "bar.handOver" => {
                let program = self.bar_program()?;
                self.bar_ready()?;
                let path = self.settings.resolved_config_path();
                let text = paths::read_to_string(&path)?;
                let next = bar::hand_over(&text, &bar::start_command(&program, &home))?;
                let others = self.edit_others(bar::take_lines)?;
                let before = self.count_anywhere(bar::moved_lines);
                self.write_split(&path, &text, &next, &others)?;
                let moved = self.count_anywhere(bar::moved_lines) - before;
                Ok(Some(format!(
                    "{moved} {} in your config {} commented out, and the bar starts at login in {}. \
                     Give {} back restores {}. The other bar is still running until you log \
                     in again or stop it",
                    if moved == 1 { "line" } else { "lines" },
                    if moved == 1 { "is" } else { "are" },
                    if moved == 1 { "its place" } else { "their place" },
                    if moved == 1 { "it" } else { "them" },
                    if moved == 1 { "it" } else { "them" },
                )))
            }
            "bar.keys" => {
                let kind = payload
                    .get("kind")
                    .and_then(Value::as_str)
                    .and_then(bar_keys::Kind::from_id)
                    .ok_or_else(|| Error::other("bar.keys takes kind: launcher or power"))?;
                let on = payload.get("on").and_then(Value::as_bool).unwrap_or(true);
                let program = self.bar_program()?;
                self.bar_ready()?;
                let path = self.settings.resolved_config_path();
                let text = paths::read_to_string(&path)?;
                // In every file the config loads, each file's keys bound
                // again at the end of that file, where its names are in
                // scope.
                let tree = crate::config_tree::read(&path);
                let parts: Vec<(&str, &str)> = std::iter::once(("", text.as_str()))
                    .chain(tree.others().iter().map(|p| (p.name.as_str(), p.text.as_str())))
                    .collect();
                let mut new = if on {
                    bar_keys::hand_over_files(&parts, kind, &program, &home)?
                } else {
                    bar_keys::give_back_files(&parts, kind, &program, &home)?
                }
                .into_iter();
                let next = new.next().unwrap_or_else(|| text.clone());
                let others: Vec<(crate::config_tree::Part, String)> = tree
                    .others()
                    .iter()
                    .zip(new)
                    .filter(|(p, n)| *n != p.text)
                    .map(|(p, n)| (p.clone(), n))
                    .collect();
                let place =
                    if others.is_empty() { paths::contract(&path) } else { "your config".into() };
                self.write_split(&path, &text, &next, &others)?;
                let what = match kind {
                    bar_keys::Kind::Launcher => "launcher",
                    bar_keys::Kind::Power => "power menu",
                };
                Ok(Some(if on {
                    format!(
                        "The key now opens the bar's {what}, and still runs your old command \
                         while the bar is not running. Your line in {place} is commented out"
                    )
                } else {
                    format!("Your {what} key is back as it was")
                }))
            }
            other => Err(Error::other(format!("unknown command `{other}`"))),
        }
    }

    /// Start, stop, restart or remove the bar: `bar.start` and so on. What
    /// waits on Quickshell is in the returned [`bar::Control`], to run off
    /// the window's thread; [`Session::bar_control_done`] finishes.
    pub fn bar_control(&mut self, name: &str) -> Result<bar::Control> {
        let op = name.trim_start_matches("bar.");
        if let Some(busy) = &self.bar_busy {
            return Err(Error::other(format!(
                "Still waiting for the bar to {busy}; try again in a moment"
            )));
        }
        let program = match op {
            "start" | "restart" => {
                let p = self.bar_program()?;
                self.bar_ready()?;
                p
            }
            "stop" | "remove" => bar::program().unwrap_or_default(),
            other => return Err(Error::other(format!("unknown command `bar.{other}`"))),
        };
        self.bar_busy = Some(op.to_string());
        Ok(bar::Control { op: op.to_string(), program, config_home: paths::apps_config_home() })
    }

    /// Take a [`bar::Control`]'s outcome: the page shows what is true now,
    /// and Remove, once the bar has stopped, takes out its start and files.
    pub fn bar_control_done(
        &mut self,
        job: &bar::Control,
        outcome: Result<String>,
    ) -> Result<Option<String>> {
        self.bar_busy = None;
        let done = outcome.and_then(|msg| {
            if job.op != "remove" {
                return Ok(msg);
            }
            let home = paths::apps_config_home();
            let path = self.settings.resolved_config_path();
            if path.exists() {
                let text = paths::read_to_string(&path)?;
                let next = bar_keys::give_back_all(&bar::give_back(&text)?)?;
                // Its keys are bound again in the file each was in.
                let others =
                    self.edit_others(|t, _| bar_keys::give_back_all(&bar::give_back(t)?))?;
                self.write_split(&path, &text, &next, &others)?;
            }
            bar::uninstall(&home)?;
            Ok(format!(
                "Removed the bar from {}, and its start and keys from your config. Its \
                 settings are kept, should you set it up again",
                paths::contract(&bar::dir(&home))
            ))
        });
        self.refresh_desk();
        done.map(Some)
    }

    /// Quickshell's program, or why the bar cannot run.
    fn bar_program(&self) -> Result<std::path::PathBuf> {
        if cfg!(test) {
            return Ok(std::path::PathBuf::from("/usr/bin/qs"));
        }
        bar::program().ok_or_else(|| {
            Error::other(
                "Quickshell is not installed. Install the quickshell package with your \
                 package manager, then come back to this page",
            )
        })
    }

    /// Refused until the bar's files are there.
    fn bar_ready(&self) -> Result<()> {
        if bar::installed(&paths::apps_config_home()) {
            Ok(())
        } else {
            Err(Error::other("Set the bar up first"))
        }
    }

    /// Whether a rule that is on, the app's or the user's own, blurs behind
    /// layer surfaces named `namespace`, and whether one blurs their popups
    /// too. A rule of theirs the app cannot read counts when it names the
    /// layer and blur, so no duplicate is offered.
    fn layer_blur(&self, namespace: &str) -> LayerBlur {
        self.layer_blur_at(namespace, self.settings.bar.opacity)
    }

    /// [`Self::layer_blur`], for a layer drawn as faintly as `opacity`.
    pub(super) fn layer_blur_at(&self, namespace: &str, opacity: f64) -> LayerBlur {
        let theirs = self.hand_rules.iter().filter(|h| !self.is_moving(&h.text));
        let mut out = LayerBlur::default();
        let own = self.look.rules.iter().map(|r| (r, false));
        for (r, hand) in
            own.chain(theirs.clone().filter_map(|h| h.rule.as_ref()).map(|r| (r, true)))
        {
            if rules::blurs_layer(r, namespace) {
                out.blurred = true;
                out.popups |= r.effects.get("blur_popups") == Some(&LookValue::Bool(true));
                let ignore = ignore_alpha(r);
                out.ignore = out.ignore.max(ignore);
                if blur_hides(ignore, opacity) {
                    out.hidden = true;
                    out.theirs |= hand;
                }
            }
        }
        for h in theirs.filter(|h| h.rule.is_none() && h.kind == rules::RuleKind::Layer) {
            if h.code.contains(namespace) && h.code.contains("blur") {
                out.blurred = true;
                out.popups |= h.code.contains("blur_popups");
            }
        }
        out
    }

    /// Blur behind the bar's layer `namespace`, and its popups too where
    /// they are the bar's menus and tooltips: a new rule when none blurs it,
    /// else popups added to the app's own rule that does.
    fn blur_layer(&mut self, payload: &Value) -> Result<Option<String>> {
        let namespace = payload.get("namespace").and_then(Value::as_str).unwrap_or_default();
        let (label, popups, what) = match namespace {
            BAR_LAYER => ("Blur behind the bar and its menus", true, "The bar and its menus blur"),
            NOTIFY_LAYER => ("Blur behind the bar's notifications", false, "Notifications blur"),
            _ => return Err(Error::other("the bar has no such layer")),
        };
        let now = self.layer_blur(namespace);
        if now.blurred && (now.popups || !popups) {
            return Ok(Some("A rule already blurs behind them".into()));
        }
        // Saved at once like the rest of this page, unless other edits are
        // waiting for Save: those are not this button's to write, so the
        // rule waits with them.
        let waiting = self.dirty();
        if now.blurred {
            let Some(at) = self.look.rules.iter().position(|r| rules::blurs_layer(r, namespace))
            else {
                return Err(Error::other(
                    "Your own rule in hyprland.lua blurs the bar: add blur_popups = true to it for \
                     its menus, or move it to the Window rules page and come back here",
                ));
            };
            let mut rule = self.look.rules[at].clone();
            rule.effects.insert("blur_popups".into(), LookValue::Bool(true));
            self.put_look_rule(Some(at), rule)?;
        } else {
            let ignore = blur_ignore(self.settings.bar.opacity);
            let mut effects = json!({ "blur": true, "ignore_alpha": ignore });
            if popups {
                effects["blur_popups"] = json!(true);
            }
            self.add_look_rule(&json!({
                "kind": "layer",
                "label": label,
                "matches": { "namespace": namespace },
                "effects": effects,
            }))?;
        }
        if waiting {
            return Ok(Some(
                "Blur added on the Window rules page. Save to keep it, along with your other changes"
                    .into(),
            ));
        }
        let saved = self.save()?;
        Ok(Some(format!("{what} what is behind them. {saved}")))
    }

    /// Bring the app's own blur rules for the bar's layer `namespace` below
    /// the bar's opacity, where they skip its sheets and so blur nothing.
    fn match_blur(&mut self, payload: &Value) -> Result<Option<String>> {
        let namespace = payload.get("namespace").and_then(Value::as_str).unwrap_or_default();
        if namespace != BAR_LAYER && namespace != NOTIFY_LAYER {
            return Err(Error::other("the bar has no such layer"));
        }
        let opacity = self.settings.bar.opacity;
        self.lower_layer_blur(namespace, opacity, blur_ignore(opacity), "the bar")
    }

    /// Bring the app's own blur rules for `namespace` to `ignore`, where
    /// they skip a layer drawn as faintly as `opacity` (`what`, for the
    /// messages) and so blur nothing behind it. A rule of the user's own is
    /// theirs to change: the error says how.
    pub(super) fn lower_layer_blur(
        &mut self,
        namespace: &str,
        opacity: f64,
        ignore: f64,
        what: &str,
    ) -> Result<Option<String>> {
        let now = self.layer_blur_at(namespace, opacity);
        if !now.hidden {
            return Ok(Some(format!("The blur already shows through {what}")));
        }
        if now.theirs {
            return Err(Error::other(format!(
                "Your own rule in hyprland.lua skips anything under {:.0}% opaque: set its \
                 ignore_alpha to {ignore} or lower, below {what}'s {:.0}%",
                now.ignore * 100.0,
                opacity * 100.0
            )));
        }
        let waiting = self.dirty();
        let at: Vec<usize> = (0..self.look.rules.len())
            .filter(|&i| {
                let r = &self.look.rules[i];
                rules::blurs_layer(r, namespace) && blur_hides(ignore_alpha(r), opacity)
            })
            .collect();
        for i in at {
            let mut rule = self.look.rules[i].clone();
            rule.effects.insert("ignore_alpha".into(), LookValue::Float(ignore));
            self.put_look_rule(Some(i), rule)?;
        }
        if waiting {
            return Ok(Some(
                "The rule is changed on the Window rules page. Save to keep it, along with your \
                 other changes"
                    .into(),
            ));
        }
        let saved = self.save()?;
        Ok(Some(format!(
            "The rule now skips only what is under {:.0}% opaque. {saved}",
            ignore * 100.0
        )))
    }

    /// Look again at who serves notifications, once a daemon stopped or
    /// started has had a moment to let go of the name or take it.
    fn rescan_serving(&mut self) {
        if cfg!(test) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
        if let Some(scan) = self.desk.bar_scan.as_mut() {
            scan.serving = notify::serving();
            scan.others = notify::running();
        }
    }

    /// The bar's settings as it is given them, its style resolved.
    pub(super) fn bar_drawn(&self) -> bar::BarSettings {
        let mut out = self.settings.bar.drawn(&self.settings.style);
        out.caret = self.settings.caret;
        out.blur = self.layer_blur(BAR_LAYER).blurred;
        out.notify_blur = self.layer_blur(NOTIFY_LAYER).blurred;
        out
    }

    /// After a command: when a rule now blurs the bar's layers, or no
    /// longer does, tell the bar, which names its blur region only then.
    pub(super) fn bar_blur_after(&mut self) {
        let now = (self.layer_blur(BAR_LAYER).blurred, self.layer_blur(NOTIFY_LAYER).blurred);
        if self.bar_blur_written == Some(now) {
            return;
        }
        let home = paths::apps_config_home();
        if bar::installed(&home)
            && bar::write_settings(&home, &self.bar_drawn(), &self.bar_machine()).is_ok()
        {
            self.bar_blur_written = Some(now);
        }
    }

    pub(super) fn bar_machine(&self) -> bar::Machine {
        match &self.desk.bar_scan {
            Some(s) => s.machine.clone(),
            None => bar::Machine::detect(),
        }
    }

    /// Change some of the page's choices. Only the keys given change.
    fn set_bar_choices(&mut self, payload: &Value) -> Result<Option<String>> {
        let mut merged = serde_json::to_value(&self.settings.bar)?;
        let (Some(into), Some(from)) = (merged.as_object_mut(), payload.as_object()) else {
            return Err(Error::other("bar.set takes an object of choices"));
        };
        for (k, v) in from {
            if !into.contains_key(k) {
                return Err(Error::other(format!("there is no bar choice called `{k}`")));
            }
            into.insert(k.clone(), v.clone());
        }
        let next: bar::BarSettings = serde_json::from_value(merged)
            .map_err(|e| Error::other(format!("not a valid bar choice: {e}")))?;
        let next = next.sanitized();
        if next != self.settings.bar {
            self.settings.bar = next;
            self.settings.save()?;
        }
        let home = paths::apps_config_home();
        if bar::installed(&home) {
            bar::write_settings(&home, &self.bar_drawn(), &self.bar_machine())?;
        }
        Ok(None)
    }

    pub(super) fn bar_view(&self) -> Value {
        let home = paths::apps_config_home();
        let scan = self.desk.bar_scan.as_ref();
        let machine = scan.map(|s| s.machine.clone()).unwrap_or_default();
        let config = self.settings.resolved_config_path();
        let line = |l: &bar::Line| json!({ "number": l.number, "file": l.file, "text": l.text, "movable": l.movable });
        let program = if cfg!(test) { None } else { bar::program() };
        let keys: serde_json::Map<String, Value> =
            [bar_keys::Kind::Launcher, bar_keys::Kind::Power]
                .iter()
                .map(|&kind| {
                    let of = |binds: &[bar_keys::Bind]| {
                        binds
                            .iter()
                            .filter(|b| b.kind == kind)
                            .map(|b| {
                                json!({
                                    "number": b.number,
                                    "text": b.text,
                                    "movable": b.movable,
                                    "file": b.file,
                                })
                            })
                            .collect::<Vec<_>>()
                    };
                    let command = bar_keys::ipc_command(
                        program.as_deref().unwrap_or(std::path::Path::new("qs")),
                        &home,
                        kind,
                    );
                    (
                        kind.target().to_string(),
                        json!({
                            "lines": of(&self.desk.bar_keys),
                            "moved": of(&self.desk.bar_keys_moved),
                            "command": command,
                        }),
                    )
                })
                .collect();
        json!({
            "settings": self.settings.bar,
            "scanned": scan.is_some(),
            "quickshell": program.as_ref().map(|p| p.to_string_lossy().into_owned()),
            "installed": self.desk.bar_installed,
            "version": self.desk.bar_version,
            "running": self.desk.bar_running,
            "busy": self.bar_busy,
            "dir": paths::contract(&bar::dir(&home)),
            "command": bar::start_command(
                program.as_deref().unwrap_or(std::path::Path::new("qs")),
                &home
            ),
            "modules": bar::MODULES.iter().map(|(id, label)| json!({
                "id": id,
                "label": label,
            })).collect::<Vec<_>>(),
            // Where print jobs would come from.
            "cups": std::path::Path::new("/run/cups/cups.sock").exists(),
            "volumeMarks": bar::VOLUME_MARKS.iter().map(|(id, label)| json!({
                "id": id,
                "label": label,
            })).collect::<Vec<_>>(),
            "systemStats": bar::SYSTEM_STATS.iter().map(|(id, label)| json!({
                "id": id,
                "label": label,
            })).collect::<Vec<_>>(),
            "monitors": scan.map(|s| s.monitors.clone()).unwrap_or_default(),
            "nerdFont": machine.nerd_font,
            "mixerFound": machine.mixer,
            "profileTools": machine.profiles,
            "bluetoothFound": machine.bluetooth,
            "wifiAppFound": machine.wifi_app,
            "terminalFound": machine.terminal,
            "laptop": machine.laptop,
            "soundPlayer": machine.sound_player,
            "drawnStyle": self.bar_drawn().style,
            "blur": {
                BAR_LAYER: self.layer_blur(BAR_LAYER),
                NOTIFY_LAYER: self.layer_blur(NOTIFY_LAYER),
            },
            "notify": {
                "positions": bar::NOTIFY_POSITIONS,
                "serving": scan.map(|s| s.serving.clone()),
                "others": scan.map(|s| s.others.clone()).unwrap_or_default(),
                "lines": self.desk.notify_lines.iter().map(line).collect::<Vec<_>>(),
                "moved": self.desk.notify_moved.iter().map(line).collect::<Vec<_>>(),
            },
            "power": bar::power_commands(&bar::BarSettings::default(), &machine),
            "keys": keys,
            "startup": {
                "config": paths::contract(&config),
                "managed": self.desk.bar_login_block.is_some(),
                "lines": self.desk.bar_login_lines.iter().map(line).collect::<Vec<_>>(),
                "moved": self.desk.bar_login_moved.iter().map(line).collect::<Vec<_>>(),
                "block": self.desk.bar_login_block.as_ref().map(|(number, text)| json!({
                    "number": number,
                    "text": text,
                })),
            },
        })
    }
}
