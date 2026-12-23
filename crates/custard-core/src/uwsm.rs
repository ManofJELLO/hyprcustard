//! Whether the session runs under uwsm, the Universal Wayland Session
//! Manager.
//!
//! uwsm runs the compositor as a systemd user service,
//! `wayland-wm@<id>.service`, and asks two things of what runs in the
//! session: start apps in units of their own (`uwsm app -- <command>`), not
//! inside the compositor's service, and end the session with `uwsm stop`, not
//! the compositor's own exit.
//!
//! Where Hyprland runs is what gives it away: under uwsm its control group is
//! that service. The other signs mislead.
//! - `graphical-session.target` is active in a plain session too, since
//!   Hyprland starts its own `hyprland-session.target`. So `uwsm check
//!   is-active`, which counts that target, says yes there.
//! - `MANAGERPID`, which Hyprland itself goes by, is set in every systemd
//!   service, the colors watcher started as a user service included.

use std::path::Path;

/// Whether this session's Hyprland runs under uwsm. Never from a unit test:
/// tests run inside the developer's own session.
pub fn session() -> bool {
    if cfg!(test) {
        return false;
    }
    let (Some(runtime), Ok(signature)) =
        (std::env::var_os("XDG_RUNTIME_DIR"), std::env::var("HYPRLAND_INSTANCE_SIGNATURE"))
    else {
        return false;
    };
    runs_under_uwsm(Path::new(&runtime), &signature, Path::new("/proc"))
}

/// Whether the Hyprland instance `signature` runs in uwsm's compositor
/// service: its process id is the first line of its lock file under
/// `runtime`, and its control group is in `proc`.
pub fn runs_under_uwsm(runtime: &Path, signature: &str, proc: &Path) -> bool {
    if signature.is_empty() || signature.contains('/') {
        return false;
    }
    let lock = runtime.join("hypr").join(signature).join("hyprland.lock");
    let Some(pid) = std::fs::read_to_string(lock)
        .ok()
        .and_then(|l| l.lines().next().and_then(|p| p.trim().parse::<u32>().ok()))
    else {
        return false;
    };
    std::fs::read_to_string(proc.join(pid.to_string()).join("cgroup"))
        .is_ok_and(|c| in_compositor_unit(&c))
}

/// Whether a `/proc/<pid>/cgroup` puts the process in uwsm's compositor
/// service. One `0::<path>` line under cgroup v2; a line for each hierarchy
/// under v1, where systemd's is `1:name=systemd:<path>`.
fn in_compositor_unit(cgroup: &str) -> bool {
    cgroup.lines().filter_map(|l| l.splitn(3, ':').nth(2)).any(|path| {
        path.split('/').any(|unit| unit.starts_with("wayland-wm@") && unit.ends_with(".service"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A runtime folder with instance `sig`'s lock naming `pid`, and a
    /// `/proc` where that process has `cgroup`.
    fn machine(pid: &str, cgroup: Option<&str>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let hypr = dir.path().join("run/hypr/sig");
        std::fs::create_dir_all(&hypr).unwrap();
        std::fs::write(hypr.join("hyprland.lock"), format!("{pid}\nwayland-1\n")).unwrap();
        if let Some(c) = cgroup {
            let p = dir.path().join("proc").join(pid);
            std::fs::create_dir_all(&p).unwrap();
            std::fs::write(p.join("cgroup"), c).unwrap();
        }
        dir
    }

    fn under(dir: &tempfile::TempDir, sig: &str) -> bool {
        runs_under_uwsm(&dir.path().join("run"), sig, &dir.path().join("proc"))
    }

    #[test]
    fn hyprland_in_uwsms_service_is_a_uwsm_session() {
        let d = machine(
            "1040",
            Some(
                "0::/user.slice/user-1000.slice/user@1000.service/session.slice/\
                 wayland-wm@hyprland.desktop.service\n",
            ),
        );
        assert!(under(&d, "sig"));
        // A separate instance, such as a nested one, is not this one.
        assert!(!under(&d, "other"));
        assert!(!under(&d, "../sig"));
        assert!(!under(&d, ""));
    }

    #[test]
    fn a_login_session_or_another_service_is_not() {
        // Started by a display manager or from a TTY: the login session's
        // scope, as on the machine this was written on.
        let d = machine("1040", Some("0::/user.slice/user-1000.slice/session-1.scope\n"));
        assert!(!under(&d, "sig"));
        // Started by some other user service.
        let d = machine(
            "7",
            Some("0::/user.slice/user-1000.slice/user@1000.service/app.slice/hyprland.service\n"),
        );
        assert!(!under(&d, "sig"));
        // A process that is gone.
        assert!(!under(&machine("7", None), "sig"));
        assert!(!under(&machine("not a pid", None), "sig"));
    }

    #[test]
    fn cgroup_v1_names_systemds_hierarchy() {
        let d = machine(
            "9",
            Some(
                "12:pids:/user.slice\n\
                 1:name=systemd:/user.slice/user-1000.slice/user@1000.service/session.slice/\
                 wayland-wm@hyprland\\x2duwsm.desktop.service\n0::/user.slice\n",
            ),
        );
        assert!(under(&d, "sig"));
    }
}
