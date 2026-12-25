//! `custard-watch --keep-clipboard`, end to end, against a nested Hyprland.
//!
//! Stand-in apps copy through the data-control protocol and then close; the
//! keeper must hand each copy to cliphist (a stand-in that writes what it is
//! given), put the last one back when its app closes, leave a secret copy and
//! an app's own form alone, and never cover a copy made as an app closes.
//! The nested Hyprland runs without XWayland and its clients without
//! `DISPLAY`, so nothing reaches the session.
//!
//! cargo test -p custard-watch --test keep_nested -- --ignored
//!
//! Only one clipboard keeper runs for a user, so with your own running this one
//! ends at once. Put this in front, to run the test where yours is not seen:
//! unshare --user --map-current-user --pid --fork --mount-proc

use std::collections::HashMap;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use custard_core::hyprctl;
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1 as device, zwlr_data_control_manager_v1 as manager,
    zwlr_data_control_offer_v1 as offer, zwlr_data_control_source_v1 as source,
};

struct Kill(Vec<Child>);
impl Drop for Kill {
    fn drop(&mut self) {
        for c in &mut self.0 {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn nested(config: &Path) -> (Child, String, String) {
    let mut child = Command::new("Hyprland")
        .arg("-c")
        .arg(config)
        .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
        .env_remove("NOTIFY_SOCKET")
        .env_remove("HYPRLAND_CMD")
        .env_remove("DISPLAY")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start a nested Hyprland");
    let pid = child.id() as i64;
    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        let found = hyprctl::instances().unwrap_or_default().into_iter().find(|i| i.pid == pid);
        if let Some(i) = found {
            return (child, i.instance, i.wl_socket);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!("the nested Hyprland did not come up");
}

// ---------------------------------------------------------------------------
// A stand-in app: puts a copy on the clipboard, serves it, and closes.
// ---------------------------------------------------------------------------

#[derive(Default)]
struct App {
    manager: Option<manager::ZwlrDataControlManagerV1>,
    seat: Option<wl_seat::WlSeat>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for App {
    fn event(
        s: &mut Self,
        r: &wl_registry::WlRegistry,
        e: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { name, interface, .. } = e {
            match interface.as_str() {
                "zwlr_data_control_manager_v1" => s.manager = Some(r.bind(name, 1, qh, ())),
                "wl_seat" if s.seat.is_none() => s.seat = Some(r.bind(name, 1, qh, ())),
                _ => {}
            }
        }
    }
}

macro_rules! nothing {
    ($($t:ty),*) => {$(
        impl Dispatch<$t, ()> for App {
            fn event(_: &mut Self, _: &$t, _: <$t as wayland_client::Proxy>::Event, _: &(),
                     _: &Connection, _: &QueueHandle<Self>) {}
        }
    )*};
}
nothing!(wl_seat::WlSeat, manager::ZwlrDataControlManagerV1, offer::ZwlrDataControlOfferV1);

impl Dispatch<device::ZwlrDataControlDeviceV1, ()> for App {
    fn event(
        _: &mut Self,
        _: &device::ZwlrDataControlDeviceV1,
        _: device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
    wayland_client::event_created_child!(App, device::ZwlrDataControlDeviceV1, [
        device::EVT_DATA_OFFER_OPCODE => (offer::ZwlrDataControlOfferV1, ()),
    ]);
}

impl Dispatch<source::ZwlrDataControlSourceV1, HashMap<String, Vec<u8>>> for App {
    fn event(
        _: &mut Self,
        _: &source::ZwlrDataControlSourceV1,
        e: source::Event,
        forms: &HashMap<String, Vec<u8>>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let source::Event::Send { mime_type, fd } = e {
            if let Some(bytes) = forms.get(&mime_type) {
                let _ = std::fs::File::from(fd).write_all(bytes);
            }
        }
    }
}

/// An app with something copied; dropping it closes the app.
struct Copied {
    close: Option<mpsc::Sender<()>>,
    done: Option<std::thread::JoinHandle<()>>,
}

impl Copied {
    fn new(display: &str, forms: &[(&str, &[u8])]) -> Copied {
        let forms: HashMap<String, Vec<u8>> =
            forms.iter().map(|(m, b)| (m.to_string(), b.to_vec())).collect();
        let display = display.to_string();
        let (close, closed) = mpsc::channel::<()>();
        let (up, is_up) = mpsc::channel();
        let done = std::thread::spawn(move || {
            std::env::set_var("WAYLAND_DISPLAY", &display);
            let conn = Connection::connect_to_env().unwrap();
            let mut q = conn.new_event_queue();
            let qh = q.handle();
            conn.display().get_registry(&qh, ());
            let mut app = App::default();
            q.roundtrip(&mut app).unwrap();
            let m = app.manager.clone().unwrap();
            let d = m.get_data_device(app.seat.as_ref().unwrap(), &qh, ());
            let names: Vec<String> = forms.keys().cloned().collect();
            let src = m.create_data_source(&qh, forms);
            for n in names {
                src.offer(n);
            }
            d.set_selection(Some(&src));
            q.roundtrip(&mut app).unwrap();
            up.send(()).unwrap();
            // Serve until told to close, then go: the connection with it.
            loop {
                if closed.try_recv().is_ok() {
                    break;
                }
                let _ = conn.flush();
                if let Some(guard) = conn.prepare_read() {
                    let _ = guard.read();
                }
                let _ = q.dispatch_pending(&mut app);
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        is_up.recv_timeout(Duration::from_secs(5)).expect("the app copied");
        Copied { close: Some(close), done: Some(done) }
    }

    fn close(mut self) {
        self.shut();
    }

    fn shut(&mut self) {
        if let Some(c) = self.close.take() {
            let _ = c.send(());
        }
        if let Some(d) = self.done.take() {
            let _ = d.join();
        }
    }
}

impl Drop for Copied {
    fn drop(&mut self) {
        self.shut();
    }
}

// ---------------------------------------------------------------------------

fn paste(display: &str, mime: &str) -> Option<Vec<u8>> {
    let out = Command::new("wl-paste")
        .args(["--no-newline", "--type", mime])
        .env("WAYLAND_DISPLAY", display)
        .env_remove("DISPLAY")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then_some(out.stdout)
}

fn types(display: &str) -> Vec<String> {
    let out = Command::new("wl-paste")
        .arg("--list-types")
        .env("WAYLAND_DISPLAY", display)
        .env_remove("DISPLAY")
        .stderr(Stdio::null())
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect()
}

fn wait_for(what: &str, secs: u64, mut ok: impl FnMut() -> bool) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(secs) {
        if ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out waiting for {what}");
}

#[test]
#[ignore = "starts a nested Hyprland"]
fn a_copy_outlives_its_app_and_a_secret_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let at = |n: &str| dir.path().join(n);
    let config = at("nested.lua");
    std::fs::write(
        &config,
        "hl.monitor({ output = \"WAYLAND-1\", disabled = true })\n\
         hl.config({ xwayland = { enabled = false } })\n",
    )
    .unwrap();
    std::fs::create_dir(at("bin")).unwrap();
    std::fs::create_dir(at("stored")).unwrap();
    let cliphist = at("bin").join("cliphist");
    std::fs::write(
        &cliphist,
        format!(
            "#!/bin/sh\n[ \"$1\" = store ] || exit 0\n\
             n=$(ls {d} | wc -l); cat > {d}/$n-$CLIPBOARD_STATE\n",
            d = at("stored").display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&cliphist, std::fs::Permissions::from_mode(0o755)).unwrap();
    let stored = || -> Vec<Vec<u8>> {
        let mut names: Vec<PathBuf> =
            std::fs::read_dir(at("stored")).unwrap().map(|e| e.unwrap().path()).collect();
        names.sort_by_key(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .split('-')
                .next()
                .unwrap()
                .parse::<u32>()
                .unwrap()
        });
        names.iter().map(|p| std::fs::read(p).unwrap()).collect()
    };

    let (hypr, _sig, socket) = nested(&config);
    let mut guard = Kill(vec![hypr]);
    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap();
    let display = format!("{runtime}/{socket}");
    let path = std::env::var("PATH").unwrap_or_default();
    let keeper = Command::new(env!("CARGO_BIN_EXE_custard-watch"))
        .arg("--keep-clipboard")
        .env("WAYLAND_DISPLAY", &display)
        .env("PATH", format!("{}:{path}", at("bin").display()))
        .env_remove("DISPLAY")
        .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    guard.0.push(keeper);
    std::thread::sleep(Duration::from_millis(400));

    // Text: handed to cliphist once, and back when its app closes.
    let text: &[u8] = b"hello from an app";
    let app = Copied::new(
        &display,
        &[("text/plain;charset=utf-8", text), ("text/plain", text), ("TEXT", text)],
    );
    wait_for("cliphist to be given it", 5, || stored().len() == 1);
    assert_eq!(stored()[0], text);
    assert!(
        std::fs::read_dir(at("stored")).unwrap().all(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with("-data")),
        "stored as cliphist's watcher would"
    );
    app.close();
    wait_for("the copy to come back", 5, || paste(&display, "text/plain").as_deref() == Some(text));
    assert_eq!(paste(&display, "UTF8_STRING").as_deref(), Some(text), "under every text name");
    assert!(types(&display).iter().any(|t| t == "application/x-hyprcustard-kept"));

    // A picture with its text: both handed over, both come back.
    let png: &[u8] = b"\x89PNG\r\n\x1a\nnot really a picture";
    let html: &[u8] = b"<img src=x>";
    let app = Copied::new(&display, &[("image/png", png), ("text/html", html)]);
    wait_for("both to be stored", 5, || stored().len() == 3);
    app.close();
    wait_for("the picture to come back", 5, || {
        paste(&display, "image/png").as_deref() == Some(png)
    });
    assert_eq!(paste(&display, "text/html").as_deref(), Some(html));

    // A secret is neither stored nor brought back when it is cleared.
    let before = stored().len();
    let app = Copied::new(
        &display,
        &[("text/plain", b"hunter2"), ("x-kde-passwordManagerHint", b"secret")],
    );
    std::thread::sleep(Duration::from_millis(400));
    app.close();
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(paste(&display, "text/plain"), None, "the secret stays gone");
    assert_eq!(stored().len(), before);

    // An app's own form goes with the app.
    let app = Copied::new(&display, &[("application/x-app-only", b"internal")]);
    std::thread::sleep(Duration::from_millis(300));
    app.close();
    std::thread::sleep(Duration::from_millis(600));
    assert!(types(&display).is_empty(), "{:?}", types(&display));

    // A copy made as an app closes wins, every time.
    for round in 0..10 {
        let old = format!("old {round}");
        let new = format!("new {round}");
        let a = Copied::new(&display, &[("text/plain", old.as_bytes())]);
        std::thread::sleep(Duration::from_millis(150));
        let b_display = display.clone();
        let b_text = new.clone();
        let opening = std::thread::spawn(move || {
            Copied::new(&b_display, &[("text/plain", b_text.as_bytes())])
        });
        a.close();
        let b = opening.join().unwrap();
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(paste(&display, "text/plain"), Some(new.into_bytes()), "round {round}");
        b.close();
        std::thread::sleep(Duration::from_millis(300));
    }

    // Cleared on purpose after it came back: it stays clear.
    wait_for("the last to come back", 5, || paste(&display, "text/plain").is_some());
    let cleared = Command::new("wl-copy")
        .arg("--clear")
        .env("WAYLAND_DISPLAY", &display)
        .env_remove("DISPLAY")
        .status()
        .unwrap();
    assert!(cleared.success());
    std::thread::sleep(Duration::from_millis(600));
    assert!(types(&display).is_empty(), "{:?}", types(&display));
}
