//! Settings' "Take hyprcustard out": every block the app wrote, in every
//! file of the Hyprland config, removed and the user's own lines put back,
//! with the lines that load its colors in other apps taken out too. What it
//! leaves, it says.

use std::path::PathBuf;

use serde_json::{json, Value};

use super::Session;
use crate::colors::{self, qt_style, toolkits};
use crate::error::{Error, Result};
use crate::hypr_conf::{Conf, Left, Owner};
use crate::paths;

/// One file and what taking the app out changes in it.
pub(super) struct Edit {
    pub(super) path: PathBuf,
    before: String,
    pub(super) after: String,
    pub(super) what: Vec<String>,
}

/// Every change, and what stays.
pub(super) struct Plan {
    pub(super) edits: Vec<Edit>,
    /// hyprlock's and hypridle's configs, where they load the app's: the
    /// user's own comes back, or the file goes.
    confs: Vec<Conf>,
    /// hyprsunset's, when the night light's schedule wrote it.
    night: Option<crate::night_light::Conf>,
    kept: Vec<String>,
}

impl Plan {
    fn view(&self) -> Value {
        json!({
            "files": self.edits.iter().map(|e| json!({
                "path": paths::contract(&e.path),
                "what": e.what,
            })).chain(self.confs.iter().map(|c| json!({
                "path": paths::contract(&c.main),
                "what": [if c.aside().exists() {
                    format!("your own {} config put back", c.program)
                } else {
                    format!("what it has {} do", c.program)
                }],
            }))).chain(self.night.iter().map(|c| json!({
                "path": paths::contract(&c.main),
                "what": [if c.aside.exists() {
                    "your own hyprsunset config put back"
                } else {
                    "the night light's schedule"
                }],
            }))).collect::<Vec<_>>(),
            "kept": self.kept,
        })
    }
}

/// The ids of the color targets that are loaded through one line in the
/// app's config, which can be taken out again exactly.
fn by_a_line(id: &str) -> bool {
    !matches!(
        id,
        "hyprland"
            | "papirus"
            | "qt6ct"
            | "qt5ct"
            | "kvantum"
            | "starship"
            | "claude"
            | "quickshell"
            | "bar"
            | "dunst"
    )
}

impl Session {
    pub(super) fn removal_command(
        &mut self,
        name: &str,
        _payload: &Value,
    ) -> Result<Option<String>> {
        match name {
            "app.removePlan" => {
                let plan = self.removal_plan()?;
                let n = plan.edits.len() + plan.confs.len() + usize::from(plan.night.is_some());
                self.removal = Some(plan.view());
                Ok(Some(if n == 0 {
                    "hyprcustard has nothing in your config to take out".into()
                } else {
                    format!("Taking hyprcustard out would change {n} {}", plural(n))
                }))
            }
            "app.removeAll" => self.remove_all().map(Some),
            other => Err(Error::other(format!("unknown command `{other}`"))),
        }
    }

    /// What taking the app out would change, file by file.
    pub(super) fn removal_plan(&self) -> Result<Plan> {
        let config = self.settings.resolved_config_path();
        let apps = paths::apps_config_home();
        let targets = self.color_targets();
        let colors_line =
            targets.iter().find(|t| t.id == "hyprland").map(|t| t.line.clone()).unwrap_or_default();
        let mut edits = Vec::new();
        let mut seen: Vec<PathBuf> = Vec::new();

        // The Hyprland config, every file of it.
        if config.exists() {
            for part in crate::config_tree::read(&config).parts {
                let out = crate::uninstall::hyprland_file(&part.text, &colors_line)?;
                seen.push(part.path.clone());
                if out.text != part.text {
                    edits.push(Edit {
                        path: part.path,
                        before: part.text,
                        after: out.text,
                        what: out.what,
                    });
                }
            }
        }

        // QT_STYLE_OVERRIDE, taken out of the shell's files.
        for source in self.qt_style_sources() {
            if seen.contains(&source.path) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&source.path) else { continue };
            let after = qt_style::put_back(source.kind, &text);
            if after != text {
                seen.push(source.path.clone());
                edits.push(Edit {
                    path: source.path,
                    before: text,
                    after,
                    what: vec!["QT_STYLE_OVERRIDE put back".into()],
                });
            }
        }

        // The other apps' lines that load its colors.
        let mut kept = Vec::new();
        for t in &targets {
            let Ok(text) = std::fs::read_to_string(&t.config) else { continue };
            // Its own colors, where they were handed over to the scheme.
            let handed = colors::adopt::Kind::of(t.id).is_some();
            let own = if handed { colors::adopt::give_back(&text) } else { text.clone() };
            let mut what = Vec::new();
            if own != text {
                what.push(format!("{}'s own colors put back", t.name));
            }
            // The app's shapes for libadwaita, loaded beside them.
            let shapes = t.id == "gtk4" && colors::gtk_theme::loads_shapes(&own);
            let own = if shapes {
                what.push("Custard's look for libadwaita apps".into());
                let line = colors::gtk_theme::shapes_line();
                crate::uninstall::drop_lines(&own, |l| l == line)
            } else {
                own
            };
            let after = if !t.wired {
                own.clone()
            } else if by_a_line(t.id) && !t.line.trim().is_empty() {
                let line = t.line.trim();
                crate::uninstall::drop_lines(&own, |l| l == line)
            } else if matches!(t.id, "qt6ct" | "qt5ct") {
                toolkits::ini_set(&text, "Appearance", &[("custom_palette", "false")])
            } else if t.id == "claude" {
                let theme = std::fs::read_to_string(&t.file).unwrap_or_default();
                colors::claude::drop_theme(
                    &text,
                    self.settings.claude_theme_was.as_deref(),
                    &theme,
                )?
            } else {
                if !matches!(t.id, "hyprland" | "bar") {
                    kept.push(format!(
                        "{} still uses hyprcustard's colors ({}): choose others there",
                        t.name,
                        paths::contract(&t.config)
                    ));
                }
                continue;
            };
            if after != text {
                if after != own {
                    what.push(if t.id == "claude" {
                        "Claude Code back on the theme it had".into()
                    } else if t.replaces {
                        format!(
                            "{}'s line that loads its colors (your old one is in the backups)",
                            t.name
                        )
                    } else {
                        format!("{}'s line that loads its colors", t.name)
                    });
                }
                edits.push(Edit { path: t.config.clone(), before: text, after, what });
            }
        }

        // Its fonts in fontconfig.
        let fonts = crate::fonts::fonts_conf(&apps);
        if let Ok(text) = std::fs::read_to_string(&fonts) {
            let after = crate::fonts::without_block(&text);
            if after != text {
                edits.push(Edit {
                    path: fonts,
                    before: text,
                    after,
                    what: vec!["its interface and monospace fonts".into()],
                });
            }
        }

        kept.push(
            "Themes, icons, cursors, fonts, default apps, the keyring and apps at login picked on its \
             pages: they are settings like any other, so change them there or in your apps"
                .into(),
        );
        let bar = crate::bar::dir(&apps);
        if bar.exists() {
            kept.push(format!(
                "The bar's files in {}, and the bar itself if it is running, until you log out",
                paths::contract(&bar)
            ));
        }
        kept.push(format!(
            "hyprcustard's own folder, {}, with your saved themes, settings and backups",
            paths::contract(&paths::app_config_dir())
        ));
        let confs = [crate::lock::conf(), crate::idle::conf()]
            .into_iter()
            .filter(|c| c.owner() == Owner::Ours)
            .collect();
        let night = Some(crate::night_light::Conf::of()).filter(|c| c.ours());
        Ok(Plan { edits, confs, night, kept })
    }

    /// The plan, once every file is checked before any is written: one that
    /// changed since it was read is left, and so is everything else.
    fn checked_removal_plan(&self) -> Result<Plan> {
        let plan = self.removal_plan()?;
        for e in &plan.edits {
            let now = std::fs::read_to_string(&e.path).unwrap_or_default();
            if now != e.before {
                return Err(Error::other(format!(
                    "{} changed while this ran; nothing was changed",
                    paths::contract(&e.path)
                )));
            }
        }
        paths::all_writable(plan.edits.iter().map(|e| e.path.as_path()))?;
        Ok(plan)
    }

    /// Take the app out: back each file up and write it, then read
    /// everything again.
    fn remove_all(&mut self) -> Result<String> {
        if self.guard.is_some() {
            return Err(Error::other(
                "Keep or undo the change waiting on the countdown first; nothing was changed",
            ));
        }
        // A file that cannot be written is found before anything is: the
        // switches below too, so it is all taken out or none of it.
        let ahead = self.removal_plan()?;
        paths::all_writable(
            ahead
                .edits
                .iter()
                .map(|e| e.path.as_path())
                .chain(ahead.confs.iter().map(|c| c.main.as_path()))
                .chain(ahead.night.iter().map(|c| c.main.as_path())),
        )?;
        // Following the wallpaper also runs at login outside Hyprland's
        // config: stopped first, the way its own switch does.
        let following = colors::follow::following();
        if following.is_some() {
            self.stop_following()?;
        }
        let plan = match self.checked_removal_plan() {
            Ok(plan) => plan,
            Err(e) => {
                // Nothing was changed, so following goes on as it was.
                if let Some(colors) = following {
                    let _ = colors::follow::write_snapshot(&colors);
                    let _ = self.install_watcher(&colors.start_with);
                }
                return Err(e);
            }
        };
        let keep = self.settings.backups_to_keep.max(1);
        for e in &plan.edits {
            paths::backup(&e.path, keep)?;
            paths::write_atomic(&e.path, &e.after)?;
        }
        // Its line is out by now, so this is only the file it loaded.
        colors::gtk_theme::drop_shapes(&paths::apps_config_home(), keep)?;
        for c in &plan.confs {
            let left = c.take_out(keep)?;
            if c.program == "hypridle" {
                let theirs = left != Left::Nothing && crate::idle::running();
                crate::idle::run_later(if theirs {
                    crate::idle::Run::Restart
                } else {
                    crate::idle::Run::Stop
                });
            }
        }
        if let Some(night) = &plan.night {
            let back = night.take_out()?;
            if crate::night_light::running() {
                use crate::night_light::{run_later, Run};
                run_later(if back { Run::Restart } else { Run::Stop });
            }
            self.settings.night.schedule = false;
            self.settings.save()?;
        }
        self.removal = None;
        self.reload_from_disk()?;
        self.refresh_desk();
        let n = plan.edits.len() + plan.confs.len() + usize::from(plan.night.is_some());
        Ok(if n == 0 {
            "hyprcustard had nothing in your config to take out".into()
        } else {
            format!(
                "Took hyprcustard out of {n} {}, backed up first in {}. Reload Hyprland, or log \
                 in again, to be back on your own settings",
                plural(n),
                paths::contract(&paths::backup_dir())
            )
        })
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        "file"
    } else {
        "files"
    }
}
