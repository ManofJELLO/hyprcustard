//! Where things live, and how to write to them without losing anything.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// `$XDG_CONFIG_HOME` or `~/.config`.
pub fn config_home() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(".config"))
}

/// Where other apps' configs are looked for — `$XDG_CONFIG_HOME` — for the
/// Colors page, which writes beside them.
///
/// A unit test gets a throwaway directory instead, for the same reason as
/// [`app_config_dir`]: a test must never write into someone's real waybar or
/// kitty config.
pub fn apps_config_home() -> PathBuf {
    if cfg!(test) {
        return app_config_dir().join("xdg");
    }
    config_home()
}

/// `$XDG_DATA_HOME` or `~/.local/share`.
pub fn data_home() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(
        || dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(".local/share"),
    )
}

/// `~/.config/hypr`.
pub fn hypr_dir() -> PathBuf {
    config_home().join("hypr")
}

/// `~/.config/hypr/hyprland.lua`.
pub fn default_lua_config() -> PathBuf {
    hypr_dir().join("hyprland.lua")
}

/// `~/.config/hypr/shaders`.
pub fn default_shader_dir() -> PathBuf {
    hypr_dir().join("shaders")
}

/// `~/.config/hyprcustard`, where this app keeps its own settings.
///
/// `CUSTARD_CONFIG_DIR` overrides it, which is what to set when running the app
/// against a throwaway configuration rather than your real one.
pub fn app_config_dir() -> PathBuf {
    match std::env::var_os("CUSTARD_CONFIG_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        // A unit test must never reach the real directory. They used to: a
        // save with `backups_to_keep = 0` pruned every real backup of
        // hyprland.lua, and the first anyone knew was that they were gone.
        _ if cfg!(test) => test_config_dir(),
        _ => config_home().join("hyprcustard"),
    }
}

#[cfg(not(test))]
fn test_config_dir() -> PathBuf {
    unreachable!("only in unit tests")
}

/// The folder unit tests share, or the calling test's own once it has asked
/// for one with [`own_config_dir`].
#[cfg(test)]
fn test_config_dir() -> PathBuf {
    let shared = std::env::temp_dir().join(format!("hyprcustard-test-{}", std::process::id()));
    if OWN_DIR.get() {
        return shared.join(format!("{:?}", std::thread::current().id()));
    }
    shared
}

#[cfg(test)]
thread_local! {
    static OWN_DIR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Give this test a config folder of its own. Tests run side by side, and
/// two sessions writing the same files failed each other now and then. Not
/// for a test whose threads need the folder too: they see the shared one.
#[cfg(test)]
pub(crate) fn own_config_dir() {
    OWN_DIR.set(true);
}

/// `~/.config/hyprwindowshade-gui`, where this app's predecessor kept its
/// settings and themes.
fn legacy_app_config_dir() -> PathBuf {
    config_home().join("hyprwindowshade-gui")
}

/// Carry `settings.toml` and `themes/` over from hyprwindowshade-gui, once.
///
/// Runs only while this app has neither settings nor themes of its own, so it
/// never overwrites anything, and does nothing when `CUSTARD_CONFIG_DIR` points
/// the app somewhere else. An empty `backups/` does not count as configuration. Backups stay behind: they belong to the old app's
/// history, and the next save starts a fresh set here. Returns what was copied.
pub fn adopt_legacy_config() -> Vec<PathBuf> {
    if std::env::var_os("CUSTARD_CONFIG_DIR").is_some_and(|d| !d.is_empty()) {
        return Vec::new();
    }
    adopt_from(&legacy_app_config_dir(), &app_config_dir())
}

fn adopt_from(old: &Path, new: &Path) -> Vec<PathBuf> {
    let mut copied = Vec::new();
    if new.join("settings.toml").exists() || new.join("themes").exists() || !old.is_dir() {
        return copied;
    }
    let settings = old.join("settings.toml");
    if settings.is_file() && std::fs::create_dir_all(new).is_ok() {
        let dest = new.join("settings.toml");
        if std::fs::copy(&settings, &dest).is_ok() {
            copied.push(dest);
        }
    }
    if let Ok(entries) = std::fs::read_dir(old.join("themes")) {
        let themes = new.join("themes");
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if !path.is_file() || std::fs::create_dir_all(&themes).is_err() {
                continue;
            }
            let dest = themes.join(entry.file_name());
            if std::fs::copy(&path, &dest).is_ok() {
                copied.push(dest);
            }
        }
    }
    copied
}

/// Where backups of edited files go.
pub fn backup_dir() -> PathBuf {
    app_config_dir().join("backups")
}

/// Find an executable on PATH.
///
/// Used to decide whether an optional helper — a terminal emulator, a wallpaper
/// tool — is available before offering something that depends on it.
pub fn which(program: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    std::env::split_paths(&std::env::var_os("PATH")?).find_map(|dir| {
        let candidate = dir.join(program);
        let executable = std::fs::metadata(&candidate)
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false);
        executable.then_some(candidate)
    })
}

/// Expand a leading `~` and return an absolute path.
pub fn expand(path: &str) -> PathBuf {
    let path = path.trim();
    if path == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    }
    if let Some(rest) = path.strip_prefix("~/") {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(rest);
    }
    PathBuf::from(path)
}

/// Replace a `$HOME` prefix with `~` for display.
pub fn contract(path: &Path) -> String {
    if let Some(home) = dirs::home_dir() {
        if let Ok(rest) = path.strip_prefix(&home) {
            return format!("~/{}", rest.display());
        }
    }
    path.display().to_string()
}

/// Copy `path` into the backup directory under a timestamped name, and prune
/// old copies of the same file beyond `keep`.
///
/// Returns the backup path, or `None` if the source does not exist yet.
pub fn backup(path: &Path, keep: usize) -> Result<Option<PathBuf>> {
    backup_into(&backup_dir(), path, keep)
}

/// [`backup`], into a directory of the caller's choosing.
///
/// Separate so the naming and pruning can be exercised without writing into
/// the real configuration directory.
fn backup_into(dir: &Path, path: &Path, keep: usize) -> Result<Option<PathBuf>> {
    // Keeping none means taking none — not taking one and then pruning every
    // older copy down to nothing, which is what this did.
    if keep == 0 || !path.exists() {
        return Ok(None);
    }
    std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;

    let stem = backup_stem(path);
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let mut dest = dir.join(format!("{stem}.{stamp}.bak"));
    // Two saves inside one second must not clobber each other.
    let mut n = 1;
    while dest.exists() {
        dest = dir.join(format!("{stem}.{stamp}-{n}.bak"));
        n += 1;
    }
    std::fs::copy(path, &dest).map_err(|e| Error::io(&dest, e))?;

    prune_backups(dir, &stem, keep)?;
    Ok(Some(dest))
}

/// A backup's name before its time: the file's whole path from home, `/`
/// turned to `%`, so two files of one name (GTK 3's and GTK 4's
/// `settings.ini`) are told apart and never prune each other's copies.
fn backup_stem(path: &Path) -> String {
    let shown = contract(path);
    let rel = shown.strip_prefix("~/").unwrap_or(&shown).trim_start_matches('/');
    let stem = rel.replace('/', "%");
    if stem.is_empty() {
        "file".into()
    } else {
        stem
    }
}

/// Whether `rest`, a backup's name after its stem and `.`, is only a time:
/// `20260918-071638.bak` or `20260918-071638-1.bak`. Not another file's
/// copy whose name merely starts the same, such as `hyprland.lua.bak`.
fn is_stamp(rest: &str) -> bool {
    let Some(rest) = rest.strip_suffix(".bak") else { return false };
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    let mut bits = rest.splitn(3, '-');
    let (Some(date), Some(time)) = (bits.next(), bits.next()) else { return false };
    digits(date, 8)
        && digits(time, 6)
        && bits.next().is_none_or(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn prune_backups(dir: &Path, stem: &str, keep: usize) -> Result<()> {
    let prefix = format!("{stem}.");
    let mut mine: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| Error::io(dir, e))?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .map(|n| {
                    let n = n.to_string_lossy();
                    n.strip_prefix(&prefix).is_some_and(is_stamp)
                })
                .unwrap_or(false)
        })
        .collect();
    if mine.len() <= keep {
        return Ok(());
    }
    mine.sort_by_key(|p| {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        backup_order(&name, &prefix)
    });
    let excess = mine.len() - keep;
    for p in mine.into_iter().take(excess) {
        let _ = std::fs::remove_file(p);
    }
    Ok(())
}

/// Sort key for a backup's file name: when it was taken, then which one it was
/// within that second.
///
/// The counter cannot be compared as text. A name is `stem.20260918-071638.bak`
/// or, for the second save inside one second, `stem.20260918-071638-1.bak` —
/// and `-` sorts before `.`, so as plain strings the newer copy looks like the
/// older one and pruning would throw away the wrong file.
fn backup_order(name: &str, prefix: &str) -> (String, u32) {
    let rest = name.strip_prefix(prefix).unwrap_or(name);
    let rest = rest.strip_suffix(".bak").unwrap_or(rest);
    // The timestamp itself contains one `-`, between the date and the time.
    let mut bits = rest.splitn(3, '-');
    let date = bits.next().unwrap_or_default();
    let time = bits.next().unwrap_or_default();
    // No counter means the first copy taken that second.
    let seq = bits.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (format!("{date}-{time}"), seq)
}

/// Why a file cannot be written, when it cannot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unwritable {
    /// It is in the Nix store, put there by Home Manager or NixOS.
    Nix,
    /// It, or the folder it is in, is read-only to this user.
    ReadOnly,
}

/// The file a write to `path` lands in: the one a symlink points to, so a
/// file linked from a dotfiles repo (GNU Stow and the like) or from the Nix
/// store is written where it lives, never replaced by a copy.
pub fn write_target(path: &Path) -> PathBuf {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => std::fs::canonicalize(path)
            .unwrap_or_else(|_| dangling_target(path).unwrap_or_else(|| path.to_path_buf())),
        _ => path.to_path_buf(),
    }
}

/// Where a link whose file is missing points, followed link by link, so a
/// write creates that file and the link stays a link.
fn dangling_target(path: &Path) -> Option<PathBuf> {
    let mut at = path.to_path_buf();
    for _ in 0..40 {
        // The end of the chain: a file that is not there yet, or is.
        if !std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            return Some(at);
        }
        let to = std::fs::read_link(&at).ok()?;
        at = if to.is_absolute() { to } else { at.parent()?.join(to) };
    }
    None
}

/// Whether `path`, an existing file, cannot be written here, and why: in the
/// Nix store, or without write permission on it or on its folder (an
/// atomic write renames into the folder).
pub fn unwritable(path: &Path) -> Option<Unwritable> {
    use std::os::unix::fs::MetadataExt;
    let target = write_target(path);
    if target.starts_with("/nix/store") {
        return Some(Unwritable::Nix);
    }
    let me = std::fs::metadata("/proc/self").map(|m| m.uid()).ok();
    // Write permission for this user: the owner's bit when it is theirs, the
    // others' bit otherwise. The group's is taken on trust, as the groups
    // this user is in are not at hand; a refusal then still reads plainly.
    let can_write = |p: &Path| match std::fs::metadata(p) {
        Ok(m) if Some(m.uid()) == me => m.mode() & 0o200 != 0,
        Ok(m) => m.mode() & 0o022 != 0,
        Err(_) => true,
    };
    let folder = target.parent().unwrap_or(Path::new("/"));
    (!can_write(&target) || !can_write(folder)).then_some(Unwritable::ReadOnly)
}

/// A refused write's message, in place of the bare "Permission denied".
pub fn refused(path: &Path, why: Unwritable) -> Error {
    Error::other(match why {
        Unwritable::Nix => format!(
            "{} is managed by Nix (Home Manager or NixOS): it is in the read-only Nix store, \
             so nothing was written. Make the change in your Nix configuration instead",
            contract(path)
        ),
        Unwritable::ReadOnly => format!(
            "{} is read-only, or its folder is, so nothing was written. Check its permissions",
            contract(path)
        ),
    })
}

/// An error for the first of `files` that cannot be written, so a change to
/// several is refused before any of them has it.
pub fn all_writable<'a>(files: impl IntoIterator<Item = &'a Path>) -> Result<()> {
    for path in files {
        if let Some(why) = unwritable(path) {
            return Err(refused(path, why));
        }
    }
    Ok(())
}

/// Write `contents` to `path` atomically: write a sibling temp file, fsync it,
/// then rename over the target. A symlink is followed: the file it points
/// to is written, and the link stays a link.
///
/// A half-written `hyprland.lua` is a broken session, so this never truncates
/// the real file.
pub fn write_atomic(path: &Path, contents: &str) -> Result<()> {
    write_atomic_bytes(path, contents.as_bytes())
}

/// [`write_atomic`], for bytes that are not text.
pub fn write_atomic_bytes(path: &Path, contents: &[u8]) -> Result<()> {
    let target = write_target(path);
    // Checked first: a rename needs only the folder, so it would replace a
    // file its owner made read-only.
    if let Some(why) = unwritable(&target) {
        return Err(refused(path, why));
    }
    let path = target.as_path();
    let plain = |e: std::io::Error, at: &Path| {
        use std::io::ErrorKind::{PermissionDenied, ReadOnlyFilesystem};
        if matches!(e.kind(), PermissionDenied | ReadOnlyFilesystem) {
            refused(path, Unwritable::ReadOnly)
        } else {
            Error::io(at, e)
        }
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    // A name of its own for every write: two writers saving the same file at
    // once — two threads, or the app and custard-watch — must not share a
    // temp file, or one renames the other's away and the second rename fails.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_extension(format!(
        "{}.{}-{n}.custard-tmp",
        path.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default(),
        std::process::id()
    ));

    {
        let mut f = std::fs::File::create(&tmp).map_err(|e| plain(e, &tmp))?;
        f.write_all(contents).map_err(|e| Error::io(&tmp, e))?;
        f.sync_all().map_err(|e| Error::io(&tmp, e))?;
    }

    // Keep the original file mode if there was one.
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }

    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        plain(e, path)
    })?;

    // Make the rename itself durable.
    //
    // The contents were fsynced before the rename and the rename is atomic, so
    // no crash can leave a half-written config either way. What the directory
    // fsync buys is the rename surviving a power cut: without it the new file
    // is on disk but the directory entry pointing at it may not be, and the
    // save silently rolls back to the previous version.
    //
    // Best-effort on purpose. If the directory cannot be opened or synced the
    // file is already written and renamed, and failing the save over it would
    // trade a small durability gap for a loud error about nothing.
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        if let Ok(dir) = std::fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(())
}

/// Read a file to a string, with the path in the error.
pub fn read_to_string(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|e| Error::io(path, e))
}

/// The text of a file about to be written again: empty where there is none
/// yet. One that is there and cannot be read (not UTF-8, no permission) is
/// an error, not an empty file: writing it again would lose what it holds.
pub fn read_or_empty(path: &Path) -> Result<String> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        other => other.map_err(|e| Error::io(path, e)),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_that_cannot_be_read_is_not_an_empty_one() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("gtk.css");
        assert_eq!(super::read_or_empty(&file).unwrap(), "");
        std::fs::write(&file, b"/* caf\xe9 */").unwrap();
        assert!(super::read_or_empty(&file).is_err());
    }

    #[test]
    fn a_write_through_a_symlink_lands_in_the_file_it_points_to() {
        // As GNU Stow links a dotfiles repo into ~/.config.
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("dots/hypr");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::write(repo.join("hyprland.lua"), "old\n").unwrap();
        let config = dir.path().join("config/hypr");
        std::fs::create_dir_all(&config).unwrap();
        let link = config.join("hyprland.lua");
        std::os::unix::fs::symlink(repo.join("hyprland.lua"), &link).unwrap();

        write_atomic(&link, "new\n").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(repo.join("hyprland.lua")).unwrap(), "new\n");
        assert!(unwritable(&link).is_none());
    }

    #[test]
    fn a_read_only_file_or_folder_is_refused_in_plain_words() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("hyprland.lua");
        std::fs::write(&file, "mine\n").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).unwrap();
        assert_eq!(unwritable(&file), Some(Unwritable::ReadOnly));
        // A rename would only need the folder: refused before it.
        let e = write_atomic(&file, "theirs\n").unwrap_err().to_string();
        assert!(e.contains("is read-only"), "{e}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine\n");

        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
        assert_eq!(unwritable(&file), Some(Unwritable::ReadOnly));
        let e = write_atomic(&file, "theirs\n").unwrap_err().to_string();
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(e.contains("is read-only"), "{e}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine\n");

        let nix = refused(Path::new("/home/u/.config/hypr/hyprland.lua"), Unwritable::Nix);
        assert!(nix.to_string().contains("managed by Nix"), "{nix}");
    }

    use super::*;

    #[test]
    fn expand_and_contract_are_inverse_for_home_paths() {
        let Some(home) = dirs::home_dir() else { return };
        let p = expand("~/x/y");
        assert_eq!(p, home.join("x/y"));
        assert_eq!(contract(&p), "~/x/y");
    }

    #[test]
    fn legacy_settings_and_themes_are_adopted_once() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("old");
        let new = root.path().join("new");
        std::fs::create_dir_all(old.join("themes")).unwrap();
        std::fs::create_dir_all(old.join("backups")).unwrap();
        std::fs::write(old.join("settings.toml"), "backups_to_keep = 3\n").unwrap();
        std::fs::write(old.join("themes/mine.toml"), "name = \"Mine\"\n").unwrap();
        std::fs::write(old.join("backups/hyprland.lua.1.bak"), "x").unwrap();

        // A backups directory alone, as a save or a test run leaves, is not
        // configuration and must not stop the adoption.
        std::fs::create_dir_all(new.join("backups")).unwrap();
        let copied = adopt_from(&old, &new);
        assert_eq!(copied.len(), 2, "{copied:?}");
        assert_eq!(
            std::fs::read_to_string(new.join("settings.toml")).unwrap(),
            "backups_to_keep = 3\n"
        );
        assert!(new.join("themes/mine.toml").is_file());
        assert!(!new.join("backups/hyprland.lua.1.bak").exists());

        // Once the new directory exists it is never touched again.
        std::fs::write(new.join("settings.toml"), "backups_to_keep = 7\n").unwrap();
        assert!(adopt_from(&old, &new).is_empty());
        assert_eq!(
            std::fs::read_to_string(new.join("settings.toml")).unwrap(),
            "backups_to_keep = 7\n"
        );
    }

    #[test]
    fn nothing_to_adopt_creates_nothing() {
        let root = tempfile::tempdir().unwrap();
        let new = root.path().join("new");
        assert!(adopt_from(&root.path().join("missing"), &new).is_empty());
        assert!(!new.exists());
    }

    #[test]
    fn expand_leaves_absolute_paths_alone() {
        assert_eq!(expand("/etc/hosts"), PathBuf::from("/etc/hosts"));
    }

    #[test]
    fn backups_within_one_second_order_by_their_counter() {
        let p = "hyprland.lua.";
        let mut names = vec![
            "hyprland.lua.20260918-071638-2.bak".to_string(),
            "hyprland.lua.20260918-071638.bak".to_string(),
            "hyprland.lua.20260918-071638-1.bak".to_string(),
            "hyprland.lua.20260918-071637.bak".to_string(),
        ];
        names.sort_by_key(|n| backup_order(n, p));
        assert_eq!(
            names,
            vec![
                "hyprland.lua.20260918-071637.bak",
                "hyprland.lua.20260918-071638.bak",
                "hyprland.lua.20260918-071638-1.bak",
                "hyprland.lua.20260918-071638-2.bak",
            ]
        );
    }

    #[test]
    fn keeping_none_takes_none_and_deletes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f.lua");
        std::fs::write(&file, "x").unwrap();
        let backups = dir.path().join("backups");
        let first = backup_into(&backups, &file, 3).unwrap().unwrap();
        assert!(backup_into(&backups, &file, 0).unwrap().is_none());
        assert!(first.exists(), "an existing backup was pruned");
    }

    #[test]
    fn tests_never_see_the_real_config_directory() {
        if std::env::var_os("CUSTARD_CONFIG_DIR").is_some() {
            return;
        }
        assert!(app_config_dir().starts_with(std::env::temp_dir()), "{:?}", app_config_dir());
    }

    #[test]
    fn pruning_keeps_the_newest() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f.lua");
        std::fs::write(&file, "x").unwrap();

        // Three copies in quick succession, which normally collide on the
        // one-second stamp and so exercise the counter.
        let taken: Vec<PathBuf> =
            (0..3).map(|_| backup_into(dir.path(), &file, 2).unwrap().unwrap()).collect();

        let left: Vec<&PathBuf> = taken.iter().filter(|p| p.exists()).collect();
        assert_eq!(left.len(), 2, "kept {left:?} of {taken:?}");
        // The oldest is the one that went, whichever naming the clock produced.
        assert!(!taken[0].exists(), "dropped the wrong one: {taken:?}");
        assert!(taken[1].exists() && taken[2].exists(), "{taken:?}");
    }

    #[test]
    fn two_files_of_one_name_keep_their_own_backups() {
        let dir = tempfile::tempdir().unwrap();
        let backups = dir.path().join("backups");
        let gtk3 = dir.path().join("gtk-3.0/settings.ini");
        let gtk4 = dir.path().join("gtk-4.0/settings.ini");
        for f in [&gtk3, &gtk4] {
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, f.to_string_lossy().as_bytes()).unwrap();
        }
        backup_into(&backups, &gtk3, 2).unwrap();
        for _ in 0..3 {
            backup_into(&backups, &gtk4, 2).unwrap();
        }
        let names: Vec<String> = std::fs::read_dir(&backups)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        let of = |folder: &str| names.iter().filter(|n| n.contains(folder)).count();
        assert_eq!((of("gtk-3.0%settings.ini."), of("gtk-4.0%settings.ini.")), (1, 2), "{names:?}");
        assert!(is_stamp("20260918-071638.bak") && is_stamp("20260918-071638-12.bak"));
        assert!(!is_stamp("bak.20260918-071638.bak") && !is_stamp("20260918-071638-.bak"));
    }

    #[test]
    fn a_link_to_a_file_not_there_yet_stays_a_link() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("dots")).unwrap();
        let link = dir.path().join("hyprland.lua");
        std::os::unix::fs::symlink("dots/hyprland.lua", &link).unwrap();
        write_atomic(&link, "x").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(dir.path().join("dots/hyprland.lua")).unwrap(), "x");
    }

    #[test]
    fn atomic_write_replaces_contents() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("f.lua");
        write_atomic(&p, "one").unwrap();
        write_atomic(&p, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "two");
        // No temp files left behind.
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains("custard-tmp"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn writers_racing_on_one_file_all_succeed() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.toml");
        let threads: Vec<_> = (0..8)
            .map(|i| {
                let p = p.clone();
                std::thread::spawn(move || {
                    for j in 0..50 {
                        write_atomic(&p, &format!("{i}-{j}")).unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().filter_map(|e| e.ok()).collect();
        assert_eq!(left.len(), 1, "only the file itself is left");
    }
}
