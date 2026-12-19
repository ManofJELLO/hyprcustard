//! The look at the running desktop is made every five seconds for as long as
//! the window is open: it must ask Hyprland everything with one `hyprctl`,
//! and still hear each answer.
//!
//! A stand-in `hyprctl` comes first on `PATH`, writes down each start, and
//! answers as 0.57.2 does. One test, in a file of its own, as the
//! environment is the whole process's.

use std::os::unix::fs::PermissionsExt;

use custard_core::look::LookValue;
use custard_core::session::probe_live;

const REPLIES: &str = r#"#!/bin/sh
printf '%s\n' "$1 $2" >> 'LOG'
[ "$1" = --batch ] || exit 1
printf '%s' "$3" | tr ';' '\n' | while read -r ask; do
    case "$ask" in
        "plugin list") echo '[{"name": "CustardBars"}]' ;;
        clients) echo '[{"class": "kitty", "initialClass": "term"}]' ;;
        layers) echo '{"DP-1": {"levels": {"2": [{"namespace": "bar"}]}}}' ;;
        animations) echo '[[{"name": "windows", "overridden": true, "bezier": "easy", "enabled": true, "speed": 3.0299999, "style": ""}], [{"name": "easy", "X0": 0.15, "Y0": 0, "X1": 0.1, "Y1": 1}]]' ;;
        devices) echo '{"tablets": [{}], "touch": []}' ;;
        "monitors all") echo '[]' ;;
        version) echo '{"version": "0.57.2", "tag": "v0.57.2"}' ;;
        repl*) printf 'general.border_size i 3\nFOLLOWS\n' ;;
        "getoption UNSET") echo '{"option": "UNSET", "int": 0, "set": false }' ;;
        getoption*) echo '{"option": "x", "int": 0, "set": true }' ;;
        *) echo "unknown request" ;;
    esac
    printf '\n\n'
done
"#;

#[test]
fn the_look_at_the_desktop_is_one_hyprctl() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("log");
    let follows: Vec<&str> = custard_core::look::OPTIONS
        .iter()
        .filter(|o| !o.follows.is_empty())
        .map(|o| o.key)
        .collect();
    let (unset, set) = (follows[0], follows[1]);
    let script = REPLIES
        .replace("LOG", &log.display().to_string())
        .replace("FOLLOWS", &format!("{unset} g 0 ffffffff\\n{set} g 0 ff112233"))
        .replace("UNSET", &unset.replace('.', ":"));
    let bin = dir.path().join("hyprctl");
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::var("PATH").unwrap_or_default();
    std::env::set_var("PATH", format!("{}:{path}", dir.path().display()));
    std::env::set_var("HYPRLAND_INSTANCE_SIGNATURE", "stand-in");

    let live = probe_live();
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "--batch -j\n");
    assert!(live.running && live.bars_loaded && !live.plugin_loaded);
    assert_eq!(live.classes, ["kitty", "term"]);
    assert_eq!(live.namespaces, ["bar"]);
    assert_eq!(live.version, Some((0, 57)));
    assert!(live.devices.tablet);
    assert_eq!(live.motion.set["windows"].speed, 3.03);
    assert!(live.motion.curves.contains_key("easy"));
    assert_eq!(live.look.get("general.border_size"), Some(&LookValue::Int(3)));
    // One that follows another is only known by whether it was set.
    assert!(live.look.contains_key(set) && !live.look.contains_key(unset), "{:?}", live.look);

    // Hyprland gone quiet is nothing known, not a crash.
    std::fs::write(&bin, "#!/bin/sh\nexit 1\n").unwrap();
    let live = probe_live();
    assert!(live.running && live.classes.is_empty() && live.look.is_empty());
}
