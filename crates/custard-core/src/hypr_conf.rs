//! The configs of Hyprland's own programs that hyprcustard can fill in:
//! hyprlock's and hypridle's.
//!
//! Each program reads one file, and it may be the user's. So the app writes
//! a file of its own beside it, and the program's file only loads that one:
//! a few lines the app puts there when the user asks, with room under them
//! for settings of their own. A config that was there before is set aside
//! whole, under another name, and comes back when the app's is taken out.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::paths;

/// Whose config a program runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Owner {
    /// There is none, so the program quits as soon as it starts.
    #[default]
    None,
    /// It loads the app's file.
    Ours,
    /// The user's own, which the app leaves alone.
    Theirs,
}

/// One program's config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conf {
    /// The program: `hyprlock` or `hypridle`.
    pub program: &'static str,
    /// The file the program reads.
    pub main: PathBuf,
    /// The app's file, which `main` loads.
    pub ours: PathBuf,
}

/// The first line of what the app puts in `main`. The whole of it is in
/// [`Conf::lines`].
const NOTE: &str = "# Set up by hyprcustard, which writes the file loaded here.";
const NOTE_MORE: &str = "# Settings of your own go below that line.";

impl Conf {
    /// The config of `program`, in `$XDG_CONFIG_HOME/hypr`, where both
    /// programs look first.
    pub fn of(program: &'static str) -> Conf {
        Conf::under(&paths::apps_config_home(), program)
    }

    /// [`Conf::of`] under another config home.
    pub fn under(config_home: &Path, program: &'static str) -> Conf {
        let dir = config_home.join("hypr");
        Conf {
            program,
            main: dir.join(format!("{program}.conf")),
            ours: dir.join(format!("hyprcustard-{program}.conf")),
        }
    }

    /// Where a config of the user's waits while the app's is in use.
    pub fn aside(&self) -> PathBuf {
        self.main.with_file_name(format!("{}.conf.yours", self.program))
    }

    /// The line that loads the app's file. A `#` would start a comment in
    /// these files, and is written twice to mean itself.
    fn load(&self) -> String {
        format!("source = {}", self.ours.to_string_lossy().replace('#', "##"))
    }

    fn lines(&self) -> String {
        format!("{NOTE}\n{NOTE_MORE}\n{}\n", self.load())
    }

    /// Whose config is in use.
    pub fn owner(&self) -> Owner {
        let Ok(text) = std::fs::read_to_string(&self.main) else {
            // Unreadable is still theirs.
            return if self.main.exists() { Owner::Theirs } else { Owner::None };
        };
        if self.loads(&text) {
            Owner::Ours
        } else {
            Owner::Theirs
        }
    }

    fn loads(&self, text: &str) -> bool {
        let name = self.ours.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        text.lines().any(|l| {
            let t = l.trim_start();
            t.starts_with("source") && t.split('#').next().is_some_and(|t| t.contains(name))
                || t == self.load()
        })
    }

    /// Write the app's file, and have the program's load it. A config of
    /// the user's is moved aside first. Returns where it went.
    pub fn set_up(&self, text: &str) -> Result<Option<PathBuf>> {
        self.write(text)?;
        match self.owner() {
            Owner::Ours => Ok(None),
            Owner::None => {
                paths::write_atomic(&self.main, &self.lines())?;
                Ok(None)
            }
            Owner::Theirs => {
                let aside = self.aside();
                if aside.symlink_metadata().is_ok() {
                    return Err(Error::other(format!(
                        "{} is there already, from an earlier time yours was set aside. Move or \
                         rename it, so nothing of yours is written over, and try again",
                        paths::contract(&aside)
                    )));
                }
                std::fs::rename(&self.main, &aside).map_err(|e| Error::io(&self.main, e))?;
                if let Err(e) = paths::write_atomic(&self.main, &self.lines()) {
                    // Never leave them with no config at all.
                    let _ = std::fs::rename(&aside, &self.main);
                    return Err(e);
                }
                Ok(Some(aside))
            }
        }
    }

    /// Write the app's file when it says something else. Returns whether it
    /// did.
    pub fn write(&self, text: &str) -> Result<bool> {
        if cfg!(test) {
            assert!(
                self.ours.starts_with(std::env::temp_dir()),
                "a test would write {}",
                self.ours.display()
            );
        }
        if std::fs::read_to_string(&self.ours).ok().as_deref() == Some(text) {
            return Ok(false);
        }
        paths::write_atomic(&self.ours, text)?;
        Ok(true)
    }

    /// `text`, the program's file, without the lines the app put in it.
    pub fn without_ours(&self, text: &str) -> String {
        let load = self.load();
        crate::uninstall::drop_lines(text, |l| l == NOTE || l == NOTE_MORE || l == load)
    }

    /// Stop using the app's file: its lines come out of the program's, and
    /// the user's config goes back in its place. With settings of the
    /// user's under the app's lines, those stay, backed up first. Says what
    /// the program is left with.
    pub fn take_out(&self, backups: usize) -> Result<Left> {
        if self.owner() != Owner::Ours {
            return Err(Error::other(format!(
                "{} does not use hyprcustard's file",
                paths::contract(&self.main)
            )));
        }
        let text = paths::read_to_string(&self.main)?;
        let rest = self.without_ours(&text);
        let aside = self.aside();
        let left = if !rest.trim().is_empty() {
            paths::backup(&self.main, backups)?;
            paths::write_atomic(&self.main, &rest)?;
            Left::Added
        } else if aside.symlink_metadata().is_ok() {
            std::fs::rename(&aside, &self.main).map_err(|e| Error::io(&aside, e))?;
            Left::Theirs
        } else {
            std::fs::remove_file(&self.main).map_err(|e| Error::io(&self.main, e))?;
            Left::Nothing
        };
        // Nothing loads it any more, so a leftover does no harm.
        let _ = std::fs::remove_file(&self.ours);
        Ok(left)
    }
}

/// What a program is left with once the app's config is out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// No config, as before.
    Nothing,
    /// The config the user had before, put back.
    Theirs,
    /// The settings the user wrote under the app's lines.
    Added,
}

/// `text` as a value in one of these files: on one line, with no `#`
/// starting a comment.
pub fn value(text: &str) -> String {
    text.replace(['\n', '\r'], " ").replace('#', "##")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conf() -> (tempfile::TempDir, Conf) {
        let dir = tempfile::tempdir().unwrap();
        let conf = Conf::under(dir.path(), "hyprlock");
        (dir, conf)
    }

    #[test]
    fn with_none_before_it_leaves_none_behind() {
        let (_dir, c) = conf();
        assert_eq!(c.owner(), Owner::None);
        assert_eq!(c.set_up("a = 1\n").unwrap(), None);
        assert_eq!(c.owner(), Owner::Ours);
        let main = std::fs::read_to_string(&c.main).unwrap();
        assert!(main.contains(&format!("source = {}\n", c.ours.display())), "{main}");
        assert_eq!(std::fs::read_to_string(&c.ours).unwrap(), "a = 1\n");
        // Again changes nothing but the text.
        assert_eq!(c.set_up("a = 2\n").unwrap(), None);
        assert_eq!(std::fs::read_to_string(&c.main).unwrap(), main);
        assert!(!c.write("a = 2\n").unwrap());

        assert_eq!(c.take_out(3).unwrap(), Left::Nothing);
        assert!(!c.main.exists() && !c.ours.exists());
        assert!(c.take_out(3).is_err(), "there is nothing to take out");
    }

    #[test]
    fn a_config_of_theirs_comes_back_as_it_was() {
        let (_dir, c) = conf();
        std::fs::create_dir_all(c.main.parent().unwrap()).unwrap();
        // A comment that names the app's file does not load it.
        let mine = "# source = hyprcustard-hyprlock.conf\nbackground {\n}\n";
        std::fs::write(&c.main, mine).unwrap();
        assert_eq!(c.owner(), Owner::Theirs);
        assert_eq!(c.set_up("x\n").unwrap(), Some(c.aside()));
        assert_eq!(c.owner(), Owner::Ours);
        assert_eq!(std::fs::read_to_string(c.aside()).unwrap(), mine);
        assert_eq!(c.take_out(3).unwrap(), Left::Theirs);
        assert_eq!(std::fs::read_to_string(&c.main).unwrap(), mine);
        assert!(!c.aside().exists());
    }

    #[test]
    fn one_set_aside_before_is_never_written_over() {
        let (_dir, c) = conf();
        std::fs::create_dir_all(c.main.parent().unwrap()).unwrap();
        std::fs::write(&c.main, "new\n").unwrap();
        std::fs::write(c.aside(), "old\n").unwrap();
        let e = c.set_up("x\n").unwrap_err().to_string();
        assert!(e.contains("hyprlock.conf.yours"), "{e}");
        assert_eq!(std::fs::read_to_string(&c.main).unwrap(), "new\n");
        assert_eq!(std::fs::read_to_string(c.aside()).unwrap(), "old\n");
    }

    #[test]
    fn settings_added_under_the_line_stay() {
        let (_dir, c) = conf();
        c.set_up("x\n").unwrap();
        let main = std::fs::read_to_string(&c.main).unwrap();
        std::fs::write(&c.main, format!("{main}\ngeneral {{\n    grace = 2\n}}\n")).unwrap();
        assert_eq!(c.owner(), Owner::Ours);
        assert_eq!(c.take_out(3).unwrap(), Left::Added);
        let left = std::fs::read_to_string(&c.main).unwrap();
        assert_eq!(left.trim(), "general {\n    grace = 2\n}");
        assert_eq!(c.owner(), Owner::Theirs);
    }

    #[test]
    fn a_hash_in_a_path_is_not_a_comment() {
        let dir = tempfile::tempdir().unwrap();
        let c = Conf::under(&dir.path().join("c#1"), "hypridle");
        c.set_up("x\n").unwrap();
        assert!(std::fs::read_to_string(&c.main).unwrap().contains("c##1"));
        assert_eq!(c.owner(), Owner::Ours);
        assert_eq!(c.take_out(3).unwrap(), Left::Nothing);
        assert_eq!(value("a#b\nc"), "a##b c");
    }
}
