//! Joining a Wi-Fi network through iwd, for the bar: `--wifi-join` with the
//! network's object path, and its password on standard input.
//!
//! iwd asks an agent on D-Bus for a password, and `iwctl` is the only one it
//! ships: given the password as an argument, every user of the machine can
//! read it in the process list, and asked to prompt for it outside its own
//! shell, iwctl 3.12 drops what is typed. So this is an agent of its own,
//! for the one network and the one question. It needs strings and object
//! paths of D-Bus's types and nothing more, so it speaks that much of the
//! protocol itself rather than bringing in a library and a runtime.

use std::io::{self, BufRead, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::time::Duration;

const IWD: &str = "net.connman.iwd";
const AGENT: &str = "net.connman.iwd.Agent";
/// Where this agent is, on its own connection.
const AGENT_PATH: &str = "/hyprcustard/wifi";
/// How long to wait for iwd, which gives up on a network well before this.
const PATIENCE: Duration = Duration::from_secs(90);
/// The most a message may be: iwd's are a few hundred bytes.
const MAX_MESSAGE: usize = 1 << 20;

const CALL: u8 = 1;
const RETURN: u8 = 2;
const ERROR: u8 = 3;

/// The password's line from `from`: up to its newline, which is not part
/// of it.
pub fn read_password(from: impl BufRead) -> Result<String, String> {
    let mut line = String::new();
    from.take(1024)
        .read_line(&mut line)
        .map_err(|e| format!("the password could not be read: {e}"))?;
    let password = line.strip_suffix('\n').unwrap_or(&line);
    if password.is_empty() {
        return Err("no password was given".into());
    }
    if password.contains('\0') {
        return Err("a password cannot have that character in it".into());
    }
    Ok(password.to_string())
}

/// Join the network at the object path `network`. An error is a sentence's
/// end, for after "Could not connect: ".
pub fn join(network: &str, password: &str) -> Result<(), String> {
    let address = std::env::var("DBUS_SYSTEM_BUS_ADDRESS")
        .unwrap_or_else(|_| "unix:path=/run/dbus/system_bus_socket".into());
    join_on(&address, network, password)
}

fn join_on(address: &str, network: &str, password: &str) -> Result<(), String> {
    if !is_object_path(network) {
        return Err(format!("{network} is not a network of iwd's"));
    }
    let mut bus =
        Bus::connect(address).map_err(|e| format!("the system bus did not answer: {e}"))?;
    let plain = |e: io::Error| match e.kind() {
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => "iwd did not answer in time".into(),
        _ => format!("the system bus went away: {e}"),
    };

    let to = |path, interface, member| Target { path, interface, member };
    let register = bus
        .call(&to("/net/connman/iwd", "net.connman.iwd.AgentManager", "RegisterAgent"), AGENT_PATH)
        .map_err(plain)?;
    // Only iwd itself is told the password: what answers here is iwd, by
    // the name the bus gave its connection.
    let iwd = loop {
        let m = bus.read().map_err(plain)?;
        if m.reply_to == Some(register) {
            match m.kind {
                RETURN => break m.sender,
                _ => return Err(m.why()),
            }
        }
    };

    let connect =
        bus.call(&to(network, "net.connman.iwd.Network", "Connect"), "").map_err(plain)?;
    let mut asked = false;
    loop {
        let m = bus.read().map_err(plain)?;
        if m.reply_to == Some(connect) {
            return match m.kind {
                RETURN => Ok(()),
                // iwd's word for a wrong password, among other things.
                _ if asked && m.error == "net.connman.iwd.Failed" => {
                    Err("it was refused. Is the password right?".into())
                }
                _ => Err(m.why()),
            };
        }
        if m.kind != CALL {
            continue;
        }
        let ours = m.sender == iwd && m.interface == AGENT;
        let answer = match m.member.as_str() {
            "RequestPassphrase" if ours && m.text == network => {
                asked = true;
                Some(password)
            }
            "Release" | "Cancel" if ours => Some(""),
            _ => None,
        };
        bus.answer(&m, answer).map_err(plain)?;
    }
}

fn is_object_path(s: &str) -> bool {
    s.len() > 1
        && s.starts_with('/')
        && s[1..].split('/').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
}

// ---------------------------------------------------------------------------
// D-Bus, as much of it as this needs
// ---------------------------------------------------------------------------

/// What a call is made on.
struct Target<'a> {
    path: &'a str,
    interface: &'a str,
    member: &'a str,
}

/// A message read off the bus.
#[derive(Debug, Default, PartialEq)]
struct Message {
    kind: u8,
    /// Whether the sender wants no answer.
    quiet: bool,
    serial: u32,
    reply_to: Option<u32>,
    interface: String,
    member: String,
    error: String,
    sender: String,
    /// The body's first value, when it is a string or an object path.
    text: String,
}

impl Message {
    /// What an error says, for the user.
    fn why(&self) -> String {
        let said = if self.text.trim().is_empty() { &self.error } else { &self.text };
        said.trim().to_string()
    }
}

struct Bus {
    stream: UnixStream,
    serial: u32,
}

impl Bus {
    /// The bus at `address`, signed in as this user.
    fn connect(address: &str) -> io::Result<Self> {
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
        loop {
            let m = bus.read()?;
            if m.reply_to == Some(hello) {
                return if m.kind == RETURN { Ok(bus) } else { Err(io::Error::other(m.why())) };
            }
        }
    }

    /// Call iwd, with one object path to give it or none. The call's serial,
    /// which its answer names.
    fn call(&mut self, target: &Target, path: &str) -> io::Result<u32> {
        self.call_at(IWD, target, path)
    }

    fn call_at(&mut self, name: &str, target: &Target, path: &str) -> io::Result<u32> {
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
    fn answer(&mut self, m: &Message, with: Option<&str>) -> io::Result<()> {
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

    fn send(
        &mut self,
        kind: u8,
        reply_to: Option<u32>,
        fields: &[(u8, char, &str)],
        body: &str,
    ) -> io::Result<u32> {
        self.serial += 1;
        self.stream.write_all(&encode(kind, self.serial, reply_to, fields, body))?;
        Ok(self.serial)
    }

    fn read(&mut self) -> io::Result<Message> {
        let mut head = [0u8; 16];
        self.stream.read_exact(&mut head)?;
        let big = head[0] == b'B';
        let (body, fields) = (number(&head[4..8], big), number(&head[12..16], big));
        let rest = (fields as usize).next_multiple_of(8).saturating_add(body as usize);
        if rest > MAX_MESSAGE {
            return Err(io::Error::other("it sent a message too long to be iwd's"));
        }
        let mut whole = head.to_vec();
        whole.resize(16 + rest, 0);
        self.stream.read_exact(&mut whole[16..])?;
        decode(&whole).ok_or_else(|| io::Error::other("it sent a message that does not read"))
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

fn put_text(out: &mut Vec<u8>, text: &str) {
    pad(out, 4);
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text.as_bytes());
    out.push(0);
}

/// A message: its header fields, and a body of one string or object path,
/// or of nothing. The signature among the fields says which.
fn encode(
    kind: u8,
    serial: u32,
    reply_to: Option<u32>,
    fields: &[(u8, char, &str)],
    body: &str,
) -> Vec<u8> {
    let mut content = Vec::new();
    if !body.is_empty() {
        put_text(&mut content, body);
    }
    let mut out = vec![b'l', kind, 0, 1];
    out.extend((content.len() as u32).to_le_bytes());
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
    out.extend(content);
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
    Some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_reads_back_as_it_was_written() {
        let fields = [(6, 's', ":1.7"), (7, 's', ":1.2"), (8, 'g', "s")];
        let whole = encode(RETURN, 9, Some(4), &fields, "correct horse é");
        let m = decode(&whole).unwrap();
        assert_eq!((m.kind, m.serial, m.reply_to), (RETURN, 9, Some(4)));
        assert_eq!((m.sender.as_str(), m.text.as_str()), (":1.2", "correct horse é"));
    }

    #[test]
    fn a_message_cut_short_is_refused_not_a_crash() {
        let fields = [(1, 'o', "/a"), (2, 's', "x.Y"), (3, 's', "Z"), (8, 'g', "o")];
        let whole = encode(CALL, 1, None, &fields, "/a/b");
        assert!(decode(&whole).is_some());
        for n in 0..whole.len() - 1 {
            let _ = decode(&whole[..n]);
        }
        // A length that points past the end.
        let mut bad = whole.clone();
        bad[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(decode(&bad), None);
    }

    const NET: &str = "/net/connman/iwd/0/3/aa_psk";

    /// A bus with an iwd on it, which takes `good` as the password. Asks
    /// for it first as `nosy`, when there is one. Returns the passwords it
    /// was told, with who asked.
    fn with_iwd(
        good: &str,
        nosy: Option<&str>,
        password: &str,
    ) -> (Result<(), String>, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        let socket = dir.path().join("bus");
        let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
        let (good, nosy) = (good.to_string(), nosy.map(str::to_string));
        let iwd = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut line = Vec::new();
            for (until, say) in [("\r\n", "OK 00\r\n"), ("BEGIN\r\n", "")] {
                while !line.ends_with(until.as_bytes()) {
                    let mut b = [0];
                    stream.read_exact(&mut b).unwrap();
                    line.push(b[0]);
                }
                stream.write_all(say.as_bytes()).unwrap();
            }
            let mut bus = Bus { stream, serial: 100 };
            let (me, them) = (":1.2", ":1.9");
            let mut told = Vec::new();
            for wants in ["Hello", "RegisterAgent"] {
                let m = bus.read().unwrap();
                assert_eq!(m.member, wants);
                let fields = [(7, 's', me), (8, 'g', "s")];
                bus.send(RETURN, Some(m.serial), &fields, them).unwrap();
            }
            let connect = bus.read().unwrap();
            assert_eq!(connect.member, "Connect");
            for who in nosy.as_deref().into_iter().chain([me]) {
                let ask = [
                    (1, 'o', AGENT_PATH),
                    (2, 's', AGENT),
                    (3, 's', "RequestPassphrase"),
                    (7, 's', who),
                    (8, 'g', "o"),
                ];
                bus.send(CALL, None, &ask, NET).unwrap();
                let m = bus.read().unwrap();
                told.push(format!("{who} {}", m.text));
            }
            let right = told.last() == Some(&format!("{me} {good}"));
            let failed = [(4, 's', "net.connman.iwd.Failed"), (7, 's', me), (8, 'g', "s")];
            if right {
                bus.send(RETURN, Some(connect.serial), &[(7, 's', me)], "").unwrap();
            } else {
                bus.send(ERROR, Some(connect.serial), &failed, "Operation failed").unwrap();
            }
            told
        });
        let done = join_on(&format!("unix:path={}", socket.display()), NET, password);
        (done, iwd.join().unwrap())
    }

    #[test]
    fn iwd_is_told_the_password_it_asks_for() {
        let odd = "correct horse é$'\"";
        let (done, told) = with_iwd(odd, None, odd);
        assert_eq!((done, told), (Ok(()), vec![format!(":1.2 {odd}")]));
        let (done, _) = with_iwd("right one", None, "wrong one");
        assert!(done.unwrap_err().contains("password right"));
    }

    #[test]
    fn nothing_but_iwd_is_told_the_password() {
        let (done, told) = with_iwd("secret123", Some(":1.66"), "secret123");
        assert_eq!(done, Ok(()));
        assert_eq!(told, [":1.66 ", ":1.2 secret123"]);
    }

    #[test]
    fn the_password_is_the_line_and_only_its_newline_goes() {
        let read = |s: &str| read_password(s.as_bytes());
        assert_eq!(read(" two  words \nmore").unwrap(), " two  words ");
        assert_eq!(read("no newline").unwrap(), "no newline");
        assert!(read("\n").is_err());
        assert!(read("").is_err());
    }

    #[test]
    fn only_an_object_path_is_called() {
        assert!(is_object_path("/net/connman/iwd/0/3/aa_psk"));
        for bad in ["", "/", "net", "/a//b", "/a/", "/a b", "--x"] {
            assert!(!is_object_path(bad), "{bad}");
        }
    }

    #[test]
    fn a_bus_address_gives_its_socket() {
        assert_eq!(socket_path("unix:path=/run/x,guid=1"), Some("/run/x"));
        assert_eq!(socket_path("tcp:host=a;unix:guid=1,path=/y"), Some("/y"));
        assert_eq!(socket_path("unix:abstract=/x"), None);
    }
}
