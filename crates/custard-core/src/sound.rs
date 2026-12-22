//! The Sound page: which speakers and microphone are the default, and what
//! each sound device is set to.
//!
//! PipeWire's session manager, WirePlumber, keeps both. A default chosen
//! with `wpctl set-default` is remembered across logins, and when it is not
//! there (a headset that is off) the next best device plays until it is
//! back. A device's profile is how it is used: off, stereo, surround, HDMI,
//! a headset's music or call mode. WirePlumber remembers that too.
//!
//! Everything is read from one `pw-dump`.

use std::process::Command;

use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};

/// A speaker or a microphone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Node {
    /// PipeWire's id, for `wpctl`.
    pub id: u64,
    /// Its name, which the default is kept by.
    pub name: String,
    /// What it calls itself.
    pub label: String,
}

/// A way a device can be used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Profile {
    /// PipeWire's number for it, for `wpctl`.
    pub index: u64,
    /// What it is called.
    pub label: String,
    /// Whether what it needs is plugged in, as far as the device knows.
    pub plugged: bool,
}

/// A sound card, a headset, an HDMI output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Device {
    /// PipeWire's id, for `wpctl`.
    pub id: u64,
    /// What it calls itself.
    pub label: String,
    /// The profiles that can be chosen: every one but those that say
    /// nothing is plugged in for them, besides the one in use.
    pub profiles: Vec<Profile>,
    /// The profile in use.
    pub now: Option<u64>,
}

/// What was found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// Whether PipeWire answered.
    pub found: bool,
    /// Speakers and headphones.
    pub outputs: Vec<Node>,
    /// Microphones.
    pub inputs: Vec<Node>,
    /// Sound cards and the like.
    pub devices: Vec<Device>,
    /// The output the user chose, by name.
    pub chosen_output: Option<String>,
    /// The output in use.
    pub output: Option<String>,
    /// The input the user chose.
    pub chosen_input: Option<String>,
    /// The input in use.
    pub input: Option<String>,
}

/// PipeWire's stand-in when nothing can play.
const DUMMY: &str = "auto_null";

fn props(o: &Value) -> Option<&serde_json::Map<String, Value>> {
    o.pointer("/info/props")?.as_object()
}

fn text<'a>(map: &'a serde_json::Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key).and_then(Value::as_str)
}

impl Scan {
    /// Ask PipeWire.
    pub fn read() -> Scan {
        if cfg!(test) {
            return Scan::default();
        }
        let out = Command::new("pw-dump").output();
        let Ok(out) = out else { return Scan::default() };
        if !out.status.success() {
            return Scan::default();
        }
        Scan::parse(&String::from_utf8_lossy(&out.stdout))
    }

    /// Read a `pw-dump`.
    pub fn parse(dump: &str) -> Scan {
        let Ok(Value::Array(all)) = serde_json::from_str::<Value>(dump) else {
            return Scan::default();
        };
        let mut scan = Scan { found: true, ..Scan::default() };
        for o in &all {
            let kind = o.get("type").and_then(Value::as_str).unwrap_or("");
            let id = o.get("id").and_then(Value::as_u64).unwrap_or(0);
            if kind.ends_with(":Metadata") {
                for m in o.get("metadata").and_then(Value::as_array).into_iter().flatten() {
                    let name = m.pointer("/value/name").and_then(Value::as_str).map(String::from);
                    match m.get("key").and_then(Value::as_str) {
                        Some("default.configured.audio.sink") => scan.chosen_output = name,
                        Some("default.audio.sink") => scan.output = name,
                        Some("default.configured.audio.source") => scan.chosen_input = name,
                        Some("default.audio.source") => scan.input = name,
                        _ => {}
                    }
                }
                continue;
            }
            let Some(p) = props(o) else { continue };
            if kind.ends_with(":Node") {
                let class = text(p, "media.class").unwrap_or("");
                let name = text(p, "node.name").unwrap_or("").to_string();
                let label = text(p, "node.description")
                    .or_else(|| text(p, "node.nick"))
                    .unwrap_or(&name)
                    .to_string();
                let node = Node { id, name, label };
                match class {
                    "Audio/Sink" | "Audio/Duplex" => scan.outputs.push(node.clone()),
                    _ => {}
                }
                if matches!(class, "Audio/Source" | "Audio/Duplex" | "Audio/Source/Virtual") {
                    scan.inputs.push(node);
                }
            } else if kind.ends_with(":Device") && text(p, "media.class") == Some("Audio/Device") {
                let params = o.pointer("/info/params");
                let now = params
                    .and_then(|ps| ps.get("Profile"))
                    .and_then(Value::as_array)
                    .and_then(|a| a.first())
                    .and_then(|p| p.get("index"))
                    .and_then(Value::as_u64);
                let profiles = params
                    .and_then(|ps| ps.get("EnumProfile"))
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|e| {
                        let index = e.get("index").and_then(Value::as_u64)?;
                        let label = e
                            .get("description")
                            .or_else(|| e.get("name"))
                            .and_then(Value::as_str)?
                            .to_string();
                        let plugged = e.get("available").and_then(Value::as_str) != Some("no");
                        (plugged || Some(index) == now).then_some(Profile { index, label, plugged })
                    })
                    .collect();
                let label = text(p, "device.description")
                    .or_else(|| text(p, "device.nick"))
                    .or_else(|| text(p, "device.name"))
                    .unwrap_or("Sound device")
                    .to_string();
                scan.devices.push(Device { id, label, profiles, now });
            }
        }
        // The stand-in is no choice while something real is there.
        if scan.outputs.iter().any(|n| n.name != DUMMY) {
            scan.outputs.retain(|n| n.name != DUMMY);
        }
        scan
    }
}

/// A list to choose a default from: the devices there, with the chosen one
/// that is not there yet shown too, so the list says what was chosen.
fn choices(nodes: &[Node], chosen: Option<&str>, now: Option<&str>) -> serde_json::Value {
    let mut ids: Vec<String> = nodes.iter().map(|n| n.id.to_string()).collect();
    let mut labels: Vec<String> = nodes.iter().map(|n| n.label.clone()).collect();
    let mut at = nodes.iter().position(|n| Some(n.name.as_str()) == chosen);
    let missing = chosen.filter(|c| !nodes.iter().any(|n| n.name == *c));
    if let Some(name) = missing {
        ids.insert(0, String::new());
        labels.insert(0, format!("{} (not connected)", pretty(name)));
        at = Some(0);
    }
    let at = at.or_else(|| nodes.iter().position(|n| Some(n.name.as_str()) == now));
    let playing = nodes.iter().find(|n| Some(n.name.as_str()) == now).map(|n| n.label.clone());
    serde_json::json!({
        "ids": ids,
        "labels": labels,
        "at": at.unwrap_or(0),
        "missing": missing.map(pretty),
        "playing": playing,
        "dummy": now == Some(DUMMY),
    })
}

/// A device name for people: `bluez_output.2C_BE_EE_75_53_8E.1` says only
/// that it is Bluetooth.
fn pretty(name: &str) -> String {
    if name.starts_with("bluez_") {
        "a Bluetooth device".into()
    } else {
        name.to_string()
    }
}

/// The page's view.
pub fn view(scan: &Scan) -> Value {
    serde_json::json!({
        "found": scan.found,
        "output": choices(&scan.outputs, scan.chosen_output.as_deref(), scan.output.as_deref()),
        "input": choices(&scan.inputs, scan.chosen_input.as_deref(), scan.input.as_deref()),
        "devices": scan.devices.iter().map(|d| serde_json::json!({
            "id": d.id,
            "label": d.label,
            "ids": d.profiles.iter().map(|p| p.index).collect::<Vec<_>>(),
            "labels": d.profiles.iter().map(|p| p.label.clone()).collect::<Vec<_>>(),
            "at": d.profiles.iter().position(|p| Some(p.index) == d.now).unwrap_or(0),
            "off": d.profiles.iter().find(|p| Some(p.index) == d.now)
                .is_some_and(|p| p.label == "Off"),
            "unplugged": d.profiles.iter().find(|p| Some(p.index) == d.now)
                .is_some_and(|p| !p.plugged),
        })).collect::<Vec<_>>(),
    })
}

fn wpctl(args: &[&str]) -> Result<()> {
    if cfg!(test) {
        return Err(Error::other("no PipeWire in a test"));
    }
    let out = Command::new("wpctl")
        .args(args)
        .output()
        .map_err(|e| Error::other(format!("wpctl did not run: {e}")))?;
    if out.status.success() {
        Ok(())
    } else {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(Error::other(format!("wpctl {}: {why}", args.join(" "))))
    }
}

/// Wait a little for PipeWire to show a change, since `wpctl` returns
/// before it is made.
fn settle(done: impl Fn(&Scan) -> bool) -> Scan {
    let mut scan = Scan::read();
    for _ in 0..8 {
        if done(&scan) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(75));
        scan = Scan::read();
    }
    scan
}

/// Make node `id` the default output or input. Says what happened.
pub fn set_default(scan: &Scan, id: u64, output: bool) -> Result<(String, Scan)> {
    let list = if output { &scan.outputs } else { &scan.inputs };
    let node = list
        .iter()
        .find(|n| n.id == id)
        .ok_or_else(|| Error::other("that device is not there any more"))?;
    wpctl(&["set-default", &id.to_string()])?;
    let name = node.name.clone();
    let now = settle(|s| {
        let chosen = if output { &s.chosen_output } else { &s.chosen_input };
        chosen.as_deref() == Some(name.as_str())
    });
    let what = if output { "Sound plays on" } else { "Apps listen to" };
    Ok((format!("{what} {} now, and after your next login", node.label), now))
}

/// Use device `id` by its profile `index`. Says what happened.
pub fn set_profile(scan: &Scan, id: u64, index: u64) -> Result<(String, Scan)> {
    let device = scan
        .devices
        .iter()
        .find(|d| d.id == id)
        .ok_or_else(|| Error::other("that device is not there any more"))?;
    let profile = device
        .profiles
        .iter()
        .find(|p| p.index == index)
        .ok_or_else(|| Error::other(format!("{} has no such profile", device.label)))?;
    wpctl(&["set-profile", &id.to_string(), &index.to_string()])?;
    let now = settle(|s| s.devices.iter().any(|d| d.id == id && d.now == Some(index)));
    Ok((format!("{} is set to {} now", device.label, profile.label), now))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `pw-dump` cut down to what is read, as one machine had it: the
    /// Bluetooth headset chosen and off, the sound card off, so the stand-in
    /// plays.
    const DUMP: &str = r#"[
      {"id": 30, "type": "PipeWire:Interface:Metadata", "info": {"props": {}},
       "metadata": [
         {"key": "default.configured.audio.sink", "value": {"name": "bluez_output.2C_BE.1"}},
         {"key": "default.audio.sink", "value": {"name": "auto_null"}},
         {"key": "default.audio.source", "value": {"name": "alsa_input.usb-cam"}}
       ]},
      {"id": 34, "type": "PipeWire:Interface:Node", "info": {"props": {
         "media.class": "Audio/Sink", "node.name": "auto_null", "node.description": "Dummy Output"}}},
      {"id": 67, "type": "PipeWire:Interface:Node", "info": {"props": {
         "media.class": "Audio/Source", "node.name": "alsa_input.usb-cam",
         "node.description": "HD Pro Webcam C920 Analog Stereo"}}},
      {"id": 70, "type": "PipeWire:Interface:Node", "info": {"props": {
         "media.class": "Stream/Output/Audio", "node.name": "firefox"}}},
      {"id": 63, "type": "PipeWire:Interface:Device", "info": {
         "props": {"media.class": "Audio/Device", "device.description": "Starship/Matisse HD Audio Controller"},
         "params": {
           "Profile": [{"index": 0, "name": "off"}],
           "EnumProfile": [
             {"index": 0, "name": "off", "description": "Off", "available": "yes"},
             {"index": 2, "name": "output:analog-stereo", "description": "Analog Stereo Output", "available": "no"},
             {"index": 4, "name": "output:iec958-stereo", "description": "Digital Stereo (IEC958) Output", "available": "yes"},
             {"index": 20, "name": "pro-audio", "description": "Pro Audio", "available": "unknown"}
           ]}}}
    ]"#;

    #[test]
    fn a_dump_gives_the_devices_and_both_defaults() {
        let scan = Scan::parse(DUMP);
        assert!(scan.found);
        // The stand-in is the only output, so it stays.
        assert_eq!(scan.outputs.len(), 1);
        assert_eq!(scan.inputs[0].label, "HD Pro Webcam C920 Analog Stereo");
        assert_eq!(scan.chosen_output.as_deref(), Some("bluez_output.2C_BE.1"));
        assert_eq!(scan.output.as_deref(), Some("auto_null"));
        let card = &scan.devices[0];
        assert_eq!(card.now, Some(0));
        // A profile for a jack with nothing in it is not offered.
        let labels: Vec<&str> = card.profiles.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(labels, ["Off", "Digital Stereo (IEC958) Output", "Pro Audio"]);

        let v = view(&scan);
        assert_eq!(v["output"]["labels"][0], "a Bluetooth device (not connected)");
        assert_eq!(v["output"]["at"], 0);
        assert_eq!(v["output"]["dummy"], true);
        assert_eq!(v["input"]["at"], 0);
        assert_eq!(v["devices"][0]["off"], true);
        assert_eq!(v["devices"][0]["ids"][1], 4);
    }

    #[test]
    fn the_stand_in_goes_once_something_can_play() {
        let more = DUMP.replace(
            r#"{"id": 70,"#,
            r#"{"id": 80, "type": "PipeWire:Interface:Node", "info": {"props": {
               "media.class": "Audio/Sink", "node.name": "alsa_output.spdif",
               "node.description": "Digital Output"}}},
              {"id": 70,"#,
        );
        let scan = Scan::parse(&more);
        let names: Vec<&str> = scan.outputs.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["alsa_output.spdif"]);
    }

    #[test]
    fn nothing_from_pipewire_is_nothing_found() {
        assert!(!Scan::parse("").found);
        assert!(!Scan::read().found);
        let scan = Scan::parse(DUMP);
        assert!(set_default(&scan, 999, true).is_err());
        assert!(set_profile(&scan, 63, 2).is_err(), "unplugged, so not offered");
    }
}
