//! Against the running compositor: every look option can be written back in
//! the Lua this crate emits, and reads back the same.
//!
//! It writes each option's *current* value, so the desktop does not change.
//! Ignored by default because it needs a live Hyprland session:
//!
//! cargo test -p custard-core --test look_live -- --ignored --test-threads=1
//!
//! One at a time: one test sets values the others would read, and best
//! against a nested Hyprland, since that one changes the desktop for a moment.

use custard_core::look;

/// Whether `key` can answer here: a plugin's options exist only while that
/// plugin is loaded, which a nested test instance need not have.
fn answers(key: &str) -> bool {
    match key.strip_prefix("plugin.").and_then(|k| k.split('.').next()) {
        Some(plugin) => {
            custard_core::hyprctl::loaded_plugins().unwrap_or_default().iter().any(|n| n == plugin)
        }
        None => true,
    }
}

/// A value Hyprland is given back: not one it reports but refuses, such as
/// a choice left at its device's own default.
fn writable((key, v): (&String, &look::LookValue)) -> bool {
    look::writable(key, v)
}

#[test]
#[ignore = "needs a running Hyprland"]
fn every_option_survives_a_write_and_read_back() {
    let before = look::read_live().expect("read the look from Hyprland");
    // Every option answers, except one that follows another and is unset.
    for o in look::OPTIONS.iter().filter(|o| answers(o.key)) {
        assert!(before.contains_key(o.key) || !o.follows.is_empty(), "no answer for {}", o.key);
    }

    let all: Vec<(&str, &look::LookValue)> =
        before.iter().filter(|kv| writable(*kv)).map(|(k, v)| (k.as_str(), v)).collect();
    look::apply_live(&all).expect("Hyprland accepted the emitted Lua");

    let after = look::read_live().expect("read the look again");
    for (key, value) in &before {
        assert!(value.same_as(&after[key]), "{key}: wrote {value:?}, read {:?}", after[key]);
    }
}

#[test]
#[ignore = "needs a running Hyprland"]
fn every_animation_and_curve_survives_a_write_and_read_back() {
    use custard_core::motion;

    let before = motion::read_live().expect("read the animations from Hyprland");
    assert!(before.curves.contains_key("default"));
    // Only curves the config defines: `default` is built in.
    let curves: std::collections::BTreeMap<_, _> = before
        .curves
        .iter()
        .filter(|(n, _)| *n != "default")
        .map(|(n, p)| (n.clone(), *p))
        .collect();
    let lua = motion::lua(&curves, &before.set);
    look::eval(&lua).expect("Hyprland accepted the emitted Lua");

    let after = motion::read_live().expect("read the animations again");
    assert_eq!(before.set.keys().collect::<Vec<_>>(), after.set.keys().collect::<Vec<_>>());
    assert!(motion::not_sticking(&before.set, &after).is_empty(), "{lua}");
    for (name, p) in &curves {
        let q = after.curves[name];
        assert!(p.iter().zip(q).all(|(a, b)| (a - b).abs() < 1e-3), "{name}: {p:?} became {q:?}");
    }
}

#[test]
#[ignore = "needs a running Hyprland, and changes it: run against a nested one"]
fn texts_and_new_kinds_take_values_other_than_their_defaults() {
    use look::LookValue::*;
    let before = look::read_live().expect("read the look from Hyprland");
    let set: Vec<(&str, look::LookValue)> = vec![
        ("group.groupbar.font_weight_active", Text("bold".into())),
        ("group.groupbar.font_weight_inactive", Text("600".into())),
        ("group.groupbar.font_family", Text("Monospace".into())),
        ("misc.splash_font_family", Text("Serif".into())),
        ("general.float_gaps", Sides([1, 2, 3, 4])),
        ("layout.single_window_aspect_ratio", Vec2([16.0, 9.0])),
        ("group.groupbar.text_color_inactive", Color("#ff112233".into())),
        ("group.col.border_active", Gradient { colors: vec!["#ff00ff00".into()], angle: 30.0 }),
        ("cursor.zoom_factor", Float(1.0)),
        ("misc.force_default_wallpaper", Int(0)),
        ("misc.swallow_regex", Text("^(kitty|foot)$".into())),
        ("scrolling.explicit_column_widths", Text("0.5, 1.0".into())),
        ("cursor.warp_on_monitor_change", Int(2)),
        ("misc.new_float_force_onscreen", Int(1)),
        ("misc.float_force_onscreen", Int(2)),
        ("scrolling.follow_focus", Int(0)),
        ("binds.workspace_center_on", Int(0)),
        ("binds.focus_preferred_method", Int(1)),
        ("misc.initial_workspace_tracking", Int(2)),
    ];
    let pairs: Vec<(&str, &look::LookValue)> = set.iter().map(|(k, v)| (*k, v)).collect();
    look::apply_live(&pairs).expect("Hyprland accepted the emitted Lua");
    let after = look::read_live().expect("read the look again");
    let mut wrong = Vec::new();
    for (key, value) in &set {
        match after.get(*key) {
            // Hyprland reports a weight by its number.
            Some(Text(t)) if *key == "group.groupbar.font_weight_active" && t == "700" => {}
            Some(v) if v.same_as(value) => {}
            other => wrong.push(format!("{key}: wrote {value:?}, read {other:?}")),
        }
    }
    let back: Vec<(&str, &look::LookValue)> = before
        .iter()
        .filter(|(k, _)| set.iter().any(|(s, _)| s == k))
        .map(|(k, v)| (k.as_str(), v))
        .collect();
    look::apply_live(&back).expect("put it back");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
#[ignore = "needs a running Hyprland, and changes it: run against a nested one"]
fn every_choice_takes_each_of_its_names() {
    let before = look::read_live().expect("read the look from Hyprland");
    let mut wrong = Vec::new();
    for o in look::OPTIONS.iter().filter(|o| o.kind == look::Kind::Choice && answers(o.key)) {
        // "" is "not set", never written; see the session's `look.set`.
        for name in o.choices.iter().filter(|n| !n.is_empty()) {
            let v = look::LookValue::Text(name.to_string());
            if let Err(e) = look::apply_live(&[(o.key, &v)]) {
                wrong.push(format!("{}: {name} refused: {e}", o.key));
                continue;
            }
            let now = look::read_live().expect("read it back");
            if now.get(o.key) != Some(&v) {
                wrong.push(format!("{}: wrote {name}, read {:?}", o.key, now.get(o.key)));
            }
        }
        if let Some(v) = before.get(o.key).filter(|v| writable((&o.key.to_string(), v))) {
            look::apply_live(&[(o.key, v)]).expect("put it back");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
