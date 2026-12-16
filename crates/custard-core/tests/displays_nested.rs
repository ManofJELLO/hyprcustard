//! What the Displays page offers against a real Hyprland.
//!
//! Ignored by default: it sets screens up, so it runs only on a nested
//! instance named in `HYPRCUSTARD_NESTED`, never on the session it is
//! started from. With one that has headless outputs:
//!
//! ```text
//! HYPRCUSTARD_NESTED=<signature> cargo test -p custard-core --test displays_nested -- --ignored
//! ```

use std::process::Command;
use std::time::Duration;

use custard_core::displays;

fn hyprctl(signature: &str, args: &[&str]) -> String {
    let out = Command::new("hyprctl").arg("-i").arg(signature).args(args).output().unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
#[ignore = "needs HYPRCUSTARD_NESTED, a nested Hyprland's signature"]
fn every_scale_offered_is_taken_as_it_is() {
    let nested = std::env::var("HYPRCUSTARD_NESTED").expect("HYPRCUSTARD_NESTED");
    assert_ne!(
        Ok(&nested),
        std::env::var("HYPRLAND_INSTANCE_SIGNATURE").as_ref(),
        "that is the desktop this runs on"
    );
    let read = || displays::parse(&hyprctl(&nested, &["monitors", "all", "-j"])).unwrap();
    let name = read()
        .into_iter()
        .find(|d| d.now.on && d.name.starts_with("HEADLESS"))
        .expect("a headless output that is on")
        .name;
    let mut wrong = Vec::new();
    for (w, h) in
        [(1920, 1080), (2560, 1080), (2560, 1440), (3840, 2160), (2256, 1504), (1366, 768)]
    {
        for scale in displays::scales(w, h) {
            // Written the way the page writes it.
            let d = read().into_iter().find(|d| d.name == name).unwrap();
            let base = displays::base(&d, &[], &[]);
            let mut s = d.now.clone();
            (s.mode.width, s.mode.height, s.mode.rate, s.scale) = (w, h, 60.0, scale);
            let said = hyprctl(&nested, &["eval", &displays::call(&base, &s)]);
            assert_eq!(said.trim(), "ok");
            std::thread::sleep(Duration::from_millis(60));
            let now = read().into_iter().find(|d| d.name == name).unwrap().now;
            if now.size() != s.size() || (now.scale - scale).abs() > 0.006 {
                wrong.push(format!("{w}x{h} at {scale}: {} {:?}", now.scale, now.size()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
