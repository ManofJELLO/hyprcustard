//! Asking the running compositor what is on screen.
//!
//! Everything here is best-effort: the app has to work with Hyprland not
//! running, so a failure is a message, never a crash.

use std::collections::BTreeSet;
use std::process::Command;

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::model::Action;

/// The `hyprctl` program, but never from a unit test: tests run inside the
/// developer's own session, where it would reach their real desktop.
pub(crate) fn command() -> Result<Command> {
    if cfg!(test) {
        return Err(Error::Hyprctl("no hyprctl from a test".into()));
    }
    Ok(Command::new("hyprctl"))
}

/// True when a Hyprland instance appears to be running for this user.
pub fn is_running() -> bool {
    std::env::var("HYPRLAND_INSTANCE_SIGNATURE").is_ok()
}

fn run(args: &[&str]) -> Result<String> {
    let out = command()?.args(args).output().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => {
            Error::Hyprctl("hyprctl is not on PATH — is Hyprland installed?".into())
        }
        _ => Error::Hyprctl(e.to_string()),
    })?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(Error::Hyprctl(if err.is_empty() {
            format!("`hyprctl {}` failed", args.join(" "))
        } else {
            err
        }));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Ask several questions at once, with one `hyprctl`: the reply to each, in
/// order, as `hyprctl -j` gives it. One it does not know is answered in
/// words, where its reply would be.
///
/// For what is asked over and over: a process for each question is most of
/// what asking costs.
pub fn ask(questions: &[String]) -> Result<Vec<String>> {
    // `;` is what ends one question and starts the next.
    if let Some(q) = questions.iter().find(|q| q.contains(';')) {
        return Err(Error::Hyprctl(format!("`{q}` cannot be asked among others")));
    }
    let replies = split_replies(&run(&["--batch", "-j", &questions.join(" ; ")])?);
    if replies.len() != questions.len() {
        return Err(Error::Hyprctl(format!(
            "{} replies to {} questions",
            replies.len(),
            questions.len()
        )));
    }
    Ok(replies)
}

/// A batch's replies: hyprctl puts two empty lines between one and the next.
fn split_replies(out: &str) -> Vec<String> {
    out.split("\n\n\n").map(|r| r.trim().to_string()).collect()
}

// ---------------------------------------------------------------------------
// Clients
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct RawClient {
    #[serde(default)]
    class: String,
    #[serde(default)]
    title: String,
    #[serde(default, rename = "initialClass")]
    initial_class: String,
}

/// An open window, reduced to what the rule editor needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Client {
    /// Window class.
    pub class: String,
    /// Window title.
    pub title: String,
    /// Initial class, which is what a rule usually wants to match.
    pub initial_class: String,
}

/// List open windows.
pub fn clients() -> Result<Vec<Client>> {
    parse_clients(&run(&["-j", "clients"])?)
}

fn parse_clients(json: &str) -> Result<Vec<Client>> {
    let raw: Vec<RawClient> =
        serde_json::from_str(json).map_err(|e| Error::Hyprctl(format!("clients: {e}")))?;
    Ok(raw
        .into_iter()
        .map(|c| Client { class: c.class, title: c.title, initial_class: c.initial_class })
        .collect())
}

/// Distinct window classes on screen, sorted, from `hyprctl -j clients`.
pub fn classes_in(json: &str) -> Result<Vec<String>> {
    let set: BTreeSet<String> = parse_clients(json)?
        .into_iter()
        .flat_map(|c| [c.class, c.initial_class])
        .filter(|s| !s.is_empty())
        .collect();
    Ok(set.into_iter().collect())
}

// ---------------------------------------------------------------------------
// Layers
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct RawMonitorLayers {
    #[serde(default)]
    levels: std::collections::HashMap<String, Vec<RawLayer>>,
}

#[derive(Debug, Deserialize)]
struct RawLayer {
    #[serde(default)]
    namespace: String,
}

/// Distinct layer namespaces mapped, sorted, from `hyprctl -j layers`.
///
/// These are what `layershader` and the layer animations take.
pub fn layer_namespaces_in(json: &str) -> Result<Vec<String>> {
    let raw: std::collections::HashMap<String, RawMonitorLayers> =
        serde_json::from_str(json).map_err(|e| Error::Hyprctl(format!("layers: {e}")))?;

    let set: BTreeSet<String> = raw
        .into_values()
        .flat_map(|m| m.levels.into_values())
        .flatten()
        .map(|l| l.namespace)
        .filter(|s| !s.is_empty())
        .collect();
    Ok(set.into_iter().collect())
}

// ---------------------------------------------------------------------------
// Dispatch
// ---------------------------------------------------------------------------

/// The complaint `hl.dispatch` makes about a call that returned nothing.
///
/// The plugin's functions all return nothing, so every one of them trips this
/// *after* having already done its work. It is the expected outcome here, not a
/// failure.
const NOT_A_DISPATCHER: &str = "expected a dispatcher";

/// Whether a fullscreen window is on any monitor's visible workspace,
/// special workspaces included. Not knowing counts as no.
pub fn fullscreen_on_screen() -> bool {
    match (run(&["-j", "monitors"]), run(&["-j", "workspaces"])) {
        (Ok(m), Ok(w)) => fullscreen_in(&m, &w),
        _ => false,
    }
}

/// [`fullscreen_on_screen`] from `hyprctl -j monitors` and `-j workspaces`.
pub fn fullscreen_in(monitors: &str, workspaces: &str) -> bool {
    let (Ok(m), Ok(w)) = (
        serde_json::from_str::<serde_json::Value>(monitors),
        serde_json::from_str::<serde_json::Value>(workspaces),
    ) else {
        return false;
    };
    let shown: Vec<i64> = m
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|mon| [&mon["activeWorkspace"]["id"], &mon["specialWorkspace"]["id"]])
        .filter_map(|id| id.as_i64())
        .filter(|id| *id != 0)
        .collect();
    w.as_array().into_iter().flatten().any(|ws| {
        ws["hasfullscreen"] == true && ws["id"].as_i64().is_some_and(|id| shown.contains(&id))
    })
}

/// Run a plugin action against the live session.
///
/// Through `hyprctl eval`, which runs the call as Lua and answers `ok`, or
/// the error on **stdout**. Not `hyprctl dispatch`: it hands the call's
/// result to `hl.dispatch`, which rejects the nothing a plugin call returns,
/// and Hyprland then shows that as a Lua error on the desktop, after the
/// call has done its work.
pub fn dispatch(action: &Action) -> Result<()> {
    let expr = action.to_lua_call("hl.plugin.HyprWindowShade");
    let out = command()?.args(["eval", &expr]).output().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => {
            Error::Hyprctl("hyprctl is not on PATH — is Hyprland installed?".into())
        }
        _ => Error::Hyprctl(e.to_string()),
    })?;

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    check_dispatch_output(&stdout, &stderr)
}

/// Decide whether a `hyprctl eval` (or an older `dispatch`) run failed.
///
/// Split out from [`dispatch`] so it can be tested against real hyprctl output
/// without a compositor.
fn check_dispatch_output(stdout: &str, stderr: &str) -> Result<()> {
    // stderr first: if hyprctl itself could not run the request (no instance,
    // a socket problem) that is where it says so.
    let complaint = [stderr.trim(), stdout.trim()].into_iter().find(|s| !s.is_empty());

    match complaint {
        None => Ok(()),
        // The known false alarm: the call ran, it just returned nothing.
        Some(s) if s.contains(NOT_A_DISPATCHER) => Ok(()),
        // A successful dispatcher answers "ok".
        Some("ok") => Ok(()),
        Some(s) => Err(Error::Hyprctl(s.to_string())),
    }
}

/// Ask the plugin to drop its compiled shader cache.
pub fn reload_shaders() -> Result<()> {
    dispatch(&Action::ReloadShaders)
}

/// Ask Hyprland to re-read its config.
pub fn reload_config() -> Result<()> {
    run(&["reload"]).map(|_| ())
}

/// Re-read the config without re-initializing monitors, which is all a
/// change of look needs and does not blank the screen.
pub fn reload_config_only() -> Result<()> {
    run(&["reload", "config-only"]).map(|_| ())
}

/// Whether the plugin reports itself as loaded.
pub fn plugin_loaded() -> Result<bool> {
    Ok(loaded_plugins()?.iter().any(|n| n == "HyprWindowShade"))
}

/// The names of the plugins loaded into the running compositor.
pub fn loaded_plugins() -> Result<Vec<String>> {
    Ok(plugins_in(&run(&["-j", "plugin", "list"])?))
}

/// The same, from `hyprctl -j plugin list`.
pub fn plugins_in(json: &str) -> Vec<String> {
    #[derive(Deserialize)]
    struct Loaded {
        name: String,
    }
    // With nothing loaded, hyprctl answers in words rather than with `[]`.
    let list: Vec<Loaded> = serde_json::from_str(json.trim()).unwrap_or_default();
    list.into_iter().map(|p| p.name).collect()
}

// ---------------------------------------------------------------------------
// Monitors
// ---------------------------------------------------------------------------

/// One output, reduced to what the preview needs to photograph the right one.
#[derive(Debug, Clone, Deserialize)]
pub struct Monitor {
    /// Connector name, e.g. `DP-1`.
    pub name: String,
    /// Whether this is the one the user is looking at.
    #[serde(default)]
    pub focused: bool,
    /// Where its top-left corner sits in the layout.
    #[serde(default)]
    pub x: i32,
    /// Where its top-left corner sits in the layout.
    #[serde(default)]
    pub y: i32,
    /// Pixel width.
    #[serde(default)]
    pub width: u32,
    /// Pixel height.
    #[serde(default)]
    pub height: u32,
    /// How many pixels to a logical one.
    #[serde(default = "one")]
    pub scale: f64,
}

fn one() -> f64 {
    1.0
}

/// Run a `hyprctl` command against the user's own session.
///
/// The preview reaches for this to borrow a scratch output for a moment; most
/// things here have a typed wrapper instead.
pub fn run_args(args: &[&str]) -> Result<String> {
    run(args)
}

/// Every output the compositor is driving.
pub fn monitors() -> Result<Vec<Monitor>> {
    let out = run(&["monitors", "-j"])?;
    serde_json::from_str(&out)
        .map_err(|e| Error::Hyprctl(format!("could not read the monitor list: {e}")))
}

// ---------------------------------------------------------------------------
// Instances, for the preview
// ---------------------------------------------------------------------------

/// One running Hyprland, as `hyprctl instances -j` reports it.
#[derive(Debug, Clone, Deserialize)]
pub struct Instance {
    /// The instance signature, which `-i` takes.
    pub instance: String,
    /// The Wayland socket clients connect to.
    pub wl_socket: String,
    /// The compositor's process id.
    #[serde(default)]
    pub pid: i64,
}

/// Every Hyprland instance running for this user.
pub fn instances() -> Result<Vec<Instance>> {
    let out = run(&["instances", "-j"])?;
    serde_json::from_str(&out)
        .map_err(|e| Error::Hyprctl(format!("could not read the instance list: {e}")))
}

/// Run a command against one instance rather than the session's own.
///
/// The preview drives a second compositor, and every call meant for it has to
/// say so — otherwise it lands on the user's real desktop.
pub fn on_instance(signature: &str, args: &[&str]) -> Result<String> {
    let mut full = vec!["-i", signature];
    full.extend_from_slice(args);
    run(&full)
}

// ---------------------------------------------------------------------------
// Options, for the preview
// ---------------------------------------------------------------------------

/// One option, as `hyprctl getoption -j` reports it.
///
/// Which field is populated depends on the option's type, so all of them are
/// optional and the caller asks for the one it wants.
#[derive(Debug, Default, Deserialize)]
struct RawOption {
    #[serde(default)]
    int: Option<i64>,
    #[serde(default)]
    float: Option<f64>,
    #[serde(default)]
    bool: Option<bool>,
    /// A gap-style option, as `"top right bottom left"`.
    #[serde(default)]
    css: Option<String>,
    /// False when the option name was not recognized at all.
    #[serde(default)]
    set: bool,
}

fn option(name: &str) -> Option<RawOption> {
    let out = run(&["getoption", name, "-j"]).ok()?;
    let parsed: RawOption = serde_json::from_str(&out).ok()?;
    parsed.set.then_some(parsed)
}

/// Whether the config set an option at all, as opposed to it holding
/// Hyprland's default, from `hyprctl -j getoption`. `None` when the reply
/// does not say.
pub fn option_is_set_in(json: &str) -> Option<bool> {
    serde_json::from_str::<RawOption>(json).ok().map(|o| o.set)
}

/// An integer option, or `None` when it is missing or another type.
///
/// Hyprland reports a `bool` option as an int in some versions, so a boolean
/// read through here still answers sensibly.
pub fn option_int(name: &str) -> Option<i64> {
    let o = option(name)?;
    o.int.or_else(|| o.bool.map(i64::from))
}

/// A gap-style option as its four sides — top, right, bottom, left — or
/// `None`.
///
/// Hyprland reports `general:gaps_in` and its kind as a CSS-style string, not
/// an int, so [`option_int`] never sees them. A plain int is still accepted,
/// for a version that reports one.
pub fn option_sides(name: &str) -> Option<[i64; 4]> {
    let o = option(name)?;
    match o.css {
        Some(css) => parse_sides(&css),
        None => o.int.map(|v| [v; 4]),
    }
}

/// Read a CSS shorthand of one to four values into top, right, bottom, left.
fn parse_sides(css: &str) -> Option<[i64; 4]> {
    let v: Vec<i64> = css.split_whitespace().map(|s| s.parse().ok()).collect::<Option<_>>()?;
    match v[..] {
        [a] => Some([a, a, a, a]),
        [tb, rl] => Some([tb, rl, tb, rl]),
        [t, rl, b] => Some([t, rl, b, rl]),
        [t, r, b, l] => Some([t, r, b, l]),
        _ => None,
    }
}

/// A float option, or `None`.
pub fn option_float(name: &str) -> Option<f32> {
    let o = option(name)?;
    o.float.map(|v| v as f32).or_else(|| o.int.map(|v| v as f32))
}

/// A boolean option, or `None`.
pub fn option_bool(name: &str) -> Option<bool> {
    let o = option(name)?;
    o.bool.or_else(|| o.int.map(|v| v != 0))
}

/// Every animation leaf and easing curve the compositor is running with.
///
/// `hyprctl animations -j` answers with a two-element array: the leaves, then
/// the curves.
pub fn animations(
) -> Result<(Vec<crate::preview::look::Animation>, Vec<crate::preview::look::Curve>)> {
    animations_in(&run(&["animations", "-j"])?)
}

/// The same, from `hyprctl -j animations`.
pub fn animations_in(
    json: &str,
) -> Result<(Vec<crate::preview::look::Animation>, Vec<crate::preview::look::Curve>)> {
    let (animations, curves) = serde_json::from_str(json)
        .map_err(|e| Error::Hyprctl(format!("could not read the animation list: {e}")))?;
    Ok((animations, curves))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ShaderRef;

    #[test]
    fn clients_json_is_reduced_to_what_rules_need() {
        let json = r#"[{"class":"kitty","title":"zsh","initialClass":"kitty"},
                       {"class":"google-chrome","title":"News","initialClass":"chrome"}]"#;
        let raw: Vec<RawClient> = serde_json::from_str(json).unwrap();
        assert_eq!(raw.len(), 2);
        assert_eq!(raw[1].initial_class, "chrome");
    }

    /// Verbatim from hyprctl 0.57.2: what it does not know, and a plugin
    /// list with nothing in it, are answered in words.
    #[test]
    fn a_batch_is_one_reply_for_each_question() {
        let out = "no plugins loaded\n\n\n[{\n    \"class\": \"kitty\",\n\n    \"title\": \"a\\n\\n\\nb\"\n}]\n\n\n\
                   unknown request\n\n\n{\"option\": \"misc:vrr\", \"int\": 1, \"set\": true }\n";
        let r = split_replies(out);
        assert_eq!(r.len(), 4, "{r:?}");
        assert!(plugins_in(&r[0]).is_empty());
        assert_eq!(classes_in(&r[1]).unwrap(), ["kitty"]);
        assert!(layer_namespaces_in(&r[2]).is_err());
        assert_eq!(option_is_set_in(&r[3]), Some(true));
        assert_eq!(option_is_set_in(&r[2]), None);
        assert!(ask(&["repl return 1; return 2".into()]).is_err());
    }

    #[test]
    fn missing_fields_do_not_break_parsing() {
        let raw: Vec<RawClient> = serde_json::from_str(r#"[{"class":"kitty"}]"#).unwrap();
        assert_eq!(raw[0].title, "");
    }

    #[test]
    fn layer_json_is_flattened_across_monitors_and_levels() {
        let json = r#"{
            "DP-1": {"levels": {"0": [{"namespace":"mpvpaper"}], "2": [{"namespace":"waybar"}]}},
            "HDMI-A-1": {"levels": {"2": [{"namespace":"waybar"}, {"namespace":"rofi"}]}}
        }"#;
        let raw: std::collections::HashMap<String, RawMonitorLayers> =
            serde_json::from_str(json).unwrap();
        let set: BTreeSet<String> = raw
            .into_values()
            .flat_map(|m| m.levels.into_values())
            .flatten()
            .map(|l| l.namespace)
            .filter(|s| !s.is_empty())
            .collect();
        let got: Vec<String> = set.into_iter().collect();
        assert_eq!(got, vec!["mpvpaper", "rofi", "waybar"]);
    }

    // The three strings below are verbatim hyprctl 0.56.2 output, captured by
    // running the commands against a live session. hyprctl writes all of them
    // to stdout and leaves stderr empty, which is why `dispatch` reads stdout.

    #[test]
    fn the_nil_return_complaint_is_not_a_failure() {
        let out = "error: return hl.dispatch(hl.plugin.HyprWindowShade.reloadshaders()):1: \
                   hl.dispatch: expected a dispatcher (e.g. hl.dsp.window.close())\n";
        assert!(check_dispatch_output(out, "").is_ok());
    }

    #[test]
    fn a_real_lua_error_on_stdout_is_surfaced() {
        // What a broken generated call looks like: the expression referred to a
        // local that does not exist in the dispatch context.
        let out = "error: [string \"return hl.dispatch(hl.plugin.HyprWindowShade....\"]:1: \
                   attempt to concatenate a nil value (global 'hws_shaders')\n";
        let err = check_dispatch_output(out, "").unwrap_err().to_string();
        assert!(err.contains("concatenate a nil value"), "{err}");
    }

    #[test]
    fn a_successful_dispatcher_is_not_a_failure() {
        assert!(check_dispatch_output("ok\n", "").is_ok());
    }

    #[test]
    fn stderr_still_wins_when_hyprctl_itself_cannot_run() {
        let err = check_dispatch_output("", "Couldn't connect to the Hyprland socket")
            .unwrap_err()
            .to_string();
        assert!(err.contains("socket"), "{err}");
    }

    #[test]
    fn silence_is_success() {
        assert!(check_dispatch_output("", "").is_ok());
    }

    #[test]
    fn gaps_are_read_from_the_css_string_hyprland_reports() {
        // Verbatim `hyprctl getoption general:gaps_in -j` on 0.57.
        let json = r#"{"option": "general:gaps_in", "css": "2 2 2 2", "set": true }"#;
        let raw: RawOption = serde_json::from_str(json).unwrap();
        assert_eq!(raw.int, None, "which is why option_int could not read it");
        assert_eq!(parse_sides(&raw.css.unwrap()), Some([2, 2, 2, 2]));
    }

    #[test]
    fn short_css_expands_the_way_css_does() {
        assert_eq!(parse_sides("1 4 4 4"), Some([1, 4, 4, 4]));
        assert_eq!(parse_sides("3"), Some([3, 3, 3, 3]));
        assert_eq!(parse_sides("1 2"), Some([1, 2, 1, 2]));
        assert_eq!(parse_sides("1 2 3"), Some([1, 2, 3, 2]));
        assert_eq!(parse_sides(""), None);
        assert_eq!(parse_sides("1 x"), None);
    }

    #[test]
    fn dispatch_builds_a_lua_expression() {
        let a = Action::ToggleLayerShader {
            namespace: "rofi".into(),
            shader: ShaderRef::new("/p/blur.glsl"),
        };
        assert_eq!(
            a.to_lua_call("hl.plugin.HyprWindowShade"),
            r#"hl.plugin.HyprWindowShade.togglelayershader("rofi", "/p/blur.glsl")"#
        );
    }

    #[test]
    fn fullscreen_counts_only_on_visible_workspaces() {
        let monitors = r#"[{"activeWorkspace":{"id":2},"specialWorkspace":{"id":0}},
                           {"activeWorkspace":{"id":5},"specialWorkspace":{"id":-98}}]"#;
        let ws = |id: i64, fs: bool| format!(r#"{{"id":{id},"hasfullscreen":{fs}}}"#);
        let list = |items: &[String]| format!("[{}]", items.join(","));
        assert!(!fullscreen_in(monitors, &list(&[ws(2, false), ws(3, true)])), "3 is hidden");
        assert!(fullscreen_in(monitors, &list(&[ws(2, false), ws(5, true)])));
        assert!(fullscreen_in(monitors, &list(&[ws(-98, true)])), "a special workspace on show");
        assert!(!fullscreen_in("garbage", "[]"));
    }
}
