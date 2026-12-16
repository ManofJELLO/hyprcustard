//! IPP, as much of it as following print jobs needs: a request to the CUPS
//! on this machine, over its socket, and its answer.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

pub const CANCEL_JOB: u16 = 0x0008;
pub const GET_JOBS: u16 = 0x000A;
pub const CREATE_SUBSCRIPTIONS: u16 = 0x0016;
pub const GET_SUBSCRIPTIONS: u16 = 0x0019;
pub const RENEW_SUBSCRIPTION: u16 = 0x001A;
pub const CANCEL_SUBSCRIPTION: u16 = 0x001B;

/// The status for "there are none", which is no failure.
pub const NOT_FOUND: u16 = 0x0406;

const OPERATION: u8 = 0x01;
const END: u8 = 0x03;
/// The group a new subscription is described in.
pub const SUBSCRIPTION: u8 = 0x06;

/// How long CUPS gets to answer.
const PATIENCE: Duration = Duration::from_secs(20);
/// The most an answer may be. A thousand jobs are well under this.
const MAX_ANSWER: u64 = 8 << 20;

/// A value to send. The last of several of an attribute's.
pub enum Put<'a> {
    Int(i32),
    Bool(bool),
    Uri(&'a str),
    Name(&'a str),
    Bytes(&'a str),
    Keywords(&'a [&'a str]),
}

/// A value of an answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i32),
    Text(String),
    /// One of a kind nothing here reads.
    Other,
}

/// One group of an answer: one job, or one subscription.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Group {
    pub tag: u8,
    attributes: Vec<(String, Vec<Value>)>,
}

impl Group {
    fn values(&self, name: &str) -> &[Value] {
        self.attributes.iter().find(|(n, _)| n == name).map_or(&[], |(_, v)| v)
    }
    pub fn int(&self, name: &str) -> Option<i32> {
        match self.values(name).first() {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        }
    }
    pub fn text(&self, name: &str) -> &str {
        self.texts(name).next().unwrap_or("")
    }
    pub fn texts(&self, name: &str) -> impl Iterator<Item = &str> {
        self.values(name).iter().filter_map(|v| match v {
            Value::Text(t) => Some(t.as_str()),
            _ => None,
        })
    }
}

/// An answer: its status, and its groups after the first, which is about
/// the request itself.
#[derive(Debug, PartialEq)]
pub struct Answer {
    pub status: u16,
    pub groups: Vec<Group>,
}

impl Answer {
    pub fn ok(&self) -> bool {
        self.status < 0x0100
    }
}

fn put(out: &mut Vec<u8>, tag: u8, name: &str, value: &[u8]) {
    out.push(tag);
    out.extend((name.len() as u16).to_be_bytes());
    out.extend(name.as_bytes());
    out.extend((value.len() as u16).to_be_bytes());
    out.extend(value);
}

fn put_value(out: &mut Vec<u8>, name: &str, value: &Put) {
    match value {
        Put::Int(n) => put(out, 0x21, name, &n.to_be_bytes()),
        Put::Bool(b) => put(out, 0x22, name, &[u8::from(*b)]),
        Put::Bytes(t) => put(out, 0x30, name, t.as_bytes()),
        Put::Name(t) => put(out, 0x42, name, t.as_bytes()),
        Put::Uri(t) => put(out, 0x45, name, t.as_bytes()),
        Put::Keywords(list) => {
            for (i, word) in list.iter().enumerate() {
                // One after the first has no name: it is the same one's.
                put(out, 0x44, if i == 0 { name } else { "" }, word.as_bytes());
            }
        }
    }
}

/// A request as `user`, for all of this CUPS's printers.
pub fn request(
    operation: u16,
    user: &str,
    about: &[(&str, Put)],
    group: Option<(u8, &[(&str, Put)])>,
) -> Vec<u8> {
    let mut out = vec![2, 0];
    out.extend(operation.to_be_bytes());
    out.extend(1u32.to_be_bytes());
    out.push(OPERATION);
    put(&mut out, 0x47, "attributes-charset", b"utf-8");
    put(&mut out, 0x48, "attributes-natural-language", b"en");
    put_value(&mut out, "printer-uri", &Put::Uri("ipp://localhost/"));
    put_value(&mut out, "requesting-user-name", &Put::Name(user));
    for (name, value) in about {
        put_value(&mut out, name, value);
    }
    if let Some((tag, attributes)) = group {
        out.push(tag);
        for (name, value) in attributes {
            put_value(&mut out, name, value);
        }
    }
    out.push(END);
    out
}

/// Read an answer. `None` when it does not hold together.
pub fn read(b: &[u8]) -> Option<Answer> {
    let two = |at: usize| Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize);
    let status = two(2)? as u16;
    let mut groups: Vec<Group> = Vec::new();
    let mut at = 8;
    loop {
        let tag = *b.get(at)?;
        at += 1;
        if tag == END {
            break;
        }
        if tag < 0x10 {
            groups.push(Group { tag, ..Group::default() });
            continue;
        }
        let n = two(at)?;
        let name = String::from_utf8_lossy(b.get(at + 2..at + 2 + n)?).into_owned();
        at += 2 + n;
        let n = two(at)?;
        let raw = b.get(at + 2..at + 2 + n)?;
        at += 2 + n;
        let text = |raw: &[u8]| Value::Text(String::from_utf8_lossy(raw).into_owned());
        let value = match tag {
            0x21 | 0x23 => Value::Int(i32::from_be_bytes(raw.try_into().ok()?)),
            0x30 | 0x41..=0x49 => text(raw),
            // With its language before it.
            0x35 | 0x36 => {
                let language = u16::from_be_bytes(raw.get(..2)?.try_into().ok()?) as usize;
                text(raw.get(2 + language + 2..)?)
            }
            _ => Value::Other,
        };
        let group = groups.last_mut()?;
        if name.is_empty() {
            group.attributes.last_mut()?.1.push(value);
        } else {
            group.attributes.push((name, vec![value]));
        }
    }
    groups.retain(|g| g.tag != OPERATION);
    Some(Answer { status, groups })
}

/// Send `request` to the CUPS at `socket`, as `user`, and read its answer.
/// CUPS checks who is at the other end of the socket, so this is not a way
/// to be someone else.
pub fn ask(socket: &Path, user: &str, request: &[u8]) -> io::Result<Answer> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let head = format!(
        "POST / HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/ipp\r\n\
         Authorization: PeerCred {user}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        request.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(request)?;
    let mut all = Vec::new();
    stream.take(MAX_ANSWER).read_to_end(&mut all)?;
    let body = http_body(&all)?;
    read(&body).ok_or_else(|| io::Error::other("CUPS sent an answer that does not read"))
}

/// The body of an HTTP answer read to its end.
fn http_body(all: &[u8]) -> io::Result<Vec<u8>> {
    let odd = || io::Error::other("CUPS sent an answer that does not read");
    let end = all.windows(4).position(|w| w == b"\r\n\r\n").ok_or_else(odd)?;
    let head = String::from_utf8_lossy(&all[..end]).to_lowercase();
    let rest = &all[end + 4..];
    let status = head.split_whitespace().nth(1).unwrap_or("");
    if status == "100" {
        return http_body(rest);
    }
    if status != "200" {
        return Err(io::Error::other(format!("CUPS answered {status}")));
    }
    let field = |name: &str| {
        head.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(':')).map(str::trim)
    };
    if field("transfer-encoding").is_some_and(|v| v.contains("chunked")) {
        let mut out = Vec::new();
        let mut rest = rest;
        loop {
            let line = rest.windows(2).position(|w| w == b"\r\n").ok_or_else(odd)?;
            let size = String::from_utf8_lossy(&rest[..line]);
            let size = size.split(';').next().unwrap_or("").trim();
            let size = usize::from_str_radix(size, 16).map_err(|_| odd())?;
            if size == 0 {
                return Ok(out);
            }
            let from = line + 2;
            let to = from.checked_add(size).ok_or_else(odd)?;
            out.extend(rest.get(from..to).ok_or_else(odd)?);
            rest = rest.get(to + 2..).ok_or_else(odd)?;
        }
    }
    Ok(match field("content-length").and_then(|v| v.parse::<usize>().ok()) {
        Some(n) => rest.get(..n).ok_or_else(odd)?.to_vec(),
        None => rest.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_reads_back() {
        let about = [("which-jobs", Put::Keywords(&["all"])), ("my-jobs", Put::Bool(true))];
        let group = [
            ("notify-events", Put::Keywords(&["job-created", "job-completed"])),
            ("notify-lease-duration", Put::Int(3600)),
            ("notify-user-data", Put::Bytes("us")),
        ];
        let b = request(GET_JOBS, "zoë", &about, Some((SUBSCRIPTION, &group)));
        // The operation is where an answer has its status.
        let a = read(&b).unwrap();
        assert_eq!(a.status, GET_JOBS);
        assert_eq!(a.groups.len(), 1, "the group about the request is left out");
        let g = &a.groups[0];
        assert_eq!(g.tag, SUBSCRIPTION);
        assert_eq!(g.texts("notify-events").collect::<Vec<_>>(), ["job-created", "job-completed"]);
        assert_eq!(
            (g.int("notify-lease-duration"), g.text("notify-user-data")),
            (Some(3600), "us")
        );
        assert_eq!((g.int("missing"), g.text("missing")), (None, ""));
        for n in 0..b.len() {
            assert_eq!(read(&b[..n]), None, "cut short at {n}");
        }
    }

    #[test]
    fn an_http_answer_gives_its_body_whole_or_in_chunks() {
        let body = |s: &str| http_body(s.as_bytes());
        assert_eq!(body("HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabcd").unwrap(), b"abc");
        assert_eq!(
            body("HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\nA\r\n0123456789\r\n0\r\n\r\n").unwrap(),
            b"abc0123456789"
        );
        assert!(body("HTTP/1.1 401 Unauthorized\r\n\r\n").is_err());
        assert!(body(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nFFFFFFFFFFFFFFFF\r\nab"
        )
        .is_err());
        assert!(body("nothing").is_err());
    }
}
