//! The Displays page's half of the session: changes to the screens staged
//! on the page, shown on the desktop together, and kept only when the user
//! says so.
//!
//! Nothing is written until "Keep": the screens are changed with `hyprctl
//! eval` first. Not kept, they go back by having Hyprland read its config
//! again, which a process apart from the app does too (see `guard`), since a
//! wrong mode can leave nothing to click on.

use std::collections::BTreeMap;
use std::process::Child;

use serde_json::{json, Value};

use super::{guard, Session};
use crate::displays::{self, Base, Display, Line, Mode, Rect, Setup};
use crate::error::{Error, Result};
use crate::{config_tree, look, paths};

/// What the config says about the screens, read with the rest of the desk.
#[derive(Debug, Clone, Default)]
pub(super) struct Config {
    /// The user's own `hl.monitor` lines.
    pub theirs: Vec<Line>,
    /// hyprcustard's block.
    pub kept: Vec<(String, serde_json::Map<String, Value>)>,
}

impl Config {
    pub fn read(tree: &config_tree::Tree, main: &str) -> Config {
        Config {
            theirs: tree.gather(displays::lines, |l, f| l.file = f.to_string()),
            kept: displays::kept(main),
        }
    }
}

/// New settings on the screens, waiting to be kept.
#[derive(Debug)]
pub(super) struct Trial {
    pub id: u64,
    /// What changed, for the question.
    labels: Vec<String>,
    /// The `hl.monitor` calls that keep it.
    calls: Vec<String>,
    /// What each screen was asked to run at.
    asked: Vec<(String, Mode)>,
    watchdog: Option<Child>,
}

impl Trial {
    fn stop(&mut self) {
        if let Some(mut c) = self.watchdog.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Session {
    fn display_base(&self, d: &Display) -> Base {
        displays::base(d, &self.desk.displays.theirs, &self.desk.displays.kept)
    }

    /// Each screen connected, as the page shows it: staged, or as it is.
    fn display_setups(&self) -> Vec<(&Display, Setup)> {
        self.live
            .displays
            .iter()
            .map(|d| {
                let staged = self.displays_staged.get(&d.name).cloned();
                (d, staged.unwrap_or_else(|| self.display_base(d).setup(d)))
            })
            .collect()
    }

    /// How many screens have changes that are not on the desktop.
    pub(super) fn dirty_displays(&self) -> usize {
        self.live
            .displays
            .iter()
            .filter(|d| {
                self.displays_staged
                    .get(&d.name)
                    .is_some_and(|s| !s.same_as(&self.display_base(d).setup(d)))
            })
            .count()
    }

    pub(super) fn displays_command(
        &mut self,
        name: &str,
        payload: &Value,
    ) -> Result<Option<String>> {
        match name {
            "displays.refresh" => {
                self.read_displays()?;
                Ok(None)
            }
            "displays.set" => self.set_display(payload).map(|()| None),
            "displays.discard" => {
                self.displays_staged.clear();
                Ok(None)
            }
            "displays.apply" => self.apply_displays().map(|()| None),
            "displays.takeOut" => self.take_out_displays().map(Some),
            other => Err(Error::other(format!("unknown command `{other}`"))),
        }
    }

    fn read_displays(&mut self) -> Result<()> {
        // A test has the screens it was given, never the desktop's.
        if self.live.running && !cfg!(test) && self.displays_trial.is_none() {
            self.see_displays(displays::read()?);
        }
        Ok(())
    }

    /// The screens there are now. Changes staged for another set of them
    /// are dropped: a screen that joined may be where one was to go.
    pub(super) fn see_displays(&mut self, now: Vec<Display>) {
        if !now.iter().map(|d| &d.name).eq(self.live.displays.iter().map(|d| &d.name)) {
            self.displays_staged.clear();
        }
        self.live.displays = now;
    }

    /// Stage a change to one screen, and move the others where it takes
    /// them along.
    fn set_display(&mut self, payload: &Value) -> Result<()> {
        let name = payload.get("name").and_then(Value::as_str).unwrap_or_default();
        let mut all: Vec<(String, Setup)> =
            self.display_setups().into_iter().map(|(d, s)| (d.name.clone(), s)).collect();
        let i = all
            .iter()
            .position(|(n, _)| n == name)
            .ok_or_else(|| Error::other(format!("there is no screen called {name}")))?;
        let display = &self.live.displays[i];
        let was = all[i].1.clone();
        let mut s = was.clone();

        if let Some(used) = payload.get("use").and_then(Value::as_str) {
            s.on = used != "off";
            s.mirror = used.strip_prefix("mirror:").unwrap_or_default().to_string();
            if !s.placed() {
                let mut others = all.iter().filter(|(n, _)| n != name);
                if !others.clone().any(|(_, o)| o.placed()) {
                    return Err(Error::other(
                        "This is the only screen with a desktop of its own, so it has to stay on",
                    ));
                }
                if let Some((n, _)) = others.find(|(_, o)| o.on && o.mirror == name) {
                    return Err(Error::other(format!(
                        "{n} shows the same as this one: give it its own desktop first"
                    )));
                }
            }
            if !s.mirror.is_empty()
                && !all.iter().any(|(n, o)| *n == s.mirror && n != name && o.placed())
            {
                return Err(Error::other(format!("{} has no desktop to repeat", s.mirror)));
            }
        }
        if let Some(mode) = payload.get("mode") {
            if mode.get("own").and_then(Value::as_bool) == Some(true) {
                let base = self.display_base(display);
                let now = base.setup(display);
                let line = now.own_mode.clone().or(base.modeline);
                let of = |l: &String| displays::modeline_mode(l, &now);
                let (Some(line), Some(mode)) = (line.clone(), line.as_ref().and_then(of)) else {
                    return Err(Error::other(format!("{name} has no mode of your own")));
                };
                (s.own_mode, s.mode) = (Some(line), mode);
            } else {
                let int = |k: &str| mode.get(k).and_then(Value::as_i64).unwrap_or(0);
                let (w, h) = (int("width"), int("height"));
                let want = mode.get("rate").and_then(Value::as_f64);
                // Without a rate: the fastest at that size.
                let pick = display
                    .modes
                    .iter()
                    .filter(|m| (m.width, m.height) == (w, h))
                    .filter(|m| want.is_none_or(|r| (m.rate - r).abs() < 0.02))
                    .max_by(|a, b| a.rate.total_cmp(&b.rate))
                    .ok_or_else(|| Error::other(format!("{name} does not offer {w} × {h}")))?;
                (s.own_mode, s.mode) = (None, pick.clone());
            }
            s.scale = displays::fitting_scale(s.mode.width, s.mode.height, s.scale);
        }
        if let Some(v) = payload.get("scale").and_then(Value::as_f64) {
            s.scale = displays::fitting_scale(s.mode.width, s.mode.height, v);
        }
        if let Some(v) = payload.get("turn").and_then(Value::as_i64) {
            s.transform = s.transform / 4 * 4 + v.clamp(0, 3);
        }
        if let Some(v) = payload.get("flipped").and_then(Value::as_bool) {
            s.transform = s.transform % 4 + if v { 4 } else { 0 };
        }
        if let Some(v) = payload.get("vrr") {
            s.vrr = v.as_i64().filter(|n| (0..=3).contains(n));
        }
        if let Some(v) = payload.get("tenBit").and_then(Value::as_bool) {
            s.ten_bit = v;
        }

        // The arrangement, of the screens that are in it.
        all[i].1 = s.clone();
        let mut rects: Vec<Rect> =
            all.iter().filter(|(_, o)| o.placed()).map(|(n, o)| o.rect(n)).collect();
        if s.placed() && !was.placed() {
            // New in it: where it was, if it was, else at the right end.
            let others: Vec<Rect> = rects.iter().filter(|r| r.name != name).cloned().collect();
            let mut want = s.rect(name);
            if want.x < 0 || want.y < 0 {
                want.x = others.iter().map(|r| r.x + r.w).max().unwrap_or(0);
                want.y = others.iter().map(|r| r.y).min().unwrap_or(0);
            }
            let (x, y) = displays::landing(&others, &want);
            if let Some(r) = rects.iter_mut().find(|r| r.name == name) {
                (r.x, r.y) = (x, y);
            }
            displays::settle(&mut rects, name);
        } else if !s.placed() && was.placed() {
            let first = rects.first().map(|r| r.name.clone()).unwrap_or_default();
            displays::settle(&mut rects, &first);
        } else if s.placed() && s.size() != was.size() {
            if let Some(r) = rects.iter_mut().find(|r| r.name == name) {
                let (w, h) = s.size();
                (r.w, r.h) = was.size();
                displays::resize(&mut rects, name, w, h);
            }
        }
        let int = |k: &str| payload.get(k).and_then(Value::as_f64).map(|v| v.round() as i64);
        if let (Some(x), Some(y), true) = (int("x"), int("y"), s.placed()) {
            let others: Vec<Rect> = rects.iter().filter(|r| r.name != name).cloned().collect();
            if let Some(r) = rects.iter_mut().find(|r| r.name == name) {
                (r.x, r.y) = displays::landing(&others, &Rect { x, y, ..r.clone() });
            }
            displays::settle(&mut rects, name);
        }
        for r in rects {
            if let Some((_, o)) = all.iter_mut().find(|(n, _)| *n == r.name) {
                (o.x, o.y) = (r.x, r.y);
            }
        }
        self.displays_staged = all.into_iter().collect();
        if self.dirty_displays() == 0 {
            self.displays_staged.clear();
        }
        Ok(())
    }

    /// Where the page's screen would land, let go at `x`, `y`.
    pub fn display_landing(&self, payload: &Value) -> Value {
        let name = payload.get("name").and_then(Value::as_str).unwrap_or_default();
        let at = |k: &str| payload.get(k).and_then(Value::as_f64).unwrap_or(0.0).round() as i64;
        let rects: Vec<Rect> = self
            .display_setups()
            .into_iter()
            .filter(|(_, s)| s.placed())
            .map(|(d, s)| s.rect(&d.name))
            .collect();
        let (others, own): (Vec<Rect>, Vec<Rect>) = rects.into_iter().partition(|r| r.name != name);
        let Some(own) = own.into_iter().next() else { return Value::Null };
        let (x, y) = displays::landing(&others, &Rect { x: at("x"), y: at("y"), ..own });
        json!({ "x": x, "y": y })
    }

    /// Put what is staged on the screens, and wait to hear it is wanted.
    fn apply_displays(&mut self) -> Result<()> {
        if self.displays_trial.is_some() {
            return Ok(());
        }
        if !self.live.running {
            return Err(Error::other("Hyprland is not running, so there is nothing to show it on"));
        }
        // Into a config that is there: found out now, not after "Keep".
        crate::setup::require(&self.settings.resolved_config_path())?;
        let setups = self.display_setups();
        // From 0, 0: some X11 apps misplace their menus left of or above it.
        let placed = || setups.iter().filter(|(_, s)| s.placed());
        let left = placed().map(|(_, s)| s.x).min().unwrap_or(0);
        let top = placed().map(|(_, s)| s.y).min().unwrap_or(0);
        let (mut labels, mut calls, mut asked) = (Vec::new(), Vec::new(), Vec::new());
        let mut staged = BTreeMap::new();
        for (d, s) in &setups {
            let base = self.display_base(d);
            let mut s = s.clone();
            // Before the shift, which moves no screen against another.
            labels.extend(changes(&d.name, &base.setup(d), &s));
            if s.placed() {
                s.x -= left;
                s.y -= top;
                asked.push((d.name.clone(), s.mode.clone()));
            }
            calls.push(displays::call(&base, &s));
            staged.insert(d.name.clone(), s);
        }
        if labels.is_empty() {
            return Err(Error::other("Nothing to apply: the screens are already set up like this"));
        }
        // The way back first: it has to be there if the screens go dark.
        let watchdog = guard::spawn_reload_watchdog();
        self.guard_ids += 1;
        let mut trial = Trial { id: self.guard_ids, labels, calls, asked, watchdog };
        if !cfg!(test) {
            if let Err(e) = look::eval(&trial.calls.concat()) {
                let _ = self.resync_look();
                trial.stop();
                return Err(e);
            }
        }
        self.displays_staged = staged;
        self.displays_trial = Some(trial);
        Ok(())
    }

    /// Keep what is on the screens: write it.
    pub(super) fn keep_displays(&mut self) -> Result<Option<String>> {
        let Some(mut trial) = self.displays_trial.take() else { return Ok(None) };
        let path = self.settings.resolved_config_path();
        let written = paths::read_to_string(&path).and_then(|text| {
            let next = displays::set_block(&text, &trial.calls, &self.live.displays)?;
            self.write_config_text(&path, &text, &next)
        });
        if let Err(e) = written {
            // Not in the config, so it would be gone at the next reload.
            self.displays_trial = Some(trial);
            return self.revert_displays(None).and(Err(e));
        }
        trial.stop();
        let mut said = format!("Saved to {}", paths::contract(&path));
        if cfg!(test) {
            // What Hyprland would report now.
            let staged = std::mem::take(&mut self.displays_staged);
            for d in &mut self.live.displays {
                if let Some(s) = staged.get(&d.name) {
                    d.now = Setup { own_mode: None, vrr: None, ..s.clone() };
                }
            }
            return Ok(Some(said));
        }
        // Read before the reload, which can take a moment to show.
        self.displays_staged.clear();
        match displays::read() {
            Ok(now) => self.live.displays = now,
            // It is saved all the same; Refresh reads them again.
            Err(_) => trial.asked.clear(),
        }
        for (name, mode) in &trial.asked {
            let Some(d) = self.live.displays.iter().find(|d| d.name == *name) else { continue };
            let got = &d.now.mode;
            // A modeline's own rate is worked out a little differently.
            if (got.width, got.height) != (mode.width, mode.height)
                || (got.rate - mode.rate).abs() > 0.5
            {
                said.push_str(&format!(
                    ". {name} did not take {}, and runs at {}",
                    mode_text(mode),
                    mode_text(got)
                ));
            }
        }
        // Hyprland reads the file again by itself and drops unsaved looks.
        self.resync_look()?;
        Ok(Some(said))
    }

    /// Put the screens back as the config has them. `id` is the countdown
    /// that ran out.
    pub(super) fn revert_displays(&mut self, id: Option<u64>) -> Result<Option<String>> {
        let Some(mut trial) = self.displays_trial.take() else { return Ok(None) };
        if id.is_some_and(|id| id != trial.id) {
            self.displays_trial = Some(trial);
            return Ok(None);
        }
        self.displays_staged.clear();
        if cfg!(test) {
            return Ok(Some("Put the screens back".into()));
        }
        match self.resync_look() {
            Ok(()) => {
                trial.stop();
                Ok(Some("Put the screens back".into()))
            }
            // The process is the last way back: it runs on without its handle.
            Err(e) => Err(Error::other(format!(
                "Could not put the screens back ({e}); they go back by themselves in a few seconds"
            ))),
        }
    }

    /// Take hyprcustard's block out, for the user's own lines to count again.
    fn take_out_displays(&mut self) -> Result<String> {
        let path = self.settings.resolved_config_path();
        let text = paths::read_to_string(&path)?;
        let next = displays::take_out(&text)?;
        self.write_config_text(&path, &text, &next)?;
        self.displays_staged.clear();
        if self.live.running && !cfg!(test) {
            self.resync_look()?;
            // The screens are set up again at Hyprland's next frame.
            std::thread::sleep(std::time::Duration::from_millis(300));
            self.live.displays = displays::read()?;
        }
        Ok(format!("The screens are as your own lines in {} set them", paths::contract(&path)))
    }

    /// "Keep these settings?", for the screens.
    pub(super) fn displays_guard_view(&self) -> Option<Value> {
        let t = self.displays_trial.as_ref()?;
        Some(json!({
            "id": t.id,
            "seconds": guard::SECONDS,
            "labels": t.labels,
            "keyboard": false,
            "screens": true,
        }))
    }

    /// The page's state.
    pub(super) fn displays_view(&self) -> Value {
        let setups = self.display_setups();
        let list: Vec<Value> = setups
            .iter()
            .map(|(d, s)| {
                let base = self.display_base(d);
                let now = base.setup(d);
                let (w, h) = s.size();
                let own = now.own_mode.clone().or(base.modeline);
                json!({
                    "name": d.name,
                    "label": d.label,
                    "inches": d.inches.map(|i| i.round() as i64),
                    "use": if !s.on {
                        "off".to_string()
                    } else if s.mirror.is_empty() {
                        "on".to_string()
                    } else {
                        format!("mirror:{}", s.mirror)
                    },
                    // Screens this one could repeat.
                    "mirrors": setups.iter()
                        .filter(|(o, t)| o.name != d.name && t.placed())
                        .map(|(o, _)| json!({ "name": o.name, "label": o.label }))
                        .collect::<Vec<_>>(),
                    "x": s.x, "y": s.y, "w": w, "h": h,
                    "mode": { "width": s.mode.width, "height": s.mode.height, "rate": s.mode.rate,
                              "own": s.own_mode.is_some() },
                    "sizes": sizes(d, s),
                    "rates": rates(d, s),
                    // A modeline in their config, to go back to.
                    "ownMode": own
                        .and_then(|l| displays::modeline_mode(&l, &now))
                        .map(|m| json!({ "width": m.width, "height": m.height, "rate": m.rate })),
                    "scale": s.scale,
                    "scales": scales(s),
                    "turn": s.transform % 4,
                    "flipped": s.transform >= 4,
                    "vrr": s.vrr,
                    "vrrCapable": d.vrr_capable,
                    "tenBit": s.ten_bit,
                    "changed": !s.same_as(&now),
                })
            })
            .collect();
        json!({
            "list": list,
            "dirty": self.dirty_displays(),
            "kept": !self.desk.displays.kept.is_empty(),
            "theirs": self.desk.displays.theirs.iter().map(|l| json!({
                "line": l.line,
                "file": l.file,
                "output": l.output,
                "readable": l.fields.is_some(),
                "after": l.after_block && !self.desk.displays.kept.is_empty(),
            })).collect::<Vec<_>>(),
        })
    }
}

/// The resolutions a screen offers, largest first, with the one it is on.
fn sizes(d: &Display, s: &Setup) -> Vec<Value> {
    let best = d.modes.first().map(|m| (m.width, m.height));
    let mut all: Vec<(i64, i64)> = d
        .modes
        .iter()
        .map(|m| (m.width, m.height))
        .chain([(s.mode.width, s.mode.height)])
        .collect();
    all.sort_by_key(|(w, h)| std::cmp::Reverse((w * h, *w)));
    all.dedup();
    all.into_iter()
        .map(|(w, h)| json!({ "width": w, "height": h, "best": best == Some((w, h)) }))
        .collect()
}

/// The refresh rates it offers at its resolution, fastest first.
fn rates(d: &Display, s: &Setup) -> Vec<f64> {
    let mut all: Vec<f64> = d
        .modes
        .iter()
        .filter(|m| (m.width, m.height) == (s.mode.width, s.mode.height))
        .map(|m| m.rate)
        .collect();
    if s.own_mode.is_none() && !all.iter().any(|r| (r - s.mode.rate).abs() < 0.02) {
        all.push(s.mode.rate);
    }
    all.sort_by(|a, b| b.total_cmp(a));
    all
}

/// The scales to choose from, with the one it is on.
fn scales(s: &Setup) -> Vec<f64> {
    let mut all = displays::scales(s.mode.width, s.mode.height);
    if !all.iter().any(|v| (v - s.scale).abs() < 0.005) {
        all.push(s.scale);
        all.sort_by(f64::total_cmp);
    }
    all
}

fn mode_text(m: &Mode) -> String {
    format!(
        "{} × {} at {} Hz",
        m.width,
        m.height,
        crate::look::lua_number((m.rate * 100.0).round() / 100.0)
    )
}

/// What differs between two setups of a screen, as the question names it.
fn changes(name: &str, was: &Setup, now: &Setup) -> Vec<String> {
    if was.on != now.on {
        return vec![format!("{name} {}", if now.on { "on" } else { "off" })];
    }
    if !now.on {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut note = |changed: bool, what: &str| {
        if changed {
            out.push(format!("{name}'s {what}"));
        }
    };
    note(was.mirror != now.mirror, "picture");
    let size = |m: &Mode| (m.width, m.height);
    note(size(&was.mode) != size(&now.mode), "resolution");
    note(
        size(&was.mode) == size(&now.mode)
            && (was.mode != now.mode || was.own_mode != now.own_mode),
        "refresh rate",
    );
    note((was.scale - now.scale).abs() > 0.001, "scale");
    note(was.transform != now.transform, "rotation");
    note(was.vrr != now.vrr, "adaptive sync");
    note(was.ten_bit != now.ten_bit, "color depth");
    note(now.placed() && (was.x, was.y) != (now.x, now.y), "position");
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::rule_session;
    use super::*;

    const MODELINE: &str = "modeline 277.36 2560 2608 2640 2720 1080 1083 1093 1133 +hsync -vsync";

    fn with_screens(config: &str) -> (tempfile::TempDir, std::path::PathBuf, Session) {
        let (dir, cfg, mut s) = rule_session(config);
        s.live.running = true;
        s.live.displays = displays::parse(displays::SAMPLE).unwrap();
        s.refresh_desk();
        (dir, cfg, s)
    }

    fn screen(s: &Session, name: &str) -> Value {
        s.state()["displays"]["list"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["name"] == name)
            .cloned()
            .unwrap()
    }

    fn at(s: &Session, name: &str) -> (i64, i64) {
        let d = screen(s, name);
        (d["x"].as_i64().unwrap(), d["y"].as_i64().unwrap())
    }

    #[test]
    fn a_change_waits_for_apply_and_is_written_only_once_kept() {
        let mine =
            format!("hl.monitor({{ output = \"\", mode = \"{MODELINE}\", bitdepth = 10 }})\n");
        let (_dir, cfg, mut s) = with_screens(&mine);
        assert_eq!(s.state()["displays"]["dirty"], 0, "nothing is staged by looking");
        assert!(s.command("displays.apply", &json!({})).is_err(), "nothing to apply");

        s.command("displays.set", &json!({ "name": "eDP-1", "turn": 1 })).unwrap();
        let d = screen(&s, "eDP-1");
        assert_eq!((d["w"].as_i64(), d["h"].as_i64()), (Some(960), Some(1536)));
        // The wide one beside it came along: both have changed.
        assert_eq!(at(&s, "DP-2"), (960, 0));
        assert_eq!(s.state()["displays"]["dirty"], 2);

        s.command("displays.apply", &json!({})).unwrap();
        let g = s.state()["guard"].clone();
        assert_eq!(g["screens"], true);
        assert_eq!(g["labels"], json!(["DP-2's position", "eDP-1's rotation"]));
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), mine, "not written yet");

        let said = s.command("look.guardKeep", &json!({})).unwrap().unwrap();
        assert!(said.starts_with("Saved to"), "{said}");
        let text = std::fs::read_to_string(&cfg).unwrap();
        assert!(text.starts_with(&mine), "their own line stays: {text}");
        // The wide one keeps the mode only their catch-all gave it.
        assert!(
            text.contains(&format!(
                "output = \"DP-2\",\n    disabled = false,\n    mode = \"{MODELINE}\""
            )),
            "{text}"
        );
        let state = s.state();
        assert!(state["guard"].is_null());
        assert_eq!(
            (&state["displays"]["dirty"], &state["displays"]["kept"]),
            (&json!(0), &json!(true))
        );
        assert_eq!(screen(&s, "eDP-1")["turn"], 1);

        // And out again.
        s.command("displays.takeOut", &json!({})).unwrap();
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), mine);
    }

    #[test]
    fn not_kept_it_goes_back_and_nothing_is_written() {
        let (_dir, cfg, mut s) = with_screens("-- mine\n");
        s.command(
            "displays.set",
            &json!({ "name": "DP-2", "mode": { "width": 1920, "height": 1080 } }),
        )
        .unwrap();
        s.command("displays.apply", &json!({})).unwrap();
        let id = s.state()["guard"]["id"].as_u64().unwrap();
        // An older countdown running out is not this one's.
        s.command("look.guardRevert", &json!({ "id": id + 5 })).unwrap();
        assert!(!s.state()["guard"].is_null());
        s.command("look.guardRevert", &json!({ "id": id })).unwrap();
        assert!(s.state()["guard"].is_null());
        assert_eq!(screen(&s, "DP-2")["mode"]["width"], 2560);
        assert_eq!(s.state()["displays"]["dirty"], 0);
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "-- mine\n");
    }

    #[test]
    fn a_screen_is_turned_off_repeated_and_brought_back() {
        let (_dir, _cfg, mut s) = with_screens("-- mine\n");
        let set = |s: &mut Session, name: &str, to: &str| {
            s.command("displays.set", &json!({ "name": name, "use": to }))
        };
        // The one that was never on comes on at the right end.
        set(&mut s, "HDMI-A-1", "on").unwrap();
        assert_eq!(at(&s, "HDMI-A-1"), (1536 + 2560, 0));
        // It repeats the laptop's, which then cannot go off under it.
        set(&mut s, "HDMI-A-1", "mirror:eDP-1").unwrap();
        assert!(set(&mut s, "eDP-1", "off").unwrap_err().to_string().contains("HDMI-A-1"));
        assert!(set(&mut s, "DP-2", "mirror:HDMI-A-1").is_err(), "it has no desktop to repeat");
        set(&mut s, "HDMI-A-1", "off").unwrap();
        assert_eq!(s.state()["displays"]["dirty"], 0, "back to how it was");
        // And one always stays.
        set(&mut s, "eDP-1", "off").unwrap();
        assert!(set(&mut s, "DP-2", "off").unwrap_err().to_string().contains("only screen"));
    }

    #[test]
    fn dragging_lands_beside_and_says_where_first() {
        let (_dir, _cfg, mut s) = with_screens("-- mine\n");
        let drop = json!({ "name": "eDP-1", "x": 1600, "y": 1000 });
        let seen = s.display_landing(&drop);
        s.command("displays.set", &drop).unwrap();
        assert_eq!(seen, json!({ "x": at(&s, "eDP-1").0, "y": at(&s, "eDP-1").1 }));
        assert_eq!(at(&s, "eDP-1"), (1536, 1080), "under the wide one, left edges in line");
        // Applied, the arrangement starts at 0, 0.
        s.command("displays.apply", &json!({})).unwrap();
        // The other shifted with it, which is no change to ask about.
        assert_eq!(s.state()["guard"]["labels"], json!(["eDP-1's position"]));
        assert_eq!((at(&s, "DP-2"), at(&s, "eDP-1")), ((0, 0), (0, 1080)));
        s.command("look.guardRevert", &json!({})).unwrap();

        // Plugging one in drops what was staged without it.
        s.command("displays.set", &drop).unwrap();
        let mut more = s.live.displays.clone();
        let mut joined = more[0].clone();
        joined.name = "DP-9".into();
        more.push(joined);
        s.see_displays(more.clone());
        assert_eq!(s.state()["displays"]["dirty"], 0);
        more.pop();
        s.see_displays(more);

        s.command("displays.set", &drop).unwrap();
        s.command("displays.discard", &json!({})).unwrap();
        assert_eq!(at(&s, "eDP-1"), (0, 0));
    }

    #[test]
    fn a_hand_made_mode_can_be_left_and_gone_back_to() {
        let mine = format!("hl.monitor({{ output = \"DP-2\", mode = \"{MODELINE}\" }})\n");
        let (_dir, _cfg, mut s) = with_screens(&mine);
        let d = screen(&s, "DP-2");
        assert_eq!((&d["mode"]["own"], &d["ownMode"]["rate"]), (&json!(true), &json!(89.883)));
        assert_eq!(d["rates"], json!([99.94, 59.98]));
        s.command(
            "displays.set",
            &json!({ "name": "DP-2", "mode": { "width": 2560, "height": 1080, "rate": 59.98 } }),
        )
        .unwrap();
        s.command("displays.apply", &json!({})).unwrap();
        s.command("look.guardKeep", &json!({})).unwrap();
        // The block now says otherwise, and theirs is still offered.
        let d = screen(&s, "DP-2");
        assert_eq!((&d["mode"]["own"], d["ownMode"].is_null()), (&json!(false), false));
        s.command("displays.set", &json!({ "name": "DP-2", "mode": { "own": true } })).unwrap();
        assert_eq!(screen(&s, "DP-2")["mode"]["own"], true);
    }
}
