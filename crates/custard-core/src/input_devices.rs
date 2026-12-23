//! Settings of a device's own: a mouse slower than the touchpad, a second
//! keyboard in another layout, a touchpad turned off while a mouse is used.
//!
//! Hyprland takes them as `hl.device({ name = "...", field = value })`. A
//! second call for the same device merges field by field, and the look
//! block sits below the user's own config, so a field set there wins over
//! theirs. Nothing reads them back from Hyprland (`hl.get_config` has no
//! per-device keys), so the app goes by what it set and by the user's own
//! `hl.device` lines; a field left unset follows the matching `input`
//! option, which is what the page shows then.
//!
//! Every field borrows its kind, range and wording from that `input`
//! option ([`crate::look::OPTIONS`]), and is guarded the same way.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use crate::look::{self, LookValue, Opt};

/// The kinds of device the page gives settings of their own.
pub const KINDS: &[&str] = &["keyboard", "mouse", "touchpad"];

const KEYBOARD: &[&str] = &["keyboard"];
const MOUSE: &[&str] = &["mouse"];
const POINTERS: &[&str] = &["mouse", "touchpad"];
const TOUCHPAD: &[&str] = &["touchpad"];

/// A setting a device can have of its own.
#[derive(Debug, Clone, Copy)]
pub struct Field {
    /// `hl.device`'s name for it.
    pub name: &'static str,
    /// The `input` option it stands in for on this kind of device, whose
    /// kind, range and wording it takes. Empty for [`ENABLED`].
    pub global: &'static str,
    /// The kinds of device it is offered for.
    pub kinds: &'static [&'static str],
}

const fn f(name: &'static str, global: &'static str, kinds: &'static [&'static str]) -> Field {
    Field { name, global, kinds }
}

/// Turning a device off.
pub const ENABLED: &str = "enabled";

/// The fields, in the order the page shows them.
pub const FIELDS: &[Field] = &[
    f(ENABLED, "", TOUCHPAD),
    f("kb_layout", "input.kb_layout", KEYBOARD),
    f("kb_variant", "input.kb_variant", KEYBOARD),
    f("repeat_rate", "input.repeat_rate", KEYBOARD),
    f("repeat_delay", "input.repeat_delay", KEYBOARD),
    f("numlock_by_default", "input.numlock_by_default", KEYBOARD),
    f("sensitivity", "input.sensitivity", POINTERS),
    f("accel_profile", "input.accel_profile", POINTERS),
    f("left_handed", "input.left_handed", POINTERS),
    f("natural_scroll", "input.natural_scroll", MOUSE),
    f("natural_scroll", "input.touchpad.natural_scroll", TOUCHPAD),
    f("scroll_factor", "input.scroll_factor", MOUSE),
    f("scroll_factor", "input.touchpad.scroll_factor", TOUCHPAD),
    f("tap_to_click", "input.touchpad.tap_to_click", TOUCHPAD),
    f("disable_while_typing", "input.touchpad.disable_while_typing", TOUCHPAD),
    f("clickfinger_behavior", "input.touchpad.clickfinger_behavior", TOUCHPAD),
    f("middle_button_emulation", "input.touchpad.middle_button_emulation", TOUCHPAD),
];

/// The field `name` on a `kind` of device, or on any kind when the kind is
/// not known (a device that is not connected).
pub fn field(name: &str, kind: Option<&str>) -> Option<&'static Field> {
    FIELDS.iter().filter(|f| f.name == name).find(|f| kind.is_none_or(|k| f.kinds.contains(&k)))
}

/// The `input` option a field stands in for.
pub fn global_opt(f: &Field) -> Option<&'static Opt> {
    look::find(f.global)
}

/// Whether changing a field asks to be kept, as its `input` option does.
/// Turning a device off does.
pub fn guarded(f: &Field) -> bool {
    f.name == ENABLED || look::guarded(f.global)
}

/// A field's value from the page, checked as its `input` option's would be.
pub fn parse(f: &Field, value: &Value) -> crate::error::Result<LookValue> {
    if f.name == ENABLED {
        return value
            .as_bool()
            .map(LookValue::Bool)
            .ok_or_else(|| crate::error::Error::other("on or off, as true or false"));
    }
    let opt = global_opt(f).ok_or_else(|| {
        crate::error::Error::other(format!("{} is not an input option", f.global))
    })?;
    look::parse(opt, value)
}

/// A connected device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Hyprland's name for it.
    pub name: String,
    /// One of [`KINDS`].
    pub kind: &'static str,
}

/// Parts of other devices that Hyprland lists as keyboards or mice: the
/// media and power keys of a keyboard, the lid, the power button. None has
/// settings worth giving.
const NOT_DEVICES: &[&str] = &[
    "consumer-control",
    "system-control",
    "power-button",
    "sleep-button",
    "video-bus",
    "hotkeys",
    "lid-switch",
    "pc-speaker",
    "intel-hid",
    "avrcp",
];

/// Whether a mouse is a touchpad, by the name its maker gave it.
pub fn is_touchpad(name: &str) -> bool {
    ["touchpad", "trackpad", "glidepoint", "clickpad"].iter().any(|w| name.contains(w))
}

/// The keyboards, mice and touchpads in `hyprctl devices -j`.
pub fn parse_devices(text: &str) -> Vec<Device> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return Vec::new() };
    let names = |list: &str| -> Vec<String> {
        v.get(list)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|d| d.get("name").and_then(Value::as_str))
            .filter(|n| !NOT_DEVICES.iter().any(|w| n.contains(w)))
            .map(str::to_string)
            .collect()
    };
    let mut out: Vec<Device> =
        names("keyboards").into_iter().map(|name| Device { name, kind: "keyboard" }).collect();
    for name in names("mice") {
        let kind = if is_touchpad(&name) { "touchpad" } else { "mouse" };
        out.push(Device { name, kind });
    }
    out
}

/// Ask Hyprland which devices there are.
pub fn read() -> Vec<Device> {
    crate::hyprctl::run_args(&["devices", "-j"]).map(|t| parse_devices(&t)).unwrap_or_default()
}

/// One of the user's own `hl.device` calls.
#[derive(Debug, Clone, PartialEq)]
pub struct HandDevice {
    /// The device it is for.
    pub name: String,
    /// Its fields as JSON, as the table has them.
    pub fields: Map<String, Value>,
    /// Its first line, counting from 1.
    pub line: usize,
    /// The file, for one the config loads; empty for the main one.
    pub file: String,
}

/// The `hl.device` calls in a config file, outside the app's blocks.
pub fn hand_devices(document: &str) -> Vec<HandDevice> {
    let outside = crate::rules::outside_blocks(document);
    let code = crate::import::strip_comments(&outside);
    crate::import::call_spans(&code, "hl.device")
        .into_iter()
        .filter_map(|(at, end)| {
            let body = &code[at..end];
            let open = body.find('{')?;
            let close = body.rfind('}')?;
            let table = crate::rules::literal_table_json(&body[open + 1..close])?;
            let mut fields = table.as_object()?.clone();
            let name = fields.remove("name")?.as_str()?.to_string();
            Some(HandDevice {
                name,
                fields,
                line: document[..at].matches('\n').count() + 1,
                file: String::new(),
            })
        })
        .collect()
}

/// The fields of one device in page order, then any the page does not
/// offer, by name.
fn ordered(fields: &BTreeMap<String, LookValue>) -> Vec<(&str, &LookValue)> {
    let mut out: Vec<(&str, &LookValue)> = Vec::new();
    for f in FIELDS {
        if let Some(v) = fields.get(f.name) {
            if !out.iter().any(|(n, _)| *n == f.name) {
                out.push((f.name, v));
            }
        }
    }
    for (k, v) in fields {
        if !out.iter().any(|(n, _)| n == k) {
            out.push((k, v));
        }
    }
    out
}

/// One device's `hl.device` call.
pub fn call(name: &str, fields: &BTreeMap<String, LookValue>) -> String {
    let mut parts = vec![format!("name = {}", crate::model::lua_quote(name))];
    parts.extend(ordered(fields).into_iter().map(|(k, v)| format!("{k} = {}", v.to_lua())));
    format!("hl.device({{ {} }})", parts.join(", "))
}

/// Every device's call, a line each; empty when none has settings.
pub fn lua(devices: &BTreeMap<String, BTreeMap<String, LookValue>>) -> String {
    devices
        .iter()
        .filter(|(_, f)| !f.is_empty())
        .map(|(name, fields)| call(name, fields) + "\n")
        .collect()
}

/// The guarded fields set for each device, to tell whether a change to them
/// needs keeping.
pub fn guarded_part(
    devices: &BTreeMap<String, BTreeMap<String, LookValue>>,
) -> BTreeMap<String, BTreeMap<String, LookValue>> {
    devices
        .iter()
        .map(|(name, fields)| {
            let kept = fields
                .iter()
                .filter(|(k, _)| field(k, None).is_some_and(guarded))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect::<BTreeMap<_, _>>();
            (name.clone(), kept)
        })
        .filter(|(_, f)| !f.is_empty())
        .collect()
}

/// What the page shows for each device: connected ones, then ones with
/// settings that are not connected now. `global` gives an `input` option's
/// value as it stands, for a field the device follows.
pub fn view(
    connected: &[Device],
    set: &BTreeMap<String, BTreeMap<String, LookValue>>,
    saved: &BTreeMap<String, BTreeMap<String, LookValue>>,
    theirs: &[HandDevice],
    global: &dyn Fn(&str) -> Option<LookValue>,
) -> Value {
    let mut rows: Vec<(String, Option<&'static str>, bool)> =
        connected.iter().map(|d| (d.name.clone(), Some(d.kind), true)).collect();
    for name in set.keys().chain(theirs.iter().map(|h| &h.name)) {
        if !rows.iter().any(|(n, _, _)| n == name) {
            rows.push((name.clone(), None, false));
        }
    }
    let empty = BTreeMap::new();
    let devices: Vec<Value> = rows
        .into_iter()
        .map(|(name, kind, connected)| {
            let own = set.get(&name).unwrap_or(&empty);
            let was = saved.get(&name).unwrap_or(&empty);
            let mine: Vec<&HandDevice> = theirs.iter().filter(|h| h.name == name).collect();
            // A device that is not connected shows the fields it has.
            let kind_of = kind.or_else(|| {
                // Only the fields the page has: one of the user's own that
                // it does not, such as kb_options, says nothing of the kind.
                let names: Vec<&str> = own
                    .keys()
                    .map(String::as_str)
                    .chain(mine.iter().flat_map(|h| h.fields.keys().map(String::as_str)))
                    .filter(|n| FIELDS.iter().any(|f| f.name == *n))
                    .collect();
                KINDS.iter().copied().find(|k| {
                    names.iter().all(|n| field(n, Some(k)).is_some()) && !names.is_empty()
                })
            });
            let fields: Vec<Value> = FIELDS
                .iter()
                .filter(|f| kind_of.is_some_and(|k| f.kinds.contains(&k)))
                .map(|f| field_view(f, own, was, &mine, global))
                .collect();
            json!({
                "name": name,
                "kind": kind_of.unwrap_or(""),
                "connected": connected,
                "count": own.len(),
                "fields": fields,
            })
        })
        .collect();
    json!(devices)
}

fn field_view(
    f: &Field,
    own: &BTreeMap<String, LookValue>,
    was: &BTreeMap<String, LookValue>,
    theirs: &[&HandDevice],
    global: &dyn Fn(&str) -> Option<LookValue>,
) -> Value {
    let opt = global_opt(f);
    let set = own.get(f.name);
    // The last of their lines for it wins in Hyprland too.
    let hand = theirs.iter().rev().find_map(|h| {
        let v = h.fields.get(f.name)?;
        let line = h.line;
        let file = h.file.clone();
        Some((
            opt.and_then(|o| look::parse(o, v).ok()).or_else(|| v.as_bool().map(LookValue::Bool)),
            line,
            file,
        ))
    });
    let following = if f.name == ENABLED {
        Some(LookValue::Bool(true))
    } else {
        global(f.global).or_else(|| opt.map(look::default_of))
    };
    let value = set
        .cloned()
        .or_else(|| hand.as_ref().and_then(|(v, _, _)| v.clone()))
        .or(following.clone())
        .unwrap_or(LookValue::Bool(false));
    let (label, hint, kind, min, max, step, choices) = match opt {
        Some(o) => (o.label, o.hint, json!(o.kind), o.min, o.max, o.step, json!(o.choices)),
        None => (
            "On",
            "Off, it does nothing until turned on again, here or by unplugging it.",
            json!("bool"),
            0.0,
            0.0,
            0.0,
            json!([]),
        ),
    };
    json!({
        "key": f.name,
        "label": label,
        "hint": hint,
        "kind": kind,
        "min": min,
        "max": max,
        "step": step,
        "choices": choices,
        "value": value.to_json(),
        "overridden": set.is_some(),
        "changed": set != was.get(f.name),
        "guarded": guarded(f),
        // Set in the user's own config: where, for the page to say.
        "theirs": hand.map(|(_, line, file)| json!([{ "line": line, "file": file, "alone": false }]))
            .unwrap_or_else(|| json!([])),
        // What it is when not set for this device: the option for all of them.
        "following": following.map(|v| v.to_json()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_field_stands_in_for_an_input_option_the_app_offers() {
        for f in FIELDS.iter().filter(|f| f.name != ENABLED) {
            assert!(global_opt(f).is_some(), "{} has no option {}", f.name, f.global);
            for k in f.kinds {
                assert!(KINDS.contains(k));
            }
        }
        assert_eq!(
            field("natural_scroll", Some("touchpad")).unwrap().global,
            "input.touchpad.natural_scroll"
        );
        assert_eq!(field("natural_scroll", Some("mouse")).unwrap().global, "input.natural_scroll");
        assert!(field("tap_to_click", Some("mouse")).is_none());
        assert!(guarded(field("left_handed", None).unwrap()));
        assert!(guarded(field(ENABLED, None).unwrap()));
    }

    #[test]
    fn devices_come_from_hyprctl_without_the_parts_of_others() {
        let d = parse_devices(
            r#"{"keyboards":[{"name":"melgeek-mojo68"},{"name":"melgeek-mojo68-consumer-control"},
                {"name":"power-button"},{"name":"at-translated-set-2-keyboard"}],
               "mice":[{"name":"logitech-usb-receiver-mouse"},{"name":"elan0676:00-04f3:3195-touchpad"},
                {"name":"logitech-usb-receiver-consumer-control-1"}],"tablets":[],"touch":[]}"#,
        );
        let got: Vec<(&str, &str)> = d.iter().map(|d| (d.name.as_str(), d.kind)).collect();
        assert_eq!(
            got,
            [
                ("melgeek-mojo68", "keyboard"),
                ("at-translated-set-2-keyboard", "keyboard"),
                ("logitech-usb-receiver-mouse", "mouse"),
                ("elan0676:00-04f3:3195-touchpad", "touchpad"),
            ]
        );
        assert!(parse_devices("not json").is_empty());
    }

    #[test]
    fn their_device_lines_are_read_outside_the_apps_blocks() {
        let text = "hl.config({ input = { sensitivity = 0 } })\n\
                    -- hl.device({ name = \"commented\", sensitivity = 1 })\n\
                    hl.device({\n    name = \"logi-mouse\",\n    sensitivity = -0.5,\n    natural_scroll = true,\n})\n";
        let h = hand_devices(text);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].name, "logi-mouse");
        assert_eq!(h[0].line, 3);
        assert_eq!(h[0].fields["sensitivity"], json!(-0.5));
        assert_eq!(h[0].fields["natural_scroll"], json!(true));
    }

    #[test]
    fn a_devices_settings_are_written_as_one_call_in_page_order() {
        let mut m = BTreeMap::new();
        let mut f = BTreeMap::new();
        f.insert("natural_scroll".to_string(), LookValue::Bool(true));
        f.insert("sensitivity".to_string(), LookValue::Float(-0.5));
        m.insert("logi-mouse".to_string(), f);
        m.insert("empty".to_string(), BTreeMap::new());
        assert_eq!(
            lua(&m),
            "hl.device({ name = \"logi-mouse\", sensitivity = -0.5, natural_scroll = true })\n"
        );
    }

    #[test]
    fn the_view_shows_what_is_set_theirs_or_what_the_device_follows() {
        let connected = vec![
            Device { name: "logi-mouse".into(), kind: "mouse" },
            Device { name: "pad-touchpad".into(), kind: "touchpad" },
        ];
        let mut set = BTreeMap::new();
        set.insert(
            "logi-mouse".to_string(),
            BTreeMap::from([("sensitivity".to_string(), LookValue::Float(-0.5))]),
        );
        set.insert(
            "gone-keyboard".to_string(),
            BTreeMap::from([("kb_layout".to_string(), LookValue::Text("de".into()))]),
        );
        let theirs = hand_devices("hl.device({ name = \"logi-mouse\", left_handed = true })\n");
        let global = |k: &str| (k == "input.sensitivity").then_some(LookValue::Float(0.25));
        let v = view(&connected, &set, &BTreeMap::new(), &theirs, &global);
        let rows = v.as_array().unwrap();
        assert_eq!(rows.len(), 3);
        let by = |row: &Value, key: &str| {
            row["fields"].as_array().unwrap().iter().find(|f| f["key"] == key).cloned().unwrap()
        };
        let sens = by(&rows[0], "sensitivity");
        assert_eq!(sens["value"], json!(-0.5));
        assert_eq!(sens["overridden"], true);
        assert_eq!(sens["changed"], true);
        assert_eq!(sens["following"], json!(0.25));
        let left = by(&rows[0], "left_handed");
        assert_eq!(left["value"], true, "theirs");
        assert_eq!(left["overridden"], false);
        assert_eq!(left["theirs"][0]["line"], 1);
        assert!(rows[0]["fields"].as_array().unwrap().iter().all(|f| f["key"] != "tap_to_click"));
        assert!(rows[1]["fields"].as_array().unwrap().iter().any(|f| f["key"] == ENABLED));
        assert_eq!(rows[2]["name"], "gone-keyboard");
        assert_eq!(rows[2]["connected"], false);
        // A field of the user's that the page has not is no reason to hide
        // the device's own.
        let theirs =
            hand_devices("hl.device({ name = \"gone-keyboard\", kb_options = \"caps:escape\" })\n");
        let v = view(&[], &set, &BTreeMap::new(), &theirs, &global);
        let gone = v.as_array().unwrap().iter().find(|r| r["name"] == "gone-keyboard").cloned();
        assert_eq!(gone.as_ref().unwrap()["kind"], "keyboard", "{gone:?}");
        assert_eq!(rows[2]["kind"], "keyboard");
    }
}
