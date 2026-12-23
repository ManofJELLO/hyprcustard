//! Keeping what was copied: `--keep-clipboard`.
//!
//! On Wayland what is copied stays in the app it was copied from, and goes
//! when that app closes. This reads each copy once, as cliphist's own
//! `wl-paste --watch cliphist store` does: its text, and its picture if it has
//! one. It hands both to `cliphist store`, when cliphist is installed, and
//! keeps the last copy. When the clipboard goes empty it offers the kept copy
//! as the clipboard. Nothing more is asked of the app than cliphist's watcher
//! asks, and a copy is never taken over while its app is still there:
//! wl-clip-persist takes every copy over at once, in every form, and a slow
//! app is held up while it does.
//!
//! Only text and pictures come back, which is what cliphist keeps too; the
//! app's other forms, such as a web page's HTML, go with the app. A copy a
//! password manager marks as secret is neither read nor kept, so when the
//! password manager clears it, it stays cleared.
//!
//! When cliphist's own watchers run, they store each copy and this only
//! keeps it.
//!
//! It is a client of the data-control protocol only, and sits idle between
//! copies. It ends when Wayland goes.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use custard_core::colors::follow;
use custard_core::{paths, procs};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{event_created_child, Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1 as device, zwlr_data_control_manager_v1 as manager,
    zwlr_data_control_offer_v1 as offer, zwlr_data_control_source_v1 as source,
};

/// The form this program's own copy carries, to know it by.
const OURS: &str = "application/x-hyprcustard-kept";
/// What a password manager marks a copy with.
const SECRET: &str = "x-kde-passwordManagerHint";
/// A copy bigger than this is neither kept nor stored.
const MOST: usize = 64 << 20;
/// How long an app may take to hand a copy over.
const READ_TIMEOUT: Duration = Duration::from_secs(5);
/// How long an empty clipboard waits for a copy still being read.
const SETTLE: Duration = Duration::from_millis(500);
/// How long the clipboard stays empty before the last copy is put back. An
/// app that clears it and copies again at once (X11 apps do, through
/// XWayland) is not covered: Wayland has no way to put a copy on the
/// clipboard only if it is still empty, so a copy made in the instant ours
/// goes up is lost, and this makes that instant rare.
const EMPTY_FOR: Duration = Duration::from_millis(150);
/// The names text goes by, best first.
const TEXT: &[&str] = &["text/plain;charset=utf-8", "text/plain", "UTF8_STRING", "STRING", "TEXT"];
/// Picture forms, best first; any other `image/` after these.
const PICTURES: &[&str] = &["image/png", "image/jpeg", "image/webp", "image/gif", "image/bmp"];

/// One form of a copy.
#[derive(Debug, Clone)]
struct Part {
    mime: String,
    bytes: Arc<Vec<u8>>,
}

/// The last copy read, by the number of the clipboard it came from.
#[derive(Default)]
struct Kept {
    /// The number of the clipboard last seen, and whether reading it is done.
    latest: u64,
    done: u64,
    parts: Vec<Part>,
}

/// A clipboard to read: its number, and the forms to read, each with the
/// pipe the app writes it into.
struct Job {
    number: u64,
    forms: Vec<(String, std::fs::File)>,
}

struct State {
    manager: Option<manager::ZwlrDataControlManagerV1>,
    seat: Option<wl_seat::WlSeat>,
    device: Option<device::ZwlrDataControlDeviceV1>,
    /// Ours, while it is the clipboard.
    ours: Option<source::ZwlrDataControlSourceV1>,
    /// Whether the clipboard showing is ours.
    showing_ours: bool,
    number: u64,
    /// The clipboard went empty after this one: to put it back.
    pending: Option<u64>,
    /// The copy just put back, until the compositor says it is showing.
    restoring: Option<u64>,
    /// The pending copy is one ours covered: with nothing of it to put
    /// back, ours is taken away.
    covering: bool,
    kept: Arc<(Mutex<Kept>, Condvar)>,
    jobs: Sender<Job>,
}

/// Run until Wayland goes.
pub fn run() {
    let me = std::process::id();
    let others = procs::named(follow::PROGRAM).into_iter().filter(|p| *p != me).any(|p| {
        std::fs::read(format!("/proc/{p}/cmdline"))
            .is_ok_and(|c| c.split(|b| *b == 0).nth(1) == Some(follow::KEEP_CLIPBOARD.as_bytes()))
    });
    if others {
        eprintln!("the clipboard is already being kept");
        return;
    }
    let conn = match Connection::connect_to_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("no Wayland session: {e}");
            std::process::exit(1);
        }
    };
    let mut queue = conn.new_event_queue();
    let qh = queue.handle();
    conn.display().get_registry(&qh, ());
    let kept = Arc::new((Mutex::new(Kept::default()), Condvar::new()));
    let (jobs, inbox) = mpsc::channel();
    let store = paths::which("cliphist").is_some();
    {
        let kept = kept.clone();
        std::thread::spawn(move || reader(inbox, kept, store));
    }
    let mut state = State {
        manager: None,
        seat: None,
        device: None,
        ours: None,
        showing_ours: false,
        number: 0,
        pending: None,
        restoring: None,
        covering: false,
        kept,
        jobs,
    };
    if queue.roundtrip(&mut state).is_err() {
        std::process::exit(1);
    }
    let (Some(m), Some(seat)) = (state.manager.clone(), state.seat.clone()) else {
        eprintln!("this compositor does not let a program follow the clipboard");
        std::process::exit(1);
    };
    state.device = Some(m.get_data_device(&seat, &qh, ()));
    while queue.blocking_dispatch(&mut state).is_ok() {
        let Some(number) = state.pending else { continue };
        if wait(&conn, &mut queue, &mut state, EMPTY_FOR).is_err() {
            break;
        }
        if state.pending != Some(number) {
            continue;
        }
        let parts = state.read(number);
        // A copy made while that was read wins: ask what came meanwhile.
        if queue.roundtrip(&mut state).is_err() {
            break;
        }
        let covering = std::mem::take(&mut state.covering);
        if state.pending.take() == Some(number) && state.number == number {
            if parts.is_empty() && covering {
                if let Some(d) = &state.device {
                    d.set_selection(None);
                }
            } else {
                state.restore(parts, number, &qh);
            }
            let _ = conn.flush();
        }
    }
}

/// Handle what Wayland says for `how_long`.
fn wait(
    conn: &Connection,
    queue: &mut wayland_client::EventQueue<State>,
    state: &mut State,
    how_long: Duration,
) -> Result<(), ()> {
    let until = std::time::Instant::now() + how_long;
    loop {
        queue.dispatch_pending(state).map_err(|_| ())?;
        conn.flush().map_err(|_| ())?;
        let left = until.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        let Some(guard) = queue.prepare_read() else { continue };
        let fd = guard.connection_fd();
        let mut fds = [rustix::event::PollFd::new(&fd, rustix::event::PollFlags::IN)];
        let timeout = rustix::event::Timespec::try_from(left).ok();
        let ready = rustix::event::poll(&mut fds, timeout.as_ref()).unwrap_or(0);
        if ready > 0 {
            match guard.read() {
                Ok(_) => {}
                Err(wayland_client::backend::WaylandError::Io(e))
                    if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => return Err(()),
            }
        }
    }
}

/// Which forms of a copy to read: its text and its picture, the best of
/// each it has.
fn forms(types: &[String]) -> Vec<String> {
    let best = |names: &[&str], any: &str| {
        names
            .iter()
            .find(|n| types.iter().any(|t| t == *n))
            .map(|n| n.to_string())
            .or_else(|| types.iter().find(|t| t.starts_with(any)).cloned())
    };
    best(TEXT, "text/").into_iter().chain(best(PICTURES, "image/")).collect()
}

/// Read each clipboard's forms in turn, keep the latest, and store it.
fn reader(inbox: Receiver<Job>, kept: Arc<(Mutex<Kept>, Condvar)>, store: bool) {
    for job in inbox {
        let mut parts = Vec::new();
        for (mime, pipe) in job.forms {
            if let Some(bytes) = read_all(pipe) {
                if !bytes.is_empty() {
                    parts.push(Part { mime, bytes: Arc::new(bytes) });
                }
            }
        }
        {
            let (lock, ready) = &*kept;
            let mut k = lock.lock().unwrap_or_else(|e| e.into_inner());
            if k.latest == job.number {
                k.parts = parts.clone();
            }
            k.done = k.done.max(job.number);
            ready.notify_all();
        }
        if store && !cliphist_watching() {
            for p in &parts {
                cliphist_store(&p.bytes);
            }
        }
    }
}

/// All an app writes, unless it takes too long or is too much.
fn read_all(mut pipe: std::fs::File) -> Option<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let read = (&mut pipe).take(MOST as u64 + 1).read_to_end(&mut out);
        let _ = tx.send(read.ok().filter(|_| out.len() <= MOST).map(|_| out));
    });
    rx.recv_timeout(READ_TIMEOUT).ok().flatten()
}

/// Whether cliphist's own watchers run, `wl-paste --watch cliphist store`:
/// then they store each copy, and this does not store it twice.
fn cliphist_watching() -> bool {
    procs::named("wl-paste").into_iter().any(|pid| {
        std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|c| {
            let args: Vec<&[u8]> = c.split(|b| *b == 0).collect();
            args.windows(2)
                .any(|w| (w[0] == b"--watch" || w[0] == b"-w") && w[1].ends_with(b"cliphist"))
        })
    })
}

fn cliphist_store(bytes: &[u8]) {
    let child = Command::new("cliphist")
        .arg("store")
        .env("CLIPBOARD_STATE", "data")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(mut child) = child {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(bytes);
        }
        let _ = child.wait();
    }
}

impl State {
    /// A new clipboard that is not ours: read it, unless it is secret.
    fn seen(&mut self, offer: offer::ZwlrDataControlOfferV1, types: &[String]) {
        self.pending = None;
        self.number += 1;
        let number = self.number;
        let wanted = if types.iter().any(|t| t == SECRET) { Vec::new() } else { forms(types) };
        let mut job = Job { number, forms: Vec::new() };
        for mime in wanted {
            let Ok((reader, writer)) = rustix::pipe::pipe() else { continue };
            offer.receive(mime.clone(), writer.as_fd());
            job.forms.push((mime, std::fs::File::from(reader)));
        }
        offer.destroy();
        {
            let (lock, ready) = &*self.kept;
            let mut k = lock.lock().unwrap_or_else(|e| e.into_inner());
            k.latest = number;
            // A secret copy, or one with nothing to keep, leaves nothing to
            // bring back.
            k.parts.clear();
            if job.forms.is_empty() {
                k.done = k.done.max(number);
                ready.notify_all();
            }
        }
        if !job.forms.is_empty() {
            let _ = self.jobs.send(job);
        }
    }

    /// The copy numbered `number`, once it has been read: nothing if it is
    /// not read in time, or another came since.
    fn read(&self, number: u64) -> Vec<Part> {
        let (lock, ready) = &*self.kept;
        let k = lock.lock().unwrap_or_else(|e| e.into_inner());
        let (k, _) = ready
            .wait_timeout_while(k, SETTLE, |k| k.done < number)
            .unwrap_or_else(|e| e.into_inner());
        if k.done < number || k.latest != number {
            return Vec::new();
        }
        k.parts.clone()
    }

    /// Offer the kept copy as the clipboard.
    fn restore(&mut self, parts: Vec<Part>, number: u64, qh: &QueueHandle<Self>) {
        if parts.is_empty() {
            return;
        }
        self.restoring = Some(number);
        let (Some(m), Some(d)) = (&self.manager, &self.device) else { return };
        let mut served: HashMap<String, Part> = HashMap::new();
        for p in &parts {
            served.insert(p.mime.clone(), p.clone());
            // Plain text under every name plain text goes by. Not another
            // text, such as HTML: as plain text it would paste as markup.
            if TEXT.contains(&p.mime.as_str()) {
                for name in TEXT {
                    served.entry(name.to_string()).or_insert_with(|| p.clone());
                }
            }
        }
        let src = m.create_data_source(qh, Mutex::new(served.clone()));
        src.offer(OURS.into());
        for mime in served.keys() {
            src.offer(mime.clone());
        }
        d.set_selection(Some(&src));
        self.ours = Some(src);
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        s: &mut Self,
        r: &wl_registry::WlRegistry,
        e: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { name, interface, version } = e {
            match interface.as_str() {
                "zwlr_data_control_manager_v1" if s.manager.is_none() => {
                    s.manager = Some(r.bind(name, version.min(2), qh, ()));
                }
                "wl_seat" if s.seat.is_none() => s.seat = Some(r.bind(name, 1, qh, ())),
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        _: &mut Self,
        _: &wl_seat::WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<manager::ZwlrDataControlManagerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &manager::ZwlrDataControlManagerV1,
        _: manager::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<device::ZwlrDataControlDeviceV1, ()> for State {
    fn event(
        s: &mut Self,
        _: &device::ZwlrDataControlDeviceV1,
        e: device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match e {
            device::Event::Selection { id: Some(offer) } => {
                let types = offer
                    .data::<Mutex<Vec<String>>>()
                    .map(|t| t.lock().unwrap_or_else(|e| e.into_inner()).clone());
                let types = types.unwrap_or_default();
                if types.iter().any(|t| t == OURS) {
                    s.showing_ours = true;
                    offer.destroy();
                    // A copy came between the choice to put the last one
                    // back and ours showing, so ours covers it: that one
                    // goes back instead. The compositor tells of changes in
                    // the order it makes them, so this is never a guess.
                    if let Some(put_back) = s.restoring.take() {
                        if s.number > put_back {
                            s.pending = Some(s.number);
                            s.covering = true;
                        }
                    }
                } else {
                    s.showing_ours = false;
                    s.seen(offer, &types);
                }
            }
            device::Event::Selection { id: None } => {
                // The app closed, or it was cleared: put the last copy back,
                // in the loop. Ours going means it was cleared on purpose.
                if !std::mem::take(&mut s.showing_ours) {
                    s.pending = Some(s.number);
                }
            }
            device::Event::PrimarySelection { id: Some(offer) } => offer.destroy(),
            device::Event::Finished => std::process::exit(0),
            _ => {}
        }
    }

    event_created_child!(State, device::ZwlrDataControlDeviceV1, [
        device::EVT_DATA_OFFER_OPCODE => (offer::ZwlrDataControlOfferV1, Mutex::new(Vec::new())),
    ]);
}

impl Dispatch<offer::ZwlrDataControlOfferV1, Mutex<Vec<String>>> for State {
    fn event(
        _: &mut Self,
        _: &offer::ZwlrDataControlOfferV1,
        e: offer::Event,
        types: &Mutex<Vec<String>>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let offer::Event::Offer { mime_type } = e {
            types.lock().unwrap_or_else(|e| e.into_inner()).push(mime_type);
        }
    }
}

impl Dispatch<source::ZwlrDataControlSourceV1, Mutex<HashMap<String, Part>>> for State {
    fn event(
        s: &mut Self,
        src: &source::ZwlrDataControlSourceV1,
        e: source::Event,
        served: &Mutex<HashMap<String, Part>>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match e {
            source::Event::Send { mime_type, fd } => {
                let part =
                    served.lock().unwrap_or_else(|e| e.into_inner()).get(&mime_type).cloned();
                if let Some(part) = part {
                    // Away from the loop: a big picture to a slow reader.
                    std::thread::spawn(move || {
                        let _ = std::fs::File::from(fd).write_all(&part.bytes);
                    });
                }
            }
            source::Event::Cancelled => {
                src.destroy();
                if s.ours.as_ref() == Some(src) {
                    s.ours = None;
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn it_reads_the_best_text_and_the_best_picture() {
        assert_eq!(forms(&t(&["TEXT", "text/plain", "text/html"])), ["text/plain"]);
        assert_eq!(
            forms(&t(&["text/html", "image/jpeg", "image/png"])),
            ["text/html", "image/png"]
        );
        assert_eq!(forms(&t(&["image/tiff"])), ["image/tiff"]);
        assert!(forms(&t(&["application/x-app-only"])).is_empty());
    }
}
