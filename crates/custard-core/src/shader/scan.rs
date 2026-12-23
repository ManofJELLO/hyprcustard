//! Finding the shaders on disk.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::error::{Error, Result};
use crate::shader::meta::{self, ShaderInfo};

/// Extensions treated as shader source.
const EXTENSIONS: &[&str] = &["glsl", "frag", "fs"];

/// Scan a directory for shaders and parse each one.
///
/// Sub-directories are walked two levels deep, which covers the common habit of
/// grouping shaders into folders, and the Umbriel collection's
/// `umbriel/effects/`, without turning a mistyped path into a walk of the
/// whole home directory. Unreadable files become entries with a note rather
/// than failing the whole scan.
pub fn scan_dir(dir: &Path) -> Result<Vec<ShaderInfo>> {
    let mut out = Vec::new();
    if !dir.exists() {
        return Err(Error::Shader(format!(
            "{} does not exist — point the shader folder at your shaders in Settings",
            crate::paths::contract(dir)
        )));
    }
    let entries = std::fs::read_dir(dir).map_err(|e| Error::io(dir, e))?;
    collect(entries, 2, &mut out);
    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}

/// A folder's shaders. A folder in it that cannot be read is left out, and
/// a linked one (a dotfiles checkout, by Stow) is followed like any other.
fn collect(entries: std::fs::ReadDir, depth: usize, out: &mut Vec<ShaderInfo>) {
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        // Through links: `DirEntry::metadata` does not follow them.
        let Ok(meta) = std::fs::metadata(&path) else { continue };

        if meta.is_dir() {
            if depth > 0 {
                if let Ok(inner) = std::fs::read_dir(&path) {
                    collect(inner, depth - 1, out);
                }
            }
            continue;
        }

        let is_shader = path
            .extension()
            .map(|e| EXTENSIONS.contains(&e.to_string_lossy().to_lowercase().as_str()))
            .unwrap_or(false);
        if !is_shader {
            continue;
        }

        out.push(read(&path));
    }
}

/// Read and parse one shader. Unreadable files come back as a stub carrying a
/// note, so the UI can show the problem instead of dropping the file.
pub fn read(path: &Path) -> ShaderInfo {
    let mtime = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let path_str = path.to_string_lossy().into_owned();
    match std::fs::read_to_string(path) {
        Ok(src) => meta::parse(&path_str, &src, mtime),
        Err(e) => {
            let mut info = meta::parse(&path_str, "", mtime);
            info.notes.push(format!("could not be read: {e}"));
            info
        }
    }
}

/// Shader paths a config refers to that are not on disk.
pub fn missing(paths: &[String]) -> Vec<String> {
    paths.iter().filter(|p| !PathBuf::from(p).exists()).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, body: &str) {
        std::fs::write(dir.join(name), body).unwrap();
    }

    #[test]
    fn finds_shaders_and_ignores_other_files() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "a.glsl", "const float A = 1.0;\n");
        write(d.path(), "b.frag", "const float B = 1.0;\n");
        write(d.path(), "notes.txt", "hello");

        let found = scan_dir(d.path()).unwrap();
        let names: Vec<_> = found.iter().map(|s| s.stem.clone()).collect();
        assert_eq!(names.len(), 2);
        assert!(names.contains(&"a".to_string()));
        assert!(names.contains(&"b".to_string()));
    }

    #[test]
    fn walks_two_levels_of_subdirectories() {
        let d = tempfile::tempdir().unwrap();
        let sub = d.path().join("animations");
        std::fs::create_dir(&sub).unwrap();
        write(&sub, "open.glsl", "// @duration 0.5\n");
        // The Umbriel collection's layout.
        let effects = d.path().join("umbriel").join("effects");
        std::fs::create_dir_all(&effects).unwrap();
        write(&effects, "vine.glsl", "vec4 border(vec2 uv) { return vec4(0.0); }\n");
        // And no further.
        let deep = effects.join("old");
        std::fs::create_dir(&deep).unwrap();
        write(&deep, "x.glsl", "");

        let found = scan_dir(d.path()).unwrap();
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().any(|s| s.duration == Some(0.5)));
        assert!(found.iter().any(|s| s.border));
    }

    #[test]
    fn a_linked_folder_is_walked_and_an_unreadable_one_skipped() {
        use std::os::unix::fs::PermissionsExt;
        let dots = tempfile::tempdir().unwrap();
        write(dots.path(), "linked.glsl", "void main() {}\n");
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "top.glsl", "void main() {}\n");
        std::os::unix::fs::symlink(dots.path(), dir.path().join("umbriel")).unwrap();
        let locked = dir.path().join("locked");
        std::fs::create_dir(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let found = scan_dir(dir.path());
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut names: Vec<String> = found.unwrap().into_iter().map(|s| s.name).collect();
        names.sort();
        assert_eq!(names, ["Linked", "Top"]);
    }

    #[test]
    fn a_missing_directory_says_so() {
        let err = scan_dir(Path::new("/nonexistent/hws/shaders")).unwrap_err();
        assert!(err.to_string().contains("does not exist"));
    }

    #[test]
    fn results_are_sorted_by_name() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "zebra.glsl", "");
        write(d.path(), "apple.glsl", "");
        let found = scan_dir(d.path()).unwrap();
        assert_eq!(found[0].stem, "apple");
    }

    #[test]
    fn missing_paths_are_reported() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "a.glsl", "");
        let here = d.path().join("a.glsl").to_string_lossy().into_owned();
        let gone = d.path().join("gone.glsl").to_string_lossy().into_owned();
        assert_eq!(missing(&[here, gone.clone()]), vec![gone]);
    }
}
