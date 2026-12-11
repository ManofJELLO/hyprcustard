//! Settings' "Details for a bug report": what someone helping would ask
//! first, as plain text, shown before it is copied. Paths inside the home
//! folder are written from `~`, so the user's name does not go with it.

use serde_json::Value;

use super::Session;
use crate::paths;

impl Session {
    /// The report, as it is shown and copied.
    pub(super) fn bug_report(&self) -> String {
        let mut out = Vec::new();
        let config = self.settings.resolved_config_path();

        out.push(format!("hyprcustard {} ({})", env!("CARGO_PKG_VERSION"), installed_how()));
        out.push(format!("Distribution: {}", distribution()));
        out.push(match hyprland() {
            Some(v) => {
                let (a, b) = crate::notices::TESTED;
                format!("Hyprland: {v} (this hyprcustard was tested with {a}.{b})")
            }
            None => "Hyprland: not running where the app is".into(),
        });

        let setup = crate::setup::view(&config, self.live.version);
        out.push(format!(
            "Config: {} ({})",
            paths::contract(&config),
            setup["state"].as_str().unwrap_or("unknown")
        ));
        if !self.config_files.is_empty() {
            out.push(format!("  loads: {}", self.config_files.join(", ")));
        }
        for u in &self.unfollowed {
            let file = if u.file.is_empty() { "hyprland.lua" } else { &u.file };
            out.push(format!("  not followed: {} (line {} of {file})", u.call, u.line));
        }
        let text = std::fs::read_to_string(&config).unwrap_or_default();
        let blocks: Vec<&str> = crate::uninstall::BLOCKS
            .iter()
            .filter(|(m, _)| crate::block::split_with(&text, m).ok().flatten().is_some())
            .map(|(_, name)| *name)
            .collect();
        out.push(format!(
            "  From hyprcustard: {}",
            if blocks.is_empty() { "nothing yet".into() } else { blocks.join(", ") }
        ));

        if live() {
            let errors = crate::hyprctl::run_args(&["configerrors"]).unwrap_or_default();
            let errors: Vec<&str> =
                errors.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            out.push(if errors.is_empty() {
                "Hyprland config errors: none".into()
            } else {
                format!("Hyprland config errors:\n  {}", errors.join("\n  "))
            });
            out.push(format!("Plugins loaded: {}", plugins()));
        }

        let problems: Vec<&str> = self.problems.iter().map(|p| p.text.as_str()).collect();
        out.push(if problems.is_empty() {
            "Problems the app shows: none".into()
        } else {
            format!("Problems the app shows:\n  {}", problems.join("\n  "))
        });
        out.push(format!(
            "Session: {}",
            ["XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE", "QT_QPA_PLATFORMTHEME"]
                .iter()
                .map(|v| format!("{v}={}", std::env::var(v).unwrap_or_default()))
                .collect::<Vec<_>>()
                .join(" ")
        ));
        private(&out.join("\n"))
    }
}

/// Whether there is a Hyprland to ask. Never in a unit test: that one is
/// someone's desktop.
fn live() -> bool {
    !cfg!(test) && crate::hyprctl::is_running()
}

/// `text` with the home folder written as `~`, wherever it appears.
fn private(text: &str) -> String {
    match dirs::home_dir() {
        Some(home) if home.as_os_str().len() > 1 => {
            text.replace(&home.to_string_lossy().into_owned(), "~")
        }
        _ => text.to_string(),
    }
}

/// Whether this is the packaged app or one built by hand.
fn installed_how() -> &'static str {
    match std::env::current_exe() {
        Ok(p) if p.starts_with("/usr/") => "installed package",
        Ok(_) => "built from source",
        Err(_) => "unknown install",
    }
}

/// The distribution's own name for itself.
fn distribution() -> String {
    let text = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    text.lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .map(|v| v.trim_matches('"').to_string())
        .unwrap_or_else(|| "unknown".into())
}

/// Hyprland's version, tag and commit, as it reports them.
fn hyprland() -> Option<String> {
    if !live() {
        return None;
    }
    let json = crate::hyprctl::run_args(&["version", "-j"]).ok()?;
    let v: Value = serde_json::from_str(&json).ok()?;
    let field = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    let commit: String = field("commit").chars().take(8).collect();
    Some(
        [field("version"), field("tag"), commit]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// The names of the plugins Hyprland has loaded.
fn plugins() -> String {
    let json = crate::hyprctl::run_args(&["plugin", "list", "-j"]).unwrap_or_default();
    let names: Vec<String> = serde_json::from_str::<Value>(&json)
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|p| p["name"].as_str().map(str::to_string))
        .collect();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_folder_never_leaves_in_a_report() {
        let Some(home) = dirs::home_dir() else { return };
        let text = format!("error in {}/.config/hypr/hyprland.lua:3", home.display());
        let out = private(&text);
        assert_eq!(out, "error in ~/.config/hypr/hyprland.lua:3");
    }

    #[test]
    fn a_report_says_what_helps_and_nothing_of_the_home_folder() {
        let (_dir, cfg, mut s) = super::super::tests::rule_session("-- mine\n");
        s.command("colors.wire", &serde_json::json!({ "id": "hyprland" })).unwrap();
        let text = s.bug_report();
        assert!(text.starts_with(&format!("hyprcustard {}", env!("CARGO_PKG_VERSION"))), "{text}");
        assert!(text.contains("Distribution: "), "{text}");
        assert!(text.contains("Problems the app shows"), "{text}");
        assert!(text.contains(&format!("Config: {}", paths::contract(&cfg))), "{text}");
        if let Some(home) = dirs::home_dir() {
            assert!(!text.contains(&*home.to_string_lossy()), "{text}");
        }
    }
}
