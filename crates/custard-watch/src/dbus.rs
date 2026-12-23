//! D-Bus, as much of it as the watcher's errands need: method calls with
//! simple bodies, their answers, and signals. They need strings, object
//! paths and numbers and nothing more, so it speaks that much of the
//! protocol itself rather than bringing in a library and a runtime.

use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::time::Duration;

/// How long to wait for an answer. iwd gives up on a network well before
/// this.
const PATIENCE: Duration = Duration::from_secs(90);
/// The most a message may be: the ones read here are a few hundred bytes.
const MAX_MESSAGE: usize = 1 << 20;

pub(crate) const CALL: u8 = 1;
pub(crate) const RETURN: u8 = 2;
pub(crate) const ERROR: u8 = 3;
pub(crate) const SIGNAL: u8 = 4;

/// The system bus's address.
pub(crate) fn system_bus() -> String {
    std::env::var("DBUS_SYSTEM_BUS_ADDRESS")
        .unwrap_or_else(|_| "unix:path=/run/dbus/system_bus_socket".into())
}

/// What a call is made on.
pub(crate) struct Target<'a> {
    pub(crate) path: &'a str,
    pub(crate) interface: &'a str,
    pub(crate) member: &'a str,
}

/// A message read off the bus.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Message {
    pub(crate) kind: u8,
    /// Whether the sender wants no answer.
    pub(crate) quiet: bool,
    pub(crate) serial: u32,
    pub(crate) reply_to: Option<u32>,
    pub(crate) interface: String,
    pub(crate) member: String,
    pub(crate) error: String,
    pub(crate) sender: String,
    /// The body's first value, when it is a string or an object path.
    pub(crate) text: String,
    /// The body's first value, when it is a number (a `u`).
    pub(crate) number: u32,
}

impl Message {
    /// What an error says, for the user.
    pub(crate) fn why(&self) -> String {
        let said = if self.text.trim().is_empty() { &self.error } else { &self.text };
        said.trim().to_string()
    }
}

pub(crate) struct Bus {
    pub(crate) stream: UnixStream,
    pub(crate) serial: u32,
}

impl Bus {
    /// The bus at `address`, signed in as this user.
    pub(crate) fn connect(address: &str) -> io::Result<Self> {
        let path = socket_path(address)
            .ok_or_else(|| io::Error::other(format!("{address} is not a socket here")))?;
        let mut stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(PATIENCE))?;
        stream.set_write_timeout(Some(PATIENCE))?;

        let uid = std::fs::metadata("/proc/self")?.uid().to_string();
        let hex: String = uid.bytes().map(|b| format!("{b:02x}")).collect();
        stream.write_all(format!("\0AUTH EXTERNAL {hex}\r\n").as_bytes())?;
        let mut line = Vec::new();
        while !line.ends_with(b"\r\n") {
            let mut byte = [0];
            stream.read_exact(&mut byte)?;
            line.push(byte[0]);
            if line.len() > 4096 {
                return Err(io::Error::other("it did not sign this user in"));
            }
        }
        if !line.starts_with(b"OK ") {
            return Err(io::Error::other("it did not sign this user in"));
        }
        stream.write_all(b"BEGIN\r\n")?;

        let mut bus = Self { stream, serial: 0 };
        let hello = Target {
            path: "/org/freedesktop/DBus",
            interface: "org.freedesktop.DBus",
            member: "Hello",
        };
        let hello = bus.call_at("org.freedesktop.DBus", &hello, "")?;
        bus.answer_to(hello)?;
        Ok(bus)
    }

    /// Call `name`, with one object path to give it or none. The call's
    /// serial, which its answer names.
    pub(crate) fn call_at(&mut self, name: &str, target: &Target, path: &str) -> io::Result<u32> {
        let mut fields = vec![
            (1, 'o', target.path),
            (2, 's', target.interface),
            (3, 's', target.member),
            (6, 's', name),
        ];
        if !path.is_empty() {
            fields.push((8, 'g', "o"));
        }
        self.send(CALL, None, &fields, path)
    }

    /// Answer the call `m`: with a string, with nothing when it is empty, or
    /// with a refusal.
    pub(crate) fn answer(&mut self, m: &Message, with: Option<&str>) -> io::Result<()> {
        if m.quiet {
            return Ok(());
        }
        let to = (6, 's', m.sender.as_str());
        match with {
            Some("") => self.send(RETURN, Some(m.serial), &[to], ""),
            Some(text) => self.send(RETURN, Some(m.serial), &[to, (8, 'g', "s")], text),
            None => {
                let error = (4, 's', "net.connman.iwd.Agent.Error.Canceled");
                self.send(ERROR, Some(m.serial), &[to, error], "")
            }
        }
        .map(|_| ())
    }

    pub(crate) fn send(
        &mut self,
        kind: u8,
        reply_to: Option<u32>,
        fields: &[(u8, char, &str)],
        body: &str,
    ) -> io::Result<u32> {
        self.send_bytes(kind, reply_to, fields, &text_body(body))
    }

    fn send_bytes(
        &mut self,
        kind: u8,
        reply_to: Option<u32>,
        fields: &[(u8, char, &str)],
        body: &[u8],
    ) -> io::Result<u32> {
        self.serial += 1;
        self.stream.write_all(&encode(kind, self.serial, reply_to, fields, body))?;
        Ok(self.serial)
    }

    /// Call `name` with a body made up of other types than one path.
    pub(crate) fn call_with(
        &mut self,
        name: &str,
        target: &Target,
        signature: &str,
        body: &[u8],
    ) -> io::Result<u32> {
        let fields = [
            (1, 'o', target.path),
            (2, 's', target.interface),
            (3, 's', target.member),
            (6, 's', name),
            (8, 'g', signature),
        ];
        self.send_bytes(CALL, None, &fields, body)
    }

    /// Ask the bus for the signals that match `rule`.
    pub(crate) fn listen(&mut self, rule: &str) -> io::Result<()> {
        let target = Target {
            path: "/org/freedesktop/DBus",
            interface: "org.freedesktop.DBus",
            member: "AddMatch",
        };
        let asked = self.call_with("org.freedesktop.DBus", &target, "s", &text_body(rule))?;
        self.answer_to(asked).map(|_| ())
    }

    /// The answer to the call `serial`; an error when it is one.
    pub(crate) fn answer_to(&mut self, serial: u32) -> io::Result<Message> {
        loop {
            let m = self.read()?;
            if m.reply_to == Some(serial) {
                return if m.kind == RETURN { Ok(m) } else { Err(io::Error::other(m.why())) };
            }
        }
    }

    /// Wait for messages for as long as it takes.
    pub(crate) fn wait_forever(&self) -> io::Result<()> {
        self.stream.set_read_timeout(None)
    }

    pub(crate) fn read(&mut self) -> io::Result<Message> {
        let mut head = [0u8; 16];
        self.stream.read_exact(&mut head)?;
        let big = head[0] == b'B';
        let (body, fields) = (number(&head[4..8], big), number(&head[12..16], big));
        let rest = (fields as usize).next_multiple_of(8).saturating_add(body as usize);
        if rest > MAX_MESSAGE {
            return Err(io::Error::other("it sent a message too long to read"));
        }
        let mut whole = head.to_vec();
        whole.resize(16 + rest, 0);
        self.stream.read_exact(&mut whole[16..])?;
        // Read whole but not understood: the next one still can be.
        decode(&whole).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "it sent a message that does not read")
        })
    }
}

/// The socket in a D-Bus address, which may list several.
fn socket_path(address: &str) -> Option<&str> {
    address.split(';').find_map(|one| {
        one.strip_prefix("unix:")?.split(',').find_map(|pair| pair.strip_prefix("path="))
    })
}

fn number(b: &[u8], big: bool) -> u32 {
    let b: [u8; 4] = b.try_into().unwrap_or_default();
    if big {
        u32::from_be_bytes(b)
    } else {
        u32::from_le_bytes(b)
    }
}

fn pad(out: &mut Vec<u8>, to: usize) {
    out.resize(out.len().next_multiple_of(to), 0);
}

pub(crate) fn put_number(out: &mut Vec<u8>, n: u32) {
    pad(out, 4);
    out.extend(n.to_le_bytes());
}

pub(crate) fn put_text(out: &mut Vec<u8>, text: &str) {
    pad(out, 4);
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text.as_bytes());
    out.push(0);
}

/// A body of one string or object path, or of nothing.
pub(crate) fn text_body(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    if !text.is_empty() {
        put_text(&mut out, text);
    }
    out
}

/// A message: its header fields, and its body. The signature among the
/// fields says what that is.
fn encode(
    kind: u8,
    serial: u32,
    reply_to: Option<u32>,
    fields: &[(u8, char, &str)],
    body: &[u8],
) -> Vec<u8> {
    let mut out = vec![b'l', kind, 0, 1];
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(serial.to_le_bytes());
    out.extend([0; 4]);
    for &(code, shape, text) in fields {
        pad(&mut out, 8);
        out.extend([code, 1, shape as u8, 0]);
        if shape == 'g' {
            out.push(text.len() as u8);
            out.extend(text.as_bytes());
            out.push(0);
        } else {
            put_text(&mut out, text);
        }
    }
    if let Some(n) = reply_to {
        pad(&mut out, 8);
        out.extend([5, 1, b'u', 0]);
        out.extend(n.to_le_bytes());
    }
    let length = (out.len() - 16) as u32;
    out[12..16].copy_from_slice(&length.to_le_bytes());
    pad(&mut out, 8);
    out.extend(body);
    out
}

/// Read a whole message. `None` when it does not hold together.
fn decode(whole: &[u8]) -> Option<Message> {
    let big = *whole.first()? == b'B';
    let text_at = |at: usize| -> Option<(String, usize)> {
        let at = at.next_multiple_of(4);
        let length = number(whole.get(at..at + 4)?, big) as usize;
        let end = (at + 4).checked_add(length)?;
        Some((String::from_utf8_lossy(whole.get(at + 4..end)?).into_owned(), end + 1))
    };
    let mut m = Message {
        kind: *whole.get(1)?,
        quiet: whole.get(2)? & 1 != 0,
        serial: number(whole.get(8..12)?, big),
        ..Message::default()
    };
    let end = 16 + number(whole.get(12..16)?, big) as usize;
    let mut signature = String::new();
    let mut at = 16;
    while at < end {
        at = at.next_multiple_of(8);
        let code = *whole.get(at)?;
        // Every header field is of one type, so its signature is one letter.
        let (1, shape, 0) = (*whole.get(at + 1)?, *whole.get(at + 2)?, *whole.get(at + 3)?) else {
            return None;
        };
        at += 4;
        match shape {
            b's' | b'o' => {
                let (text, next) = text_at(at)?;
                at = next;
                match code {
                    2 => m.interface = text,
                    3 => m.member = text,
                    4 => m.error = text,
                    7 => m.sender = text,
                    _ => {}
                }
            }
            b'u' => {
                let n = number(whole.get(at..at + 4)?, big);
                at += 4;
                if code == 5 {
                    m.reply_to = Some(n);
                }
            }
            b'g' => {
                let length = *whole.get(at)? as usize;
                signature =
                    String::from_utf8_lossy(whole.get(at + 1..at + 1 + length)?).into_owned();
                at += length + 2;
            }
            _ => return None,
        }
    }
    if signature.starts_with(['s', 'o']) {
        m.text = text_at(end.next_multiple_of(8))?.0;
    }
    if signature.starts_with('u') {
        let at = end.next_multiple_of(8);
        m.number = number(whole.get(at..at + 4)?, big);
    }
    Some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_reads_back_as_it_was_written() {
        let fields = [(6, 's', ":1.7"), (7, 's', ":1.2"), (8, 'g', "s")];
        let whole = encode(RETURN, 9, Some(4), &fields, &text_body("correct horse é"));
        let m = decode(&whole).unwrap();
        assert_eq!((m.kind, m.serial, m.reply_to), (RETURN, 9, Some(4)));
        assert_eq!((m.sender.as_str(), m.text.as_str()), (":1.2", "correct horse é"));
    }

    #[test]
    fn a_message_cut_short_is_refused_not_a_crash() {
        let fields = [(1, 'o', "/a"), (2, 's', "x.Y"), (3, 's', "Z"), (8, 'g', "o")];
        let whole = encode(CALL, 1, None, &fields, &text_body("/a/b"));
        assert!(decode(&whole).is_some());
        for n in 0..whole.len() - 1 {
            let _ = decode(&whole[..n]);
        }
        // A length that points past the end.
        let mut bad = whole.clone();
        bad[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(decode(&bad), None);
    }

    #[test]
    fn a_bus_address_gives_its_socket() {
        assert_eq!(socket_path("unix:path=/run/x,guid=1"), Some("/run/x"));
        assert_eq!(socket_path("tcp:host=a;unix:guid=1,path=/y"), Some("/y"));
        assert_eq!(socket_path("unix:abstract=/x"), None);
    }
}
