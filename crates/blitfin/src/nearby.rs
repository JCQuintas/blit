//! Asking the local network for servers: Jellyfin's answer a question sent to everybody
//! (`jellyfin::NearbyServer`).

use jellyfin::{DISCOVERY_PORT, DISCOVERY_QUESTION, NearbyServer};
use std::{
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    time::{Duration, Instant},
};

/// How many servers are taken at most. Whatever answers more often than that is not one.
pub(crate) const MOST: usize = 4;

/// Whom to ask for servers: everybody on the network, or what `BLITFIN_DISCOVER` names, an
/// address with a port, for trying it out. Anything else there asks nobody. A scripted run
/// asks only where it is told to, so that it shows the same on every network. A page asks
/// nobody either: a browser lets it send no such question.
pub(crate) fn whom(scripted: bool) -> Option<SocketAddr> {
    let quiet = scripted || cfg!(target_arch = "wasm32");
    whom_from(std::env::var("BLITFIN_DISCOVER").ok().as_deref(), quiet)
}

fn whom_from(told: Option<&str>, scripted: bool) -> Option<SocketAddr> {
    match told {
        Some(told) => told.parse().ok(),
        // ponytail: the one network the system sends such a question out on. A machine on
        // two networks asks one of them; every network's own address for everybody, once
        // somebody has a server on the other.
        None => (!scripted).then_some((Ipv4Addr::BROADCAST, DISCOVERY_PORT).into()),
    }
}

/// Asks `whom` who is a server, and hands every one that answers within `patience` to
/// `found`, each once and [`MOST`] at most. Blocks that long: not for the UI's thread.
pub(crate) fn ask(
    whom: SocketAddr,
    patience: Duration,
    mut found: impl FnMut(NearbyServer),
) -> io::Result<()> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.set_broadcast(true)?;
    socket.send_to(DISCOVERY_QUESTION, whom)?;
    let until = Instant::now() + patience;
    let mut seen: Vec<String> = Vec::new();
    let mut answer = [0; 2048];
    while seen.len() < MOST {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        socket.set_read_timeout(Some(left))?;
        let length = match socket.recv_from(&mut answer) {
            Ok((length, _)) => length,
            // Nobody else answered in time. Which of the two it is depends on the system.
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                break;
            }
            Err(error) => return Err(error),
        };
        if let Some(server) = NearbyServer::read(&answer[..length])
            && !seen.contains(&server.id)
        {
            seen.push(server.id.clone());
            found(server);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_is_asked_unless_told_otherwise_and_a_script_asks_nobody() {
        let everybody: SocketAddr = "255.255.255.255:7359".parse().unwrap();
        assert_eq!(whom_from(None, false), Some(everybody));
        assert_eq!(whom_from(None, true), None);
        let told = Some("127.0.0.1:7400".parse().unwrap());
        assert_eq!(whom_from(Some("127.0.0.1:7400"), true), told);
        assert_eq!(whom_from(Some("127.0.0.1:7400"), false), told);
        assert_eq!(whom_from(Some("off"), false), None);
    }

    #[test]
    fn servers_that_answer_are_found_once_each_and_nothing_else_is() {
        let answer = |id: &str, name: &str| {
            format!(r#"{{"Address":"http://192.0.2.7:8096","Id":"{id}","Name":"{name}"}}"#)
        };
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let whom = server.local_addr().unwrap();
        let answers = [
            answer("one", "Living room"),
            "not an answer".to_owned(),
            // The same server heard twice, as over two of its networks.
            answer("one", "Living room"),
            answer("two", "Attic"),
        ];
        let answering = std::thread::spawn(move || {
            let mut question = [0; 64];
            let (length, asker) = server.recv_from(&mut question).unwrap();
            assert_eq!(&question[..length], DISCOVERY_QUESTION);
            for answer in answers {
                server.send_to(answer.as_bytes(), asker).unwrap();
            }
        });

        let mut found = Vec::new();
        ask(whom, Duration::from_millis(400), |server| {
            found.push(server.name);
        })
        .unwrap();
        answering.join().unwrap();
        assert_eq!(found, ["Living room", "Attic"]);
    }

    #[test]
    fn whoever_answers_without_end_is_heard_only_so_often() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let whom = server.local_addr().unwrap();
        let answering = std::thread::spawn(move || {
            let (_, asker) = server.recv_from(&mut [0; 64]).unwrap();
            for id in 0..50 {
                let answer = format!(r#"{{"Address":"http://a.b","Id":"{id}","Name":"n{id}"}}"#);
                server.send_to(answer.as_bytes(), asker).unwrap();
            }
        });
        let mut found = 0;
        let asked = Instant::now();
        // Long patience: it ends for having heard enough, not for the time.
        ask(whom, Duration::from_secs(30), |_| found += 1).unwrap();
        answering.join().unwrap();
        assert_eq!(found, MOST);
        assert!(asked.elapsed() < Duration::from_secs(10));
    }
}
