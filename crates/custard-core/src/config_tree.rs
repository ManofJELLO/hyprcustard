//! The user's Hyprland config as the files it is made of: `hyprland.lua`,
//! then every file it pulls in with `require` or `dofile`, depth first, in
//! the order Hyprland runs them.
//!
//! Hyprland finds a module the way Lua does, from the main config's folder:
//! `require("a.b")` is `<dir>/a/b.lua`, else `<dir>/a/b/init.lua`, whichever
//! file the call is in (checked against 0.57.2's `package.path`). A module
//! loads once, however often it is required.
//!
//! Only files inside the config's folder are followed: those are the user's
//! own, which the app may comment lines out of. A call whose file is worked
//! out as Hyprland runs, such as `require("themes." .. name)`, cannot be
//! followed by reading; it is listed in [`Tree::unfollowed`] so the app can
//! say what it could not see.

use std::path::{Path, PathBuf};

use crate::import::{long_bracket, skip_long, strip_comments};

/// One file of the config.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Where it is.
    pub path: PathBuf,
    /// Its path from the config's folder, as the app shows it: empty for
    /// `hyprland.lua` itself.
    pub name: String,
    /// What is in it.
    pub text: String,
}

/// A `require` or `dofile` that could not be followed.
#[derive(Debug, Clone, PartialEq)]
pub struct Unfollowed {
    /// The file it is in, as [`Part::name`].
    pub file: String,
    /// Its line, from 1.
    pub line: usize,
    /// The call, as written.
    pub call: String,
}

/// The whole config.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    /// `hyprland.lua` first, then what it loads.
    pub parts: Vec<Part>,
    /// What could not be followed.
    pub unfollowed: Vec<Unfollowed>,
}

impl Tree {
    /// The files besides `hyprland.lua`.
    pub fn others(&self) -> &[Part] {
        self.parts.get(1..).unwrap_or_default()
    }

    /// `parse` run over every file, each item told which file it is from.
    pub fn gather<T>(
        &self,
        parse: impl Fn(&str) -> Vec<T>,
        mut tag: impl FnMut(&mut T, &str),
    ) -> Vec<T> {
        let mut out = Vec::new();
        for part in &self.parts {
            let mut items = parse(&part.text);
            for item in &mut items {
                tag(item, &part.name);
            }
            out.extend(items);
        }
        out
    }
}

/// How deep `require`s may nest before the rest is ignored.
const MAX_DEPTH: usize = 8;

/// Read the config at `main` and what it loads. A `main` that cannot be read
/// gives an empty tree.
pub fn read(main: &Path) -> Tree {
    let mut tree = Tree::default();
    let Some(root) = main.parent() else { return tree };
    visit(main, root, 0, &mut tree);
    tree
}

fn visit(path: &Path, root: &Path, depth: usize, tree: &mut Tree) {
    // The same file reached as a module and as a path, or through a link,
    // is read once.
    let real = path.canonicalize().ok();
    let same = |p: &Path| p == path || (real.is_some() && p.canonicalize().ok() == real);
    if depth > MAX_DEPTH || tree.parts.iter().any(|p| same(&p.path)) {
        return;
    }
    let Ok(text) = crate::paths::read_to_string(path) else { return };
    let name = if depth == 0 { String::new() } else { name_in(path, root) };
    let calls = includes(&text);
    tree.parts.push(Part { path: path.to_path_buf(), name: name.clone(), text });
    for call in calls {
        match call {
            Include::Module(m) => {
                // A module that is not the user's (a library on Lua's own
                // path) is none of the app's business.
                if let Some(p) = module_path(&m, root) {
                    visit(&p, root, depth + 1, tree);
                }
            }
            // hyprcustard's own colors and title bars files are the app's,
            // not the user's, wherever they are.
            Include::File(f, ..)
                if Path::new(&f).file_name().is_some_and(|n| {
                    n == crate::colors::targets::HYPR_FILE || n == crate::titlebars::STYLE_FILE
                }) => {}
            Include::File(f, line, call) => match file_path(&f, root) {
                Some(p) => visit(&p, root, depth + 1, tree),
                None => tree.unfollowed.push(Unfollowed { file: name.clone(), line, call }),
            },
            Include::Unknown(line, call) => {
                tree.unfollowed.push(Unfollowed { file: name.clone(), line, call });
            }
        }
    }
}

/// `path` from the config's folder, with `/` between the parts.
fn name_in(path: &Path, root: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

/// Where Hyprland finds module `m`, when that is inside `root`.
fn module_path(m: &str, root: &Path) -> Option<PathBuf> {
    if m.is_empty() || m.contains("..") {
        return None;
    }
    let rel = m.replace('.', "/");
    [root.join(format!("{rel}.lua")), root.join(rel).join("init.lua")]
        .into_iter()
        .find(|p| p.is_file())
}

/// The file `dofile(f)` runs, when it is inside `root`. A relative path is
/// taken from the config's folder (Hyprland's own working folder is not
/// known); one that is not there there counts as not followed.
///
/// Inside is judged by the path as written, the way `require` is: a file
/// linked in from a dotfiles repo (Stow and the like) is the user's. A path
/// into the folder a linked config folder points to counts too.
fn file_path(f: &str, root: &Path) -> Option<PathBuf> {
    let p = crate::paths::expand(f);
    let p = lexical(&if p.is_absolute() { p } else { root.join(p) });
    if !p.is_file() {
        return None;
    }
    if p.starts_with(lexical(root)) {
        return Some(p);
    }
    let real = p.canonicalize().ok()?;
    real.starts_with(root.canonicalize().ok()?).then_some(real)
}

/// `.` and `..` worked out from the path's own text, links left alone.
fn lexical(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// One `require` or `dofile` in a file.
#[derive(Debug, Clone, PartialEq)]
pub enum Include {
    /// `require` of a module name, written out.
    Module(String),
    /// `dofile` or `loadfile` of a path, written out: the path, its line,
    /// and the call.
    File(String, usize, String),
    /// Either, of something worked out as it runs: its line and the call.
    Unknown(usize, String),
}

/// The `require`, `dofile` and `loadfile` calls in `text`, in order, outside
/// comments. `require "x"`, `require("x")` and `pcall(require, "x")` all
/// count.
pub fn includes(text: &str) -> Vec<Include> {
    let code = strip_comments(text);
    let b = code.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    let mut quote: Option<u8> = None;
    while i < b.len() {
        let c = b[i];
        if let Some(q) = quote {
            if c == b'\\' {
                i += 1;
            } else if c == q || c == b'\n' {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == b'"' || c == b'\'' {
            quote = Some(c);
            i += 1;
            continue;
        }
        // `[[…]]`, a string too, over as many lines as it likes.
        if let Some((level, body)) = long_bracket(b, i) {
            i = skip_long(b, body, level);
            continue;
        }
        let word_start =
            i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || b[i - 1] == b'.');
        let found = ["require", "dofile", "loadfile"]
            .into_iter()
            // As bytes: outside a string `i` can still be inside a letter.
            .find(|w| word_start && b[i..].starts_with(w.as_bytes()) && !ident(b.get(i + w.len())));
        let Some(word) = found else {
            i += 1;
            continue;
        };
        let line = code[..i].matches('\n').count() + 1;
        let after = i + word.len();
        // The argument: `(…)`, `"…"`, or, after `pcall(require,`, the next one.
        let mut rest = code[after..].trim_start();
        let called = rest.starts_with('(') || rest.starts_with('"') || rest.starts_with('\'');
        let via_pcall = rest.starts_with(',') && code[..i].trim_end().ends_with('(');
        if !called && !via_pcall {
            // `local r = require`: not a call.
            i = after;
            continue;
        }
        rest = rest.trim_start_matches(['(', ',']).trim_start();
        let end = rest.find(['\n', ')']).unwrap_or(rest.len());
        let call =
            format!("{word}{}", &code[after..after + (code[after..].len() - rest.len()) + end])
                .trim()
                .to_string();
        let call = if call.ends_with(')') || !code[after..].trim_start().starts_with('(') {
            call
        } else {
            format!("{call})")
        };
        match literal(rest) {
            Some(arg) if word == "require" => out.push(Include::Module(arg)),
            Some(arg) => out.push(Include::File(arg, line, call)),
            None => out.push(Include::Unknown(line, call)),
        }
        i = after;
    }
    out
}

fn ident(c: Option<&u8>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

/// A quoted string that is the whole argument: `"a.b"` followed by `)`, `,`
/// or the end of the line, not by `..`.
fn literal(s: &str) -> Option<String> {
    let q = s.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let end = s[1..].find(q)? + 1;
    // Spaces only: a newline ends the call, and what follows is not its.
    let after = s[end + 1..].trim_start_matches([' ', '\t']);
    let whole = after.is_empty() || after.starts_with([')', ',', '\n', ';']);
    whole.then(|| s[1..end].to_string()).filter(|a| !a.contains('\\'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, name: &str, text: &str) {
        let p = root.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn every_way_of_writing_an_include_is_found() {
        let found = includes(
            "require(\"configs\")\nrequire 'binds'\nlocal ok = pcall(require, \"extra.colors\")\n\
             dofile(os.getenv(\"HOME\") .. \"/x.lua\")\nrequire(\"themes.\" .. Theme)\n\
             -- require(\"commented\")\nlocal s = \"require('in a string')\"\nmyrequire(\"no\")\n\
             local r = require\n",
        );
        assert_eq!(found[0], Include::Module("configs".into()));
        assert_eq!(found[1], Include::Module("binds".into()));
        assert_eq!(found[2], Include::Module("extra.colors".into()));
        assert!(matches!(&found[3], Include::Unknown(4, c) if c.starts_with("dofile(os.getenv")));
        assert!(matches!(&found[4], Include::Unknown(5, c) if c.contains("Theme")));
        assert_eq!(found.len(), 5, "{found:?}");
    }

    #[test]
    fn long_strings_and_other_alphabets_are_read_past() {
        let found = includes(
            "hl.exec_cmd([[notify-send \"caf\u{e9} \u{4f60}\u{597d}\" require(\"no\")]])\n\
             x = [==[ it's ]] require(\"nor this\") ]==]\nna\u{ef}ve = 1\nrequire(\"binds\")\n\
             t[t[1]] = 2\nrequire(\"looks\")\n",
        );
        assert_eq!(
            found,
            [Include::Module("binds".into()), Include::Module("looks".into())],
            "{found:?}"
        );
    }

    #[test]
    fn a_split_config_is_read_in_the_order_hyprland_runs_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "hyprland.lua",
            "require(\"configs\")\nrequire(\"looks\")\nrequire(\"themes.\" .. T)\n",
        );
        // `configs` is a folder with an init.lua, which pulls in its parts.
        write(root, "configs/init.lua", "require(\"configs.binds\")\nrequire(\"configs.rules\")\n");
        write(root, "configs/binds.lua", "hl.bind(\"SUPER + Q\", hl.dsp.exec_cmd(\"kitty\"))\n");
        // Required twice: loaded once.
        write(root, "configs/rules.lua", "require(\"configs.binds\")\n");
        write(
            root,
            "looks.lua",
            "dofile(\"/etc/passwd\")\nhl.config({ general = { gaps_in = 3 } })\n",
        );
        let tree = read(&root.join("hyprland.lua"));
        let names: Vec<&str> = tree.parts.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            ["", "configs/init.lua", "configs/binds.lua", "configs/rules.lua", "looks.lua"]
        );
        // A file outside the config's folder is not followed, and is said.
        let calls: Vec<(&str, usize)> =
            tree.unfollowed.iter().map(|u| (u.file.as_str(), u.line)).collect();
        // In the order Hyprland meets them: looks.lua runs before line 3.
        assert_eq!(calls, [("looks.lua", 1), ("", 3)]);
        assert_eq!(tree.others().len(), 4);
    }

    #[test]
    fn a_file_linked_in_from_a_dotfiles_repo_is_followed_once() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("hypr");
        write(&dir.path().join("dots"), "look.lua", "hl.config({ general = { gaps_in = 3 } })\n");
        write(&root, "hyprland.lua", "dofile(\"look.lua\")\nrequire(\"look\")\n");
        std::os::unix::fs::symlink(dir.path().join("dots/look.lua"), root.join("look.lua"))
            .unwrap();
        let tree = read(&root.join("hyprland.lua"));
        assert!(tree.unfollowed.is_empty(), "{:?}", tree.unfollowed);
        let names: Vec<&str> = tree.parts.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["", "look.lua"]);
    }

    #[test]
    fn a_library_from_luas_own_path_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "hyprland.lua", "local json = require(\"dkjson\")\n");
        let tree = read(&dir.path().join("hyprland.lua"));
        assert_eq!(tree.parts.len(), 1);
        assert!(tree.unfollowed.is_empty());
    }

    #[test]
    fn the_apps_own_colors_file_is_not_part_of_the_users_config() {
        let dir = tempfile::tempdir().unwrap();
        let colors = dir.path().join("hyprcustard-colors.lua");
        write(
            dir.path(),
            "hyprland.lua",
            &format!("pcall(dofile, {:?})  -- hyprcustard colors\n", colors.to_string_lossy()),
        );
        write(
            dir.path(),
            "hyprcustard-colors.lua",
            "hl.config({ general = { border_size = 2 } })\n",
        );
        let tree = read(&dir.path().join("hyprland.lua"));
        assert_eq!(
            tree.parts.len(),
            1,
            "{:?}",
            tree.others().iter().map(|p| &p.name).collect::<Vec<_>>()
        );
        assert!(tree.unfollowed.is_empty());
        // Written for another home, it is still the app's.
        write(
            dir.path(),
            "hyprland.lua",
            "pcall(dofile, \"/elsewhere/.config/hypr/hyprcustard-colors.lua\")  -- hyprcustard colors\n",
        );
        let tree = read(&dir.path().join("hyprland.lua"));
        assert_eq!(tree.parts.len(), 1);
        assert!(tree.unfollowed.is_empty(), "{:?}", tree.unfollowed);
    }
}
