//! Joining a Wi-Fi network through iwd, for the bar: `--wifi-join` with the
//! network's object path, and its password on standard input.
//!
//! iwd asks an agent on D-Bus for a password, and `iwctl` is the only one it
//! ships: given the password as an argument, every user of the machine can
//! read it in the process list, and asked to prompt for it outside its own
//! shell, iwctl 3.12 drops what is typed. So this is an agent of its own,
//! for the one network and the one question.

use std::io::{self, BufRead};

use crate::dbus::{system_bus, Bus, Target, CALL, RETURN};

const IWD: &str = "net.connman.iwd";
const AGENT: &str = "net.connman.iwd.Agent";
/// Where this agent is, on its own connection.
const AGENT_PATH: &str = "/hyprcustard/wifi";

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
    join_on(&system_bus(), network, password)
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
        .call_at(
            IWD,
            &to("/net/connman/iwd", "net.connman.iwd.AgentManager", "RegisterAgent"),
            AGENT_PATH,
        )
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
        bus.call_at(IWD, &to(network, "net.connman.iwd.Network", "Connect"), "").map_err(plain)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dbus::ERROR;
    use std::io::{Read, Write};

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
}
