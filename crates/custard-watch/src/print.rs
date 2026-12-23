//! Following the user's print jobs, for the bar: `--print-jobs`.
//!
//! It asks the CUPS on this machine which of the user's jobs are waiting or
//! printing, and prints a line of JSON each time that changes. A printer
//! that has stopped for something only a person can mend (paper, a jam, a
//! cover) is told of with an ordinary notification, taken back when it has
//! been seen to; so is a job that could not be printed.
//!
//! It sleeps while nothing prints: CUPS itself says when a job starts, on
//! the system bus, for a subscription of a day that is renewed. Only while
//! there are jobs does it look every two seconds, for their pages. It ends
//! when standard input closes, as it does when the bar goes.

use std::collections::{BTreeMap, HashMap};
use std::io::{self, BufRead, Write};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::dbus::{self, put_number, put_text, system_bus, Bus, Target, SIGNAL};
use crate::ipp::{self, Group, Put};

const SOCKET: &str = "/run/cups/cups.sock";
/// What marks the subscription as this program's, to renew and not add to.
const MARK: &str = "hyprcustard";
/// How long CUPS keeps it, and when it is renewed.
const LEASE: i32 = 24 * 60 * 60;
const RENEW: Duration = Duration::from_secs(12 * 60 * 60);
/// How often to look: with jobs; with none, when CUPS cannot say; and while
/// there is no CUPS to ask.
const BUSY: Duration = Duration::from_secs(2);
const BLIND: Duration = Duration::from_secs(10);
const ABSENT: Duration = Duration::from_secs(60);
/// How long a printer's trouble lasts before it is told of.
const SETTLE: Duration = Duration::from_secs(5);
/// And when it is only taking its time to answer.
const SETTLE_REACHING: Duration = Duration::from_secs(30);
/// Finished jobs kept in the list, for a bar whose list is open.
const KEPT: usize = 20;

enum Wake {
    /// CUPS says that something changed.
    Changed,
    /// The bus is gone: changes are no longer heard, so they are looked for.
    Deaf,
    Cancel(i32),
    /// The bar is gone.
    End,
}

/// Where a job is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Waiting,
    Held,
    Printing,
    Done,
    Canceled,
    Failed,
}

impl State {
    fn over(self) -> bool {
        matches!(self, State::Done | State::Canceled | State::Failed)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Job {
    id: i32,
    name: String,
    printer: String,
    state: State,
    /// What is in the way, for a person to see to.
    trouble: Option<&'static str>,
    pages: i32,
    of: i32,
}

/// The printer's name in `ipp://host/printers/Brother_HL`, as people write
/// it.
fn printer_name(uri: &str) -> String {
    let last = uri.trim_end_matches('/').rsplit('/').next().unwrap_or("").as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < last.len() {
        let hex = (last[at] == b'%')
            .then(|| std::str::from_utf8(last.get(at + 1..at + 3)?).ok())
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(last[at]));
        at += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).replace('_', " ")
}

/// What is in a printer's way, from the reasons it gives for its state. A
/// warning is none: paper that is low still prints.
fn trouble<'a>(reasons: impl Iterator<Item = &'a str>) -> Option<&'static str> {
    const KNOWN: &[(&str, &str)] = &[
        ("media-jam", "Paper jam"),
        ("media-empty", "Out of paper"),
        ("media-needed", "Out of paper"),
        ("cover-open", "A cover is open"),
        ("door-open", "A cover is open"),
        ("interlock-open", "A cover is open"),
        ("toner-empty", "Out of toner"),
        ("marker-supply-empty", "Out of toner or ink"),
        ("input-tray-missing", "The paper tray is missing"),
        ("output-tray-missing", "The output tray is missing"),
        ("output-area-full", "The output tray is full"),
        ("marker-waste-full", "The waste toner box is full"),
        ("offline", "The printer is offline"),
        ("shutdown", "The printer is off"),
        ("timed-out", REACHING),
        ("connecting-to-device", REACHING),
        ("cups-missing-filter", "Its driver is missing"),
        ("cups-insecure-filter", "Its driver cannot be used"),
        ("paused", "The printer is paused"),
    ];
    let mut found: Option<usize> = None;
    let mut other = false;
    for r in reasons {
        let (name, how) = ["-error", "-warning", "-report"]
            .iter()
            .find_map(|s| Some((r.strip_suffix(s)?, *s)))
            .unwrap_or((r, ""));
        // Being away is told of as a mere report by some, and stops the job
        // all the same.
        let away = matches!(name, "offline" | "connecting-to-device" | "shutdown" | "timed-out");
        if !away && matches!(how, "-warning" | "-report") {
            continue;
        }
        match KNOWN.iter().position(|(k, _)| *k == name) {
            Some(i) => found = Some(found.map_or(i, |f| f.min(i))),
            None => other |= how == "-error",
        }
    }
    found.map(|i| KNOWN[i].1).or(other.then_some("The printer needs a look"))
}

/// Said of a printer that has not answered yet, which often just takes a
/// while.
const REACHING: &str = "The printer does not answer";

fn job(g: &Group) -> Option<Job> {
    let state = match g.int("job-state")? {
        3 => State::Waiting,
        4 => State::Held,
        5 | 6 => State::Printing,
        7 => State::Canceled,
        8 => State::Failed,
        9 => State::Done,
        _ => return None,
    };
    let held_for_password =
        g.texts("job-state-reasons").any(|r| r == "cups-held-for-authentication");
    let trouble = match state {
        s if s.over() => None,
        State::Held if held_for_password => Some("The printer wants a password"),
        State::Held => None,
        _ => trouble(g.texts("job-printer-state-reasons")),
    };
    let count = |names: [&str; 2]| names.iter().filter_map(|n| g.int(n)).max().unwrap_or(0).max(0);
    let name = g.text("job-name").trim();
    Some(Job {
        id: g.int("job-id")?,
        name: if name.is_empty() { "A document".into() } else { name.into() },
        printer: printer_name(g.text("job-printer-uri")),
        state,
        trouble,
        pages: count(["job-impressions-completed", "job-media-sheets-completed"]),
        of: count(["job-impressions", "job-media-sheets"]),
    })
}

impl Job {
    /// What the bar says of it. Pages only where the printer counts them.
    fn status(&self) -> String {
        if let Some(t) = self.trouble {
            return t.into();
        }
        match self.state {
            State::Waiting => "Waiting".into(),
            State::Held => "On hold".into(),
            State::Printing if self.pages > 0 && self.of >= self.pages => {
                format!("Printing, {} of {} pages", self.pages, self.of)
            }
            State::Printing if self.pages > 0 => {
                format!("Printing, {} {} so far", self.pages, plural(self.pages))
            }
            State::Printing => "Printing".into(),
            State::Done => "Printed".into(),
            State::Canceled => "Canceled".into(),
            State::Failed => "Could not be printed".into(),
        }
    }

    fn json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "printer": self.printer,
            "status": self.status(),
            "trouble": self.trouble.is_some() || self.state == State::Failed,
            "printing": self.state == State::Printing && self.trouble.is_none(),
            "over": self.state.over(),
        })
    }
}

fn plural(pages: i32) -> &'static str {
    if pages == 1 {
        "page"
    } else {
        "pages"
    }
}

/// A notification to send, take back, or leave.
#[derive(Debug, PartialEq)]
enum Say {
    /// About a printer's trouble, to take back by its name.
    Trouble {
        printer: String,
        what: &'static str,
        job: String,
    },
    Over {
        printer: String,
    },
    Failed {
        printer: String,
        job: String,
    },
    Done {
        printer: String,
        job: String,
    },
}

/// What is known of the jobs, and what has been said of them.
#[derive(Default)]
struct Board {
    jobs: BTreeMap<i32, Job>,
    /// The newest job there has been: later ones are new.
    newest: i32,
    /// Each printer's trouble, since when, and whether it was told of.
    troubles: HashMap<String, (&'static str, Instant, bool)>,
}

impl Board {
    fn busy(&self) -> bool {
        self.jobs.values().any(|j| !j.state.over())
    }

    /// The first job worth asking about.
    fn first(&self) -> i32 {
        let going = self.jobs.values().find(|j| !j.state.over()).map(|j| j.id);
        going.unwrap_or(self.newest + 1)
    }

    /// Take in what CUPS says of the jobs from [`Board::first`] on, and
    /// answer what there is to say.
    fn take(&mut self, now: Instant, found: Vec<Job>) -> Vec<Say> {
        let first = self.first();
        let mut say = Vec::new();
        // One CUPS no longer knows: it keeps no history, or was cleared.
        for j in self.jobs.values_mut().filter(|j| j.id >= first && !j.state.over()) {
            if !found.iter().any(|f| f.id == j.id) {
                (j.state, j.trouble) = (State::Done, None);
                say.push(Say::Done { printer: j.printer.clone(), job: j.name.clone() });
            }
        }
        for f in found {
            let was_over = self.jobs.get(&f.id).is_some_and(|j| j.state.over());
            let (printer, job) = (f.printer.clone(), f.name.clone());
            match f.state {
                State::Failed if !was_over => say.push(Say::Failed { printer, job }),
                State::Done if !was_over => say.push(Say::Done { printer, job }),
                _ => {}
            }
            self.newest = self.newest.max(f.id);
            self.jobs.insert(f.id, f);
        }

        let mut now_in: Vec<(String, &'static str, String)> = Vec::new();
        for j in self.jobs.values() {
            if let Some(t) = j.trouble {
                if !now_in.iter().any(|(p, ..)| *p == j.printer) {
                    now_in.push((j.printer.clone(), t, j.name.clone()));
                }
            }
        }
        self.troubles.retain(|printer, (_, _, told)| {
            let still = now_in.iter().any(|(p, ..)| p == printer);
            if !still && *told {
                say.push(Say::Over { printer: printer.clone() });
            }
            still
        });
        for (printer, what, job) in now_in {
            let t = self.troubles.entry(printer.clone()).or_insert((what, now, false));
            if t.0 != what {
                *t = (what, now, false);
            }
            let settle = if what == REACHING { SETTLE_REACHING } else { SETTLE };
            if !t.2 && now.duration_since(t.1) >= settle {
                t.2 = true;
                say.push(Say::Trouble { printer, what, job });
            }
        }

        let over: Vec<i32> = self.jobs.values().filter(|j| j.state.over()).map(|j| j.id).collect();
        for id in over.iter().take(over.len().saturating_sub(KEPT)) {
            self.jobs.remove(id);
        }
        say
    }

    fn json(&self) -> String {
        json!({ "jobs": self.jobs.values().map(Job::json).collect::<Vec<_>>() }).to_string()
    }
}

/// The CUPS on this machine.
struct Cups {
    socket: PathBuf,
    user: String,
}

const ASKED: &[&str] = &[
    "job-id",
    "job-name",
    "job-printer-uri",
    "job-state",
    "job-state-reasons",
    "job-printer-state-reasons",
    "job-impressions",
    "job-impressions-completed",
    "job-media-sheets",
    "job-media-sheets-completed",
];

impl Cups {
    fn ask(
        &self,
        operation: u16,
        about: &[(&str, Put)],
        group: Option<(u8, &[(&str, Put)])>,
    ) -> io::Result<ipp::Answer> {
        let request = ipp::request(operation, &self.user, about, group);
        let a = ipp::ask(&self.socket, &self.user, &request)?;
        if a.ok() || a.status == ipp::NOT_FOUND {
            Ok(a)
        } else {
            Err(io::Error::other(format!("CUPS refused, with {:#06x}", a.status)))
        }
    }

    fn jobs(&self, which: &str, first: Option<i32>) -> io::Result<Vec<Job>> {
        let mut about = vec![
            ("which-jobs", Put::Keywords(std::slice::from_ref(&which))),
            ("my-jobs", Put::Bool(true)),
            ("requested-attributes", Put::Keywords(ASKED)),
        ];
        if let Some(first) = first {
            about.push(("first-job-id", Put::Int(first.max(1))));
        }
        let a = self.ask(ipp::GET_JOBS, &about, None)?;
        Ok(a.groups.iter().filter_map(job).collect())
    }

    fn cancel(&self, id: i32) -> io::Result<()> {
        self.ask(ipp::CANCEL_JOB, &[("job-id", Put::Int(id))], None).map(|_| ())
    }

    /// Have CUPS tell the system bus of changes: by renewing the
    /// subscription there is, or with a new one.
    fn subscribe(&self) -> io::Result<()> {
        const ID: &str = "notify-subscription-id";
        let lease = || ("notify-lease-duration", Put::Int(LEASE));
        let mine =
            self.ask(ipp::GET_SUBSCRIPTIONS, &[("my-subscriptions", Put::Bool(true))], None)?;
        let mut ids = mine
            .groups
            .iter()
            .filter(|g| g.text("notify-user-data") == MARK)
            .filter_map(|g| g.int(ID));
        if let Some(id) = ids.next() {
            for extra in ids {
                let _ = self.ask(ipp::CANCEL_SUBSCRIPTION, &[(ID, Put::Int(extra))], None);
            }
            let renewed = self.ask(
                ipp::RENEW_SUBSCRIPTION,
                &[(ID, Put::Int(id))],
                Some((ipp::SUBSCRIPTION, &[lease()])),
            );
            if renewed.is_ok_and(|a| a.ok()) {
                return Ok(());
            }
        }
        const EVENTS: &[&str] = &[
            "job-created",
            "job-completed",
            "job-state-changed",
            "job-stopped",
            "printer-state-changed",
        ];
        let wants = [
            ("notify-recipient-uri", Put::Uri("dbus://")),
            ("notify-events", Put::Keywords(EVENTS)),
            ("notify-user-data", Put::Bytes(MARK)),
            lease(),
        ];
        let a = self.ask(ipp::CREATE_SUBSCRIPTIONS, &[], Some((ipp::SUBSCRIPTION, &wants)))?;
        // It can answer well and still have made none.
        match a.groups.iter().any(|g| g.int(ID).is_some()) {
            true => Ok(()),
            false => Err(io::Error::other("CUPS made no subscription")),
        }
    }
}

/// The name of the user this runs as.
fn user() -> String {
    let uid = std::fs::metadata("/proc/self").map(|m| m.uid().to_string()).unwrap_or_default();
    let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    passwd
        .lines()
        .find_map(|l| {
            let mut f = l.split(':');
            let name = f.next()?;
            (f.nth(1)? == uid).then(|| name.to_string())
        })
        .or_else(|| std::env::var("USER").ok())
        .unwrap_or_default()
}

/// Notifications, sent to whatever shows them.
#[derive(Default)]
struct Notes {
    bus: Option<Bus>,
    /// The ones about a printer's trouble, to take back.
    up: HashMap<String, u32>,
}

impl Notes {
    fn call(&mut self, member: &str, signature: &str, body: &[u8]) -> io::Result<dbus::Message> {
        const NAME: &str = "org.freedesktop.Notifications";
        // Once more when the connection had gone.
        for again in [true, false] {
            if self.bus.is_none() {
                let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").unwrap_or_else(|_| {
                    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
                    format!("unix:path={dir}/bus")
                });
                self.bus = Some(Bus::connect(&address)?);
            }
            let Some(bus) = self.bus.as_mut() else { break };
            let path = "/org/freedesktop/Notifications";
            let to = Target { path, interface: NAME, member };
            match bus.call_with(NAME, &to, signature, body).and_then(|n| bus.answer_to(n)) {
                Ok(m) => return Ok(m),
                // An answer that says no is an answer.
                Err(e) if !again || e.kind() == io::ErrorKind::Other => return Err(e),
                Err(_) => self.bus = None,
            }
        }
        Err(io::Error::other("no session bus"))
    }

    fn show(&mut self, icon: &str, summary: &str, body: &str) -> Option<u32> {
        let mut b = Vec::new();
        put_text(&mut b, "Printing");
        put_number(&mut b, 0);
        for text in [icon, summary, &escaped(body)] {
            put_text(&mut b, text);
        }
        // No buttons, and no hints: their empty list is followed by the
        // place its first would start at.
        put_number(&mut b, 0);
        put_number(&mut b, 0);
        b.resize(b.len().next_multiple_of(8), 0);
        put_number(&mut b, -1i32 as u32);
        self.call("Notify", "susssasa{sv}i", &b).ok().map(|m| m.number)
    }

    fn close(&mut self, id: u32) {
        let mut b = Vec::new();
        put_number(&mut b, id);
        let _ = self.call("CloseNotification", "u", &b);
    }

    fn say(&mut self, what: Say, done: bool) {
        match what {
            Say::Trouble { printer, what, job } => {
                let was = self.up.remove(&printer);
                let body = format!("{printer} has \u{201c}{job}\u{201d} to print.");
                if let Some(id) = self.show("printer-error", what, &body) {
                    self.up.insert(printer, id);
                }
                if let Some(id) = was {
                    self.close(id);
                }
            }
            Say::Over { printer } => {
                if let Some(id) = self.up.remove(&printer) {
                    self.close(id);
                }
            }
            Say::Failed { printer, job } => {
                let body = format!("{printer} could not print \u{201c}{job}\u{201d}.");
                self.show("printer-error", "Not printed", &body);
            }
            Say::Done { printer, job } if done => {
                self.show("printer", "Printed", &format!("\u{201c}{job}\u{201d}, on {printer}."));
            }
            Say::Done { .. } => {}
        }
    }

    /// Take back what is only true while this watches.
    fn end(&mut self) {
        for (_, id) in std::mem::take(&mut self.up) {
            self.close(id);
        }
    }
}

/// A notification's text is markup, and a document's name is not.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// What the bar says on standard input: `cancel <id>`.
fn listen_to_bar(tx: Sender<Wake>) {
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            let id = line.trim().strip_prefix("cancel ").and_then(|n| n.trim().parse().ok());
            if let Some(id) = id {
                let _ = tx.send(Wake::Cancel(id));
            }
        }
        let _ = tx.send(Wake::End);
    });
}

/// What CUPS says on the system bus. The answer is whether it can be heard.
fn listen_to_cups(tx: Sender<Wake>) -> bool {
    let connect = || -> io::Result<Bus> {
        let mut bus = Bus::connect(&system_bus())?;
        bus.listen("type='signal',interface='org.cups.cupsd.Notifier'")?;
        bus.wait_forever()?;
        Ok(bus)
    };
    let Ok(mut bus) = connect() else { return false };
    std::thread::spawn(move || {
        loop {
            let changed = match bus.read() {
                Ok(m) => m.kind != SIGNAL || tx.send(Wake::Changed).is_ok(),
                // A message that does not read is as good as any other:
                // something changed.
                Err(e) if e.kind() == io::ErrorKind::InvalidData => tx.send(Wake::Changed).is_ok(),
                // A bus that has gone: looked for again, polling meanwhile.
                Err(_) => {
                    let _ = tx.send(Wake::Deaf);
                    return;
                }
            };
            if !changed {
                return;
            }
        }
    });
    true
}

/// Follow the jobs until the bar goes. `done` notifies of each one printed.
pub fn run(done: bool) {
    let socket = std::env::var("CUPS_SERVER")
        .ok()
        .filter(|s| s.starts_with('/'))
        .map_or_else(|| PathBuf::from(SOCKET), PathBuf::from);
    let cups = Cups { socket, user: user() };
    let (tx, rx) = mpsc::channel();
    listen_to_bar(tx.clone());

    let mut notes = Notes::default();
    let mut board: Option<Board> = None;
    let mut heard: Option<bool> = None;
    let mut renew: Option<Instant> = None;
    let mut last = String::new();
    loop {
        let there = cups.socket.exists();
        if there {
            let hears = *heard.get_or_insert_with(|| listen_to_cups(tx.clone()));
            if hears && renew.is_none_or(|at| Instant::now() >= at) {
                renew = cups.subscribe().ok().map(|()| Instant::now() + RENEW);
            }
        }
        // Not told of changes, it looks for them, but only while CUPS runs:
        // asking would start one that has gone to rest.
        let told = renew.is_some();
        if there && (told || board.is_none() || cups_runs()) {
            // Jobs from before this started are followed if they are still
            // going, and otherwise are nothing new.
            let read = match &board {
                Some(b) => cups.jobs("all", Some(b.first())),
                None => cups.jobs("all", None).map(|all| {
                    let newest = all.iter().map(|j| j.id).max().unwrap_or(0);
                    board = Some(Board { newest, ..Board::default() });
                    all.into_iter().filter(|j| !j.state.over()).collect()
                }),
            };
            if let (Ok(found), Some(b)) = (read, &mut board) {
                for s in b.take(Instant::now(), found) {
                    notes.say(s, done);
                }
                let now = b.json();
                if now != last {
                    println!("{now}");
                    if io::stdout().flush().is_err() {
                        break;
                    }
                    last = now;
                }
            }
        }
        let busy = board.as_ref().is_some_and(Board::busy);
        let wait = match (there, busy, renew) {
            (false, ..) => ABSENT,
            (_, true, _) => BUSY,
            (_, _, Some(at)) if board.is_some() => {
                at.saturating_duration_since(Instant::now()).max(BUSY)
            }
            _ => BLIND,
        };
        match rx.recv_timeout(wait) {
            Ok(Wake::End) | Err(RecvTimeoutError::Disconnected) => break,
            // Looked for from now on, at the slow pace: listening again at
            // once could spin on a bus that drops each time.
            Ok(Wake::Deaf) => {
                heard = Some(false);
                renew = None;
            }
            Ok(Wake::Cancel(id)) => {
                if let Err(e) = cups.cancel(id) {
                    eprintln!("job {id} could not be canceled: {e}");
                }
            }
            Ok(Wake::Changed) => {
                // They come in bursts; one look answers them all.
                std::thread::sleep(Duration::from_millis(100));
                let mut rest = Vec::new();
                while let Ok(w) = rx.try_recv() {
                    if !matches!(w, Wake::Changed) {
                        rest.push(w);
                    }
                }
                for w in rest {
                    let _ = tx.send(w);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    notes.end();
}

fn cups_runs() -> bool {
    !custard_core::procs::named("cupsd").is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(id: i32, state: State, trouble: Option<&'static str>) -> Job {
        Job {
            id,
            name: format!("Doc {id}"),
            printer: "Brother".into(),
            state,
            trouble,
            pages: 0,
            of: 0,
        }
    }
    fn said(say: &[Say]) -> Vec<&'static str> {
        say.iter()
            .map(|s| match s {
                Say::Trouble { .. } => "trouble",
                Say::Over { .. } => "over",
                Say::Failed { .. } => "failed",
                Say::Done { .. } => "done",
            })
            .collect()
    }

    #[test]
    fn only_what_stops_a_printer_is_trouble() {
        let of = |r: &[&str]| trouble(r.iter().copied());
        assert_eq!(of(&["none"]), None);
        assert_eq!(of(&["media-low-warning", "toner-low-report", "media-empty-warning"]), None);
        assert_eq!(of(&["media-empty-error"]), Some("Out of paper"));
        assert_eq!(of(&["media-empty"]), Some("Out of paper"));
        assert_eq!(of(&["offline-report"]), Some("The printer is offline"));
        assert_eq!(of(&["paused", "media-jam-error"]), Some("Paper jam"), "the cause first");
        assert_eq!(of(&["fuser-over-temp-error"]), Some("The printer needs a look"));
        assert_eq!(of(&["cups-ipp-conformance-failure-report", "com.x.tonerlow"]), None);
    }

    #[test]
    fn printers_are_named_as_people_write_them() {
        let of = printer_name;
        assert_eq!(of("ipp://localhost/printers/Brother_HL_L2460DW"), "Brother HL L2460DW");
        assert_eq!(of("ipp://h/printers/Caf%C3%A9%2"), "Café%2");
        assert_eq!(of(""), "");
    }

    #[test]
    fn pages_are_told_only_when_they_are_counted() {
        let mut j = one(1, State::Printing, None);
        assert_eq!(j.status(), "Printing");
        j.pages = 1;
        assert_eq!(j.status(), "Printing, 1 page so far");
        j.of = 5;
        assert_eq!(j.status(), "Printing, 1 of 5 pages");
        (j.pages, j.of) = (6, 5);
        assert_eq!(j.status(), "Printing, 6 pages so far", "copies can pass it");
        j.trouble = Some("Paper jam");
        assert_eq!(j.status(), "Paper jam");
    }

    #[test]
    fn a_job_is_followed_to_its_end() {
        use State::*;
        let t = Instant::now();
        let mut b = Board { newest: 41, ..Board::default() };
        assert_eq!((b.busy(), b.first()), (false, 42));
        assert!(b.take(t, vec![one(42, Printing, None), one(43, Waiting, None)]).is_empty());
        assert_eq!((b.busy(), b.first()), (true, 42));
        let say = b.take(t, vec![one(42, Done, None), one(43, Printing, None)]);
        assert_eq!(said(&say), ["done"]);
        assert_eq!(b.first(), 43);
        // Canceled by the user, who knows.
        assert!(b.take(t, vec![one(43, Canceled, None)]).is_empty());
        assert_eq!((b.busy(), b.first()), (false, 44));
        // Too quick to be seen going, and it failed.
        assert_eq!(said(&b.take(t, vec![one(44, Failed, None)])), ["failed"]);
        assert!(b.take(t, vec![]).is_empty(), "said once");
        // One that CUPS forgets is over.
        b.take(t, vec![one(45, Printing, None)]);
        assert_eq!(said(&b.take(t, vec![])), ["done"]);
        assert!(!b.busy());
    }

    #[test]
    fn trouble_is_told_once_when_it_lasts_and_taken_back() {
        use State::*;
        let t = Instant::now();
        let after = |s: u64| t + Duration::from_secs(s);
        let mut b = Board::default();
        let paper = Some("Out of paper");
        let empty = || vec![one(1, Printing, paper), one(2, Waiting, paper)];
        assert!(b.take(t, empty()).is_empty(), "it may pass");
        assert_eq!(said(&b.take(after(6), empty())), ["trouble"], "once for the printer");
        assert!(b.take(after(8), empty()).is_empty());
        let fine = vec![one(1, Printing, None), one(2, Canceled, None)];
        assert_eq!(said(&b.take(after(9), fine)), ["over"]);
        // One that only takes its time gets longer.
        let slow = || vec![one(1, Printing, Some(REACHING))];
        assert!(b.take(after(10), slow()).is_empty());
        assert!(b.take(after(30), slow()).is_empty());
        assert_eq!(said(&b.take(after(41), slow())), ["trouble"]);
        // Canceled while it was stuck: the notification goes with it.
        assert_eq!(said(&b.take(after(42), vec![one(1, Canceled, None)])), ["over"]);
    }

    #[test]
    fn a_documents_name_is_not_markup() {
        assert_eq!(escaped("<b>R&D</b>"), "&lt;b&gt;R&amp;D&lt;/b&gt;");
    }
}
