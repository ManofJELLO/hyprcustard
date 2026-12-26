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

/// The option that has Hyprland keep a ready-made blur of the wallpaper.
const READY_BLUR: &str = "decoration.blur.new_optimizations";
/// The name of the app's rule for the bar.
const BAR_RULE: &str = "Blur behind the bar and its menus";

/// Whether a layer is blurred, and its popups too.
#[derive(Debug, Default, serde::Serialize)]
pub(super) struct LayerBlur {
    pub blurred: bool,
    popups: bool,
    /// What shows blurred is the wallpaper alone, as behind a tiled window,
    /// and not the windows drawn by then.
    xray: bool,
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
                out.xray |= r.effects.get("xray") == Some(&LookValue::Bool(true));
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
                out.xray |= h.code.contains("xray");
            }
        }
        out
    }

    /// Whether Hyprland keeps a ready-made blur of the wallpaper, which it
    /// puts behind tiled windows and behind a layer with `xray`. With
    /// `new_optimizations` off it makes none: a tiled window blurs what is
    /// there, and `xray` is left with nothing to show.
    pub(super) fn ready_blur(&self) -> bool {
        let of = |v: &LookValue| match v {
            LookValue::Bool(b) => Some(*b),
            _ => None,
        };
        let look = self.look.values.get(READY_BLUR).and_then(of);
        let live = || self.live.look.get(READY_BLUR).and_then(of);
        let theirs = || {
            let h = self.config_values.iter().rev().find(|h| h.key == READY_BLUR)?;
            let v = rules::literal_table_json(&h.text)?;
            v.as_object()?.values().next()?.as_bool()
        };
        look.or_else(live).or_else(theirs).unwrap_or(true)
    }

    /// After a command that turned [`Self::ready_blur`] on or off: the app's
    /// own rules for the bar go with it, so the bar's blur stays the one a
    /// tiled window has.
    pub(super) fn bar_blur_source_after(&mut self, before: bool) -> Result<()> {
        let now = self.ready_blur();
        if now == before {
            return Ok(());
        }
        for i in 0..self.look.rules.len() {
            let r = &self.look.rules[i];
            if rules::blurs_layer(r, bar::BAR_LAYER)
                && r.effects.get("xray") == Some(&LookValue::Bool(before))
            {
                let mut rule = r.clone();
                rule.effects.insert("xray".into(), LookValue::Bool(now));
                self.put_look_rule(Some(i), rule)?;
            }
        }
        Ok(())
    }

    /// Before the bar's files are rewritten by a version that gives the bar
    /// a layer name of its own ([`bar::renames_its_layer`]): what blurred it
    /// under the name it shared, the app's rule or the user's, is carried
    /// over to a rule for the new one. Saved at once, with a backup, as the
    /// files are, unless other edits are waiting for Save.
    pub(super) fn carry_bar_blur_over(&mut self) -> Result<()> {
        if self.layer_blur(bar::BAR_LAYER).blurred || !self.layer_blur(bar::MENU_LAYER).blurred {
            return Ok(());
        }
        let theirs = self.hand_rules.iter().filter(|h| !self.is_moving(&h.text));
        let from = self
            .look
            .rules
            .iter()
            .chain(theirs.filter_map(|h| h.rule.as_ref()))
            .rfind(|r| rules::blurs_layer(r, bar::MENU_LAYER));
        let mut rule = rules::Rule::new(self.next_look_rule_id(), rules::RuleKind::Layer);
        rule.label = BAR_RULE.into();
        rule.matches.insert("namespace".into(), LookValue::Text(bar::BAR_LAYER.into()));
        match from {
            Some(r) => {
                rule.effects = r.effects.clone();
                rule.extra = r.extra.clone();
            }
            // One of theirs the app cannot read: what it does is known.
            None => {
                let ignore = blur_ignore(self.settings.bar.opacity);
                let popups = self.layer_blur(bar::MENU_LAYER).popups;
                rule.effects.insert("blur".into(), LookValue::Bool(true));
                rule.effects.insert("blur_popups".into(), LookValue::Bool(popups));
                rule.effects.insert("ignore_alpha".into(), LookValue::Float(ignore));
            }
        }
        rule.effects.insert("xray".into(), LookValue::Bool(self.ready_blur()));
        let waiting = self.dirty();
        self.put_look_rule(None, rule)?;
        if !waiting {
            self.save()?;
        }
        Ok(())
    }

    /// Blur behind the bar's layer `namespace`: for the bar itself, its
    /// launcher and panels with it, and the popups of each, its menus and
    /// tooltips. A new rule where none blurs it, else what is missing added
    /// to the app's own rule that does.
    fn blur_layer(&mut self, payload: &Value) -> Result<Option<String>> {
        let namespace = payload.get("namespace").and_then(Value::as_str).unwrap_or_default();
        let (layers, what): (&[(&str, &str, bool)], _) = match namespace {
            bar::BAR_LAYER => (
                &[
                    (bar::BAR_LAYER, BAR_RULE, true),
                    (bar::MENU_LAYER, "Blur behind the bar's launcher and panels", true),
                ],
                "The bar and its menus blur",
            ),
            bar::NOTIFY_LAYER => (
                &[(bar::NOTIFY_LAYER, "Blur behind the bar's notifications", false)],
                "Notifications blur",
            ),
            _ => return Err(Error::other("the bar has no such layer")),
        };
        // Worked out for every layer first, so one refused changes nothing.
        let mut todo = Vec::new();
        for (layer, label, popups) in layers {
            if let Some(change) = self.blur_change(layer, label, *popups)? {
                todo.push(change);
            }
        }
        if todo.is_empty() {
            return Ok(Some("A rule already blurs behind them".into()));
        }
        // Saved at once like the rest of this page, unless other edits are
        // waiting for Save: those are not this button's to write, so the
        // rule waits with them.
        let waiting = self.dirty();
        for (at, mut rule) in todo {
            if at.is_none() {
                rule.id = self.next_look_rule_id();
            }
            self.put_look_rule(at, rule)?;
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

    /// The rule that blurs `layer` as [`Self::blur_layer`] means it to, and
    /// which of the app's it replaces: a new one when none does, with its id
    /// still to be given. `None` when nothing is missing.
    fn blur_change(
        &self,
        layer: &str,
        label: &str,
        popups: bool,
    ) -> Result<Option<(Option<usize>, rules::Rule)>> {
        let now = self.layer_blur(layer);
        // The bar stands beside windows, not over them: its blur is the one
        // a tiled window has.
        let xray = layer == bar::BAR_LAYER && self.ready_blur();
        let mut missing = serde_json::Map::new();
        if popups && !now.popups {
            missing.insert("blur_popups".into(), json!(true));
        }
        if xray && !now.xray {
            missing.insert("xray".into(), json!(true));
        }
        if !now.blurred {
            missing.insert("blur".into(), json!(true));
            missing.insert("ignore_alpha".into(), json!(blur_ignore(self.settings.bar.opacity)));
            let rule = rules::edited(
                &rules::Rule::new(String::new(), rules::RuleKind::Layer),
                &json!({
                    "label": label,
                    "matches": { "namespace": layer },
                    "effects": missing,
                }),
            )?;
            return Ok(Some((None, rule)));
        }
        if missing.is_empty() {
            return Ok(None);
        }
        let Some(at) = self.look.rules.iter().rposition(|r| rules::blurs_layer(r, layer)) else {
            let add: Vec<String> = missing.keys().map(|k| format!("{k} = true")).collect();
            return Err(Error::other(format!(
                "Your own rule in hyprland.lua blurs \"{layer}\": add {} to it, or move it to the \
                 Window rules page and come back here",
                add.join(" and ")
            )));
        };
        let rule = rules::edited(&self.look.rules[at], &json!({ "effects": missing }))?;
        Ok(Some((Some(at), rule)))
    }

    /// Bring the app's own blur rules for the bar's layer `namespace` below
    /// the bar's opacity, where they skip its sheets and so blur nothing.
    fn match_blur(&mut self, payload: &Value) -> Result<Option<String>> {
        let namespace = payload.get("namespace").and_then(Value::as_str).unwrap_or_default();
        if ![bar::BAR_LAYER, bar::MENU_LAYER, bar::NOTIFY_LAYER].contains(&namespace) {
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

    /// Whether a rule blurs the bar, its launcher and panels, and its
    /// notifications.
    fn bar_layers_blurred(&self) -> [bool; 3] {
        [bar::BAR_LAYER, bar::MENU_LAYER, bar::NOTIFY_LAYER].map(|l| self.layer_blur(l).blurred)
    }

    /// The bar's settings as it is given them, its style resolved.
    pub(super) fn bar_drawn(&self) -> bar::BarSettings {
        let mut out = self.settings.bar.drawn(&self.settings.style);
        out.caret = self.settings.caret;
        [out.blur, out.menu_blur, out.notify_blur] = self.bar_layers_blurred();
        out
    }

    /// After a command: when a rule now blurs the bar's layers, or no
    /// longer does, tell the bar, which names its blur region only then.
    pub(super) fn bar_blur_after(&mut self) {
        let now = self.bar_layers_blurred();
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
        let warmth = next.night_light_temperature != self.settings.bar.night_light_temperature;
        if next != self.settings.bar {
            self.settings.bar = next;
            self.settings.save()?;
        }
        // The night light's schedule warms the screen as much.
        let night = crate::night_light::Conf::of();
        if warmth && self.settings.night.schedule && night.ours() {
            let kelvin = self.settings.bar.night_light_temperature;
            night.set_up(&crate::night_light::render(&self.settings.night, kelvin))?;
            crate::night_light::run_later(crate::night_light::Run::Restart);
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
            "stats": bar::STATS.iter().map(|(id, label)| json!({
                "id": id,
                "label": label,
            })).collect::<Vec<_>>(),
            "monitors": scan.map(|s| s.monitors.clone()).unwrap_or_default(),
            "nerdFont": machine.nerd_font,
            "mixerFound": machine.mixer,
            "profileTools": machine.profiles,
            "routeTools": machine.routes,
            "bluetoothFound": machine.bluetooth,
            "wifiAppFound": machine.wifi_app,
            "terminalFound": machine.terminal,
            "laptop": machine.laptop,
            "udisks": machine.udisks,
            "soundPlayer": machine.sound_player,
            "drawnStyle": self.bar_drawn().style,
            "blur": {
                bar::BAR_LAYER: self.layer_blur(bar::BAR_LAYER),
                bar::MENU_LAYER: self.layer_blur(bar::MENU_LAYER),
                bar::NOTIFY_LAYER: self.layer_blur(bar::NOTIFY_LAYER),
            },
            // Whether a tiled window's blur is the wallpaper's alone, and so
            // the bar's is to be.
            "readyBlur": self.ready_blur(),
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
