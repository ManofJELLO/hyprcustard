//! The Date and time page: the time zone, network time, the hardware clock,
//! and whether the clocks hyprcustard draws count 24 hours.
//!
//! systemd's timedated keeps the first three. `timedatectl show` reads them
//! as anyone; changing one asks for a password through the polkit agent,
//! as timedated's policy says, so a change runs off the UI thread and the
//! agent's prompt comes up meanwhile. Nothing here writes to `/etc`.

use std::collections::BTreeMap;
use std::process::Command;

use serde_json::{json, Value};

use crate::error::{Error, Result};

/// The regions of the zone database, in the order the page offers them.
/// Zones outside them (UTC, `Etc/GMT+5`, old names like `US/Pacific`) are
/// under [`OTHER`].
pub const REGIONS: &[&str] = &[
    "Africa",
    "America",
    "Antarctica",
    "Arctic",
    "Asia",
    "Atlantic",
    "Australia",
    "Europe",
    "Indian",
    "Pacific",
];

/// The region for every other zone.
pub const OTHER: &str = "Other";

/// The zone database's own list, with its links from old names.
const TZDATA: &str = "/usr/share/zoneinfo/tzdata.zi";

/// The zones of every country, one line each: a link there, such as
/// Europe/Stockholm (Berlin's since 2022), is a city people pick, not an
/// old name.
const ZONE_TAB: &str = "/usr/share/zoneinfo/zone.tab";

/// What timedated said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scan {
    /// Whether timedatectl answered.
    pub found: bool,
    /// The zone, such as `America/Los_Angeles`.
    pub timezone: String,
    /// Whether the time is set from the network.
    pub ntp: bool,
    /// Whether there is a network time service to turn on.
    pub can_ntp: bool,
    /// Whether the network time service has set the clock.
    pub synced: bool,
    /// Whether the hardware clock keeps local time rather than UTC, as
    /// Windows has it.
    pub local_rtc: bool,
    /// Every zone timedated knows.
    pub zones: Vec<String>,
    /// Old names and the zone each is now, such as `US/Pacific` for
    /// `America/Los_Angeles`, from the zone database: its links but those
    /// that are a country's zone (see [`old_names`]).
    pub links: BTreeMap<String, String>,
}

impl Scan {
    /// Ask timedated.
    pub fn read() -> Scan {
        let Some(show) = output(&["show"]) else {
            return Scan::default();
        };
        let mut scan = parse_show(&show);
        scan.zones = output(&["list-timezones"])
            .map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect())
            .unwrap_or_default();
        let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
        scan.links = old_names(&read(TZDATA), &read(ZONE_TAB));
        scan
    }

    /// The zone an old name stands for, or the zone itself.
    pub fn canonical<'a>(&'a self, zone: &'a str) -> &'a str {
        self.links.get(zone).map_or(zone, String::as_str)
    }
}

/// The links of `tzdata.zi` that are old names: not one of the countries'
/// zones `zone.tab` lists. Many cities are links now (Stockholm to Berlin,
/// Amsterdam to Brussels), and stay cities.
pub fn old_names(tzdata: &str, zone_tab: &str) -> BTreeMap<String, String> {
    let listed: std::collections::BTreeSet<&str> = zone_tab
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split('\t').nth(2))
        .map(str::trim)
        .collect();
    let mut links = parse_links(tzdata);
    links.retain(|name, _| !listed.contains(name.as_str()));
    links
}

/// The `L <zone> <old name>` lines of `tzdata.zi`.
pub fn parse_links(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            (w.next() == Some("L")).then_some(())?;
            let (to, from) = (w.next()?, w.next()?);
            Some((from.to_string(), to.to_string()))
        })
        .collect()
}

fn output(args: &[&str]) -> Option<String> {
    let out = Command::new("timedatectl").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `timedatectl show`'s `Key=value` lines.
pub fn parse_show(text: &str) -> Scan {
    let mut scan = Scan { found: true, ..Scan::default() };
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let yes = value.trim() == "yes";
        match key.trim() {
            "Timezone" => scan.timezone = value.trim().to_string(),
            "NTP" => scan.ntp = yes,
            "CanNTP" => scan.can_ntp = yes,
            "NTPSynchronized" => scan.synced = yes,
            "LocalRTC" => scan.local_rtc = yes,
            _ => {}
        }
    }
    scan
}

/// Which region a zone is under.
pub fn region_of(zone: &str) -> &'static str {
    let first = zone.split('/').next().unwrap_or("");
    match REGIONS.iter().find(|r| **r == first && zone.contains('/')) {
        Some(r) => r,
        None => OTHER,
    }
}

/// How the page names a zone in its region's list: `Buenos Aires
/// (Argentina)` for `America/Argentina/Buenos_Aires`, the whole name under
/// Other, but for UTC and the fixed offsets: `Etc/GMT+5` is five hours
/// behind, `UTC-5`, as the database's signs are the other way round.
pub fn place(zone: &str) -> String {
    match zone.strip_prefix("Etc/") {
        Some("UTC") => return "UTC".into(),
        Some(gmt) if gmt.starts_with("GMT") && gmt.len() > 3 => {
            let flipped: String = gmt[3..]
                .chars()
                .map(|c| match c {
                    '+' => '-',
                    '-' => '+',
                    c => c,
                })
                .collect();
            return format!("UTC{flipped}");
        }
        _ => {}
    }
    let region = region_of(zone);
    let rest =
        if region == OTHER { zone } else { zone.split_once('/').map(|(_, r)| r).unwrap_or(zone) };
    let rest = rest.replace('_', " ");
    match rest.rsplit_once('/') {
        Some((country, city)) if region != OTHER => {
            format!("{city} ({})", country.replace('/', ", "))
        }
        _ => rest,
    }
}

/// Where a zone of Other sorts: UTC, then the offsets from far behind to
/// far ahead, then the rest by name.
fn other_order(label: &str) -> (u8, i32, String) {
    match label.strip_prefix("UTC") {
        Some("") => (0, 0, String::new()),
        Some(n) => (1, n.parse().unwrap_or(0), String::new()),
        None => (2, 0, label.to_lowercase()),
    }
}

/// The page's view: the zones by region, old names left out, with where
/// the one in use is.
pub fn view(scan: &Scan) -> Value {
    let now = scan.canonical(&scan.timezone).to_string();
    let mut zones: Vec<String> = scan
        .zones
        .iter()
        .filter(|z| !scan.links.contains_key(*z) && *z != "Factory")
        .cloned()
        .collect();
    if !now.is_empty() && !zones.contains(&now) {
        zones.push(now.clone());
    }
    let mut regions = Vec::new();
    for name in REGIONS.iter().copied().chain([OTHER]) {
        let mut inside: Vec<(String, String)> =
            zones.iter().filter(|z| region_of(z) == name).map(|z| (place(z), z.clone())).collect();
        if inside.is_empty() {
            continue;
        }
        if name == OTHER {
            inside.sort_by_key(|(label, _)| other_order(label));
        } else {
            inside.sort_by_key(|(label, _)| label.to_lowercase());
        }
        let at = inside.iter().position(|(_, z)| *z == now);
        regions.push(json!({
            "name": name,
            "labels": inside.iter().map(|(l, _)| l).collect::<Vec<_>>(),
            "zones": inside.iter().map(|(_, z)| z).collect::<Vec<_>>(),
            "at": at.map_or(-1, |a| a as i64),
        }));
    }
    let region = regions.iter().position(|r| r["at"].as_i64().unwrap_or(-1) >= 0);
    json!({
        "found": scan.found,
        "timezone": scan.timezone,
        "place": place(&now),
        // The old name it is set by, when it is.
        "alias": if now == scan.timezone { "" } else { scan.timezone.as_str() },
        "ntp": scan.ntp,
        "canNtp": scan.can_ntp,
        "synced": scan.synced,
        "localRtc": scan.local_rtc,
        "regions": regions,
        "region": region.map_or(0, |r| r as i64),
    })
}

/// A change to make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Into this zone.
    Timezone(String),
    /// Network time on or off.
    Ntp(bool),
    /// The hardware clock in local time, or in UTC.
    LocalRtc(bool),
    /// The clock to `YYYY-MM-DD HH:MM[:SS]`.
    Time(String),
}

impl Change {
    /// The change a page payload asks for: one of `timezone`, `ntp`,
    /// `localRtc` or `time`.
    pub fn from_payload(payload: &Value, scan: &Scan) -> Result<Change> {
        if let Some(zone) = payload.get("timezone").and_then(Value::as_str) {
            if !scan.zones.is_empty() && !scan.zones.iter().any(|z| z == zone) {
                return Err(Error::other(format!("{zone} is not a time zone")));
            }
            return Ok(Change::Timezone(zone.to_string()));
        }
        if let Some(on) = payload.get("ntp").and_then(Value::as_bool) {
            if on && !scan.can_ntp {
                return Err(Error::other(
                    "there is no network time service to turn on (systemd-timesyncd, chrony or ntpd)",
                ));
            }
            return Ok(Change::Ntp(on));
        }
        if let Some(on) = payload.get("localRtc").and_then(Value::as_bool) {
            return Ok(Change::LocalRtc(on));
        }
        if let Some(t) = payload.get("time").and_then(Value::as_str) {
            if scan.ntp {
                return Err(Error::other(
                    "turn off Set automatically first; the network sets the time",
                ));
            }
            return Ok(Change::Time(time_text(t)?));
        }
        Err(Error::other("time.set needs timezone, ntp, localRtc or time"))
    }

    fn args(&self) -> Vec<String> {
        let yes = |on: &bool| if *on { "true" } else { "false" }.to_string();
        match self {
            Change::Timezone(z) => vec!["set-timezone".into(), z.clone()],
            Change::Ntp(on) => vec!["set-ntp".into(), yes(on)],
            // Without --adjust-system-clock the hardware clock is read
            // again in its new sense, which would move the system time.
            Change::LocalRtc(on) => {
                vec!["set-local-rtc".into(), yes(on), "--adjust-system-clock".into()]
            }
            Change::Time(t) => vec!["set-time".into(), t.clone()],
        }
    }

    /// What the toast says once it is done.
    fn done(&self) -> String {
        match self {
            Change::Timezone(z) => format!("The time zone is {} now", place(z)),
            Change::Ntp(true) => "The time is set from the network now".into(),
            Change::Ntp(false) => "The time is yours to set now".into(),
            Change::LocalRtc(true) => {
                "The hardware clock keeps local time now, as Windows does".into()
            }
            Change::LocalRtc(false) => "The hardware clock keeps UTC now".into(),
            Change::Time(t) => format!("The clock is set to {t}"),
        }
    }
}

/// `2026-12-22 8:05` as timedatectl takes it, `2026-12-22 08:05:00`.
pub fn time_text(t: &str) -> Result<String> {
    let bad = || Error::other(format!("{t} is not a date and time like 2026-12-22 08:05"));
    let (date, time) = t.trim().split_once(char::is_whitespace).ok_or_else(bad)?;
    let d: Vec<u32> =
        date.split('-').map(|p| p.parse().map_err(|_| bad())).collect::<Result<_>>()?;
    let c: Vec<u32> =
        time.trim().split(':').map(|p| p.parse().map_err(|_| bad())).collect::<Result<_>>()?;
    let ok = d.len() == 3
        && (1970..=9999).contains(&d[0])
        && (1..=12).contains(&d[1])
        && (1..=31).contains(&d[2])
        && (2..=3).contains(&c.len())
        && c[0] < 24
        && c[1] < 60
        && c.get(2).is_none_or(|s| *s < 60);
    if !ok {
        return Err(bad());
    }
    Ok(format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        d[0],
        d[1],
        d[2],
        c[0],
        c[1],
        c.get(2).copied().unwrap_or(0)
    ))
}

/// Make the change. Blocks while the polkit agent asks for a password, so
/// never on the UI thread.
pub fn apply(change: &Change) -> Result<String> {
    let out = Command::new("timedatectl")
        .args(change.args())
        .output()
        .map_err(|e| Error::other(format!("could not run timedatectl: {e}")))?;
    if out.status.success() {
        return Ok(change.done());
    }
    Err(Error::other(refusal(&String::from_utf8_lossy(&out.stderr))))
}

/// What timedatectl's complaint means for the user.
pub fn refusal(stderr: &str) -> String {
    let s = stderr.trim();
    let lower = s.to_lowercase();
    if lower.contains("interactive authentication required") {
        "Nothing asked for your password: that takes a polkit agent, such as hyprpolkitagent \
         (see the Overview page)"
            .into()
    } else if lower.contains("not authorized")
        || lower.contains("access denied")
        || lower.contains("dismissed")
        || lower.contains("cancel")
    {
        "Not changed: the password was not given".into()
    } else if lower.contains("ntp not supported") {
        "There is no network time service to turn on (systemd-timesyncd, chrony or ntpd)".into()
    } else if lower.contains("automatic time synchronization is enabled") {
        "Turn off Set automatically first; the network sets the time".into()
    } else if s.is_empty() {
        "timedatectl failed without saying why".into()
    } else {
        format!("timedatectl: {}", s.trim_start_matches("Failed to ").trim_end_matches('.'))
    }
}

// ---------------------------------------------------------------------------
// 12 or 24 hours, in a Qt date format
// ---------------------------------------------------------------------------

/// Whether a Qt date format shows 24-hour time: an hour, and no AM/PM.
pub fn is_24(format: &str) -> bool {
    let plain = unquoted(format);
    plain.contains('H') || (plain.contains('h') && !plain.contains(['A', 'a']))
}

/// The same format in 24 or 12 hours: `h:mm AP` and `HH:mm` turn into each
/// other, and text in quotes is left alone.
pub fn with_24(format: &str, on: bool) -> String {
    if is_24(format) == on || !unquoted(format).contains(['h', 'H']) {
        return format.to_string();
    }
    let parts = split_quoted(format);
    if on {
        parts
            .into_iter()
            .map(|(text, quoted)| {
                if quoted {
                    return text;
                }
                let mut s = text.replace(" AP", "").replace(" ap", "");
                s = s.replace("AP", "").replace("ap", "");
                s = s.replace(" A", "").replace(" a", "").replace(['A', 'a'], "");
                s.replace("hh", "HH").replace('h', "HH").replace("HHHH", "HH")
            })
            .collect()
    } else {
        // After the last hour, minute or second of the time.
        let mut out = String::new();
        let mut last_end = None;
        for (text, quoted) in parts {
            if quoted {
                out.push_str(&text);
                continue;
            }
            let s = text.replace("HH", "h").replace('H', "h");
            let mut run_end = None;
            let chars: Vec<char> = s.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                if matches!(chars[i], 'h' | 'm' | 's' | 'z') {
                    while i < chars.len() && matches!(chars[i], 'h' | 'm' | 's' | 'z' | ':' | '.') {
                        i += 1;
                    }
                    run_end = Some(out.len() + chars[..i].iter().collect::<String>().len());
                } else {
                    i += 1;
                }
            }
            out.push_str(&s);
            if run_end.is_some() {
                last_end = run_end;
            }
        }
        match last_end {
            Some(at) => {
                let trimmed = out[..at].trim_end_matches([':', '.']).len();
                format!("{} AP{}", &out[..trimmed], &out[trimmed..])
            }
            None => out,
        }
    }
}

/// The format without its quoted text.
fn unquoted(format: &str) -> String {
    split_quoted(format).into_iter().filter(|(_, q)| !q).map(|(t, _)| t).collect()
}

/// The format in runs of plain and quoted text, quotes kept with theirs.
fn split_quoted(format: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut run = String::new();
    let mut quoted = false;
    for c in format.chars() {
        if c == '\'' {
            if quoted {
                run.push(c);
                out.push((std::mem::take(&mut run), true));
                quoted = false;
            } else {
                if !run.is_empty() {
                    out.push((std::mem::take(&mut run), false));
                }
                run.push(c);
                quoted = true;
            }
        } else {
            run.push(c);
        }
    }
    if !run.is_empty() {
        out.push((run, quoted));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timedatectls_show_is_read() {
        let s = parse_show(
            "Timezone=US/Pacific\nLocalRTC=no\nCanNTP=yes\nNTP=yes\nNTPSynchronized=no\n\
             TimeUSec=Tue 2026-12-22 08:19:44 PST\n",
        );
        assert!(s.found);
        assert_eq!(s.timezone, "US/Pacific");
        assert!(s.ntp && s.can_ntp && !s.synced && !s.local_rtc);
    }

    #[test]
    fn zones_are_named_by_place_within_their_region() {
        assert_eq!(region_of("America/Los_Angeles"), "America");
        assert_eq!(region_of("US/Pacific"), OTHER);
        assert_eq!(region_of("UTC"), OTHER);
        assert_eq!(region_of("Europe"), OTHER, "a bare region name is no zone of it");
        assert_eq!(place("America/Los_Angeles"), "Los Angeles");
        assert_eq!(place("America/Argentina/Buenos_Aires"), "Buenos Aires (Argentina)");
        assert_eq!(place("America/North_Dakota/New_Salem"), "New Salem (North Dakota)");
        assert_eq!(place("Etc/GMT+5"), "UTC-5", "five hours behind");
        assert_eq!(place("Etc/UTC"), "UTC");
        assert_eq!(place("US/Pacific"), "US/Pacific");
    }

    #[test]
    fn the_view_finds_the_zone_in_use_even_when_the_list_lacks_it() {
        let scan = Scan {
            found: true,
            timezone: "Asia/Tokyo".into(),
            zones: vec!["Europe/Paris".into(), "America/New_York".into(), "Europe/Berlin".into()],
            ..Scan::default()
        };
        let v = view(&scan);
        let names: Vec<&str> =
            v["regions"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["America", "Asia", "Europe"]);
        assert_eq!(v["region"], 1);
        assert_eq!(v["regions"][1]["at"], 0);
        assert_eq!(v["regions"][2]["labels"], json!(["Berlin", "Paris"]));
        assert_eq!(v["regions"][2]["at"], -1);
    }

    #[test]
    fn a_city_that_is_a_link_now_is_still_a_city() {
        let links = old_names(
            "L Europe/Berlin Europe/Stockholm\nL America/Los_Angeles US/Pacific\nL America/Toronto America/Montreal\n",
            "# comment\tx\ty\nSE\t+5920+01803\tEurope/Stockholm\nDE\t+5230+01322\tEurope/Berlin\tmost of Germany\n",
        );
        assert_eq!(links.keys().collect::<Vec<_>>(), ["America/Montreal", "US/Pacific"]);
        let scan = Scan {
            found: true,
            timezone: "Europe/Stockholm".into(),
            zones: ["Europe/Berlin", "Europe/Stockholm", "US/Pacific", "America/Los_Angeles"]
                .map(String::from)
                .to_vec(),
            links,
            ..Scan::default()
        };
        let v = view(&scan);
        assert_eq!(v["place"], "Stockholm");
        assert_eq!(v["alias"], "");
        let europe =
            v["regions"].as_array().unwrap().iter().find(|r| r["name"] == "Europe").unwrap();
        assert_eq!(europe["labels"], json!(["Berlin", "Stockholm"]));
        assert_eq!(europe["at"], 1);
    }

    #[test]
    fn an_old_name_is_shown_as_the_place_it_stands_for() {
        let links = parse_links(
            "R x 1 2 - Mar Su>=8 2 1 D\nL America/Los_Angeles US/Pacific\nL Etc/UTC UTC\nZ Asia/Tokyo 9:18:59 - LMT 1887\n",
        );
        assert_eq!(links["US/Pacific"], "America/Los_Angeles");
        let scan = Scan {
            found: true,
            timezone: "US/Pacific".into(),
            zones: [
                "America/Los_Angeles",
                "US/Pacific",
                "UTC",
                "Etc/UTC",
                "Etc/GMT+5",
                "Etc/GMT-14",
                "Factory",
                "EST5EDT",
            ]
            .map(String::from)
            .to_vec(),
            links,
            ..Scan::default()
        };
        let v = view(&scan);
        assert_eq!(v["place"], "Los Angeles");
        assert_eq!(v["alias"], "US/Pacific");
        assert_eq!(v["regions"][0]["labels"], json!(["Los Angeles"]), "the old name is left out");
        assert_eq!(v["regions"][0]["at"], 0);
        assert_eq!(v["regions"][1]["labels"], json!(["UTC", "UTC-5", "UTC+14", "EST5EDT"]));
        assert_eq!(v["regions"][1]["zones"][1], "Etc/GMT+5");
    }

    #[test]
    fn changes_are_checked_before_timedatectl_is_asked() {
        let scan = Scan {
            found: true,
            zones: vec!["Europe/Paris".into()],
            ntp: true,
            can_ntp: false,
            ..Scan::default()
        };
        let p = |v: Value| Change::from_payload(&v, &scan);
        assert_eq!(
            p(json!({ "timezone": "Europe/Paris" })).unwrap(),
            Change::Timezone("Europe/Paris".into())
        );
        assert!(p(json!({ "timezone": "Mars/Olympus" })).is_err());
        assert!(p(json!({ "ntp": true })).is_err(), "nothing to turn on");
        assert_eq!(p(json!({ "ntp": false })).unwrap(), Change::Ntp(false));
        assert!(p(json!({ "time": "2026-12-22 08:05" })).is_err(), "the network sets it");
        assert_eq!(
            Change::LocalRtc(true).args(),
            ["set-local-rtc", "true", "--adjust-system-clock"]
        );
    }

    #[test]
    fn a_typed_time_is_made_whole_or_refused() {
        assert_eq!(time_text("2026-12-22 8:05").unwrap(), "2026-12-22 08:05:00");
        assert_eq!(time_text(" 2026-1-2  23:59:30 ").unwrap(), "2026-01-02 23:59:30");
        for bad in
            ["2026-12-22", "2026-13-01 08:00", "2026-12-22 24:00", "tomorrow 8:00", "2026-12-22 8"]
        {
            assert!(time_text(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn timedatectls_refusals_are_told_plainly() {
        assert!(refusal("Failed to set time zone: Interactive authentication required.")
            .contains("polkit agent"));
        assert!(refusal("Failed to set time zone: Access denied").contains("not given"));
        assert_eq!(
            refusal("Failed to set time zone: Invalid time zone 'x'."),
            "timedatectl: set time zone: Invalid time zone 'x'"
        );
    }

    #[test]
    fn a_clock_format_turns_between_12_and_24_hours() {
        assert!(!is_24("ddd MM/dd  h:mm AP"));
        assert!(is_24("ddd MM/dd  HH:mm"));
        assert!(is_24("h:mm"), "an hour without AM or PM counts 24");
        assert!(!is_24("ddd MM/dd"));
        assert_eq!(with_24("ddd MM/dd  h:mm AP", true), "ddd MM/dd  HH:mm");
        assert_eq!(with_24("ddd MM/dd  HH:mm", false), "ddd MM/dd  h:mm AP");
        assert_eq!(with_24("h:mm:ss ap", true), "HH:mm:ss");
        assert_eq!(with_24("HH:mm:ss ddd", false), "h:mm:ss AP ddd");
        assert_eq!(with_24("hh:mm AP", true), "HH:mm");
        assert_eq!(with_24("ddd MM/dd", true), "ddd MM/dd", "no time, nothing to turn");
        assert_eq!(with_24("'at' h:mm AP", true), "'at' HH:mm", "quoted text is kept");
        assert_eq!(with_24("'Hour' HH:mm", false), "'Hour' h:mm AP");
        assert_eq!(with_24("HH:mm", true), "HH:mm", "already so");
    }
}
