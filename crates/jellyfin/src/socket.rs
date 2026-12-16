//! The server's WebSocket: how it pushes things to a client (remote control, "this item
//! changed", later the commands that keep viewers in sync).
//!
//! Three parts, none of which does I/O, so the same code serves a desktop socket and a browser's:
//!
//! - [`Jellyfin::socket_request`]: where the socket is and how to be let in.
//! - [`SocketProtocol`]: what the connection needs to stay up, and when to try again after it
//!   drops. Whoever owns the socket feeds it what arrives and sends what it hands back.
//! - [`SocketHandlers`]: who wants which kind of message.
//!
//! The spec has the messages (`MessageType`, `MessageId`, `Data`; the type names are
//! `SessionMessageType`) but not the socket itself. Asked of a real 12.4.0 server: it is at
//! `/socket`; it accepts the `Authorization` header, or the token as `ApiKey` in the address
//! (which is all a browser can do), and answers 403 to the old `api_key` and to no credentials;
//! its first message is `ForceKeepAlive` with a number of seconds.

use crate::{Error, Jellyfin, Result};
use serde_json::Value;
use std::{collections::HashMap, time::Duration};
use web_time::Instant;

/// Where to open the socket, and what to send along.
#[derive(Clone, PartialEq, Eq)]
pub struct SocketRequest {
    /// `ws://` or `wss://`, after the server's own address.
    pub url: String,
    /// The `Authorization` header. It carries the access token, which therefore stays out of
    /// the address.
    pub headers: Vec<(String, String)>,
}

impl Jellyfin {
    /// For the signed-in user. Not for a browser, which cannot set headers on a socket.
    pub fn socket_request(&self) -> Result<SocketRequest> {
        self.session().ok_or(Error::NotSignedIn)?;
        let base = self.base_url();
        let address = if let Some(rest) = base.strip_prefix("https://") {
            format!("wss://{rest}")
        } else if let Some(rest) = base.strip_prefix("http://") {
            format!("ws://{rest}")
        } else {
            return Err(Error::invalid("server address"));
        };
        Ok(SocketRequest {
            url: format!("{address}/socket"),
            headers: vec![("Authorization".to_owned(), self.authorization())],
        })
    }

    /// The same for a browser, which cannot set headers on a socket: the address alone, with
    /// the access token in it as `ApiKey`. Not to be logged, nor shown.
    pub fn socket_address_with_token(&self) -> Result<String> {
        let token = &self.session().ok_or(Error::NotSignedIn)?.access_token;
        let mut address = url::Url::parse(&self.socket_request()?.url)
            .map_err(|error| Error::invalid(format!("socket address: {error}")))?;
        address.query_pairs_mut().append_pair("ApiKey", token);
        Ok(address.into())
    }
}

/// One message from the server.
#[derive(Clone, Debug, PartialEq)]
pub struct Incoming {
    /// The `MessageType`, e.g. `UserDataChanged`.
    pub kind: String,
    /// The `Data`, as it came. `Null` when the message has none.
    pub data: Value,
}

/// What came of something the server sent.
#[derive(Debug, Default, PartialEq)]
pub struct Received {
    /// To send back, as text frames.
    pub replies: Vec<String>,
    /// For the handlers, unless it was part of keeping the connection up or unreadable.
    pub message: Option<Incoming>,
}

const KEEP_ALIVE: &str = r#"{"MessageType":"KeepAlive"}"#;
const FIRST_RETRY: Duration = Duration::from_secs(1);
const LONGEST_RETRY: Duration = Duration::from_secs(60);

/// What one client has to do to keep its socket up.
///
/// The server says how long it waits for a sign of life (`ForceKeepAlive`, in seconds); the
/// client answers at once and then every half of that, as the web client does.
#[derive(Debug, Default)]
pub struct SocketProtocol {
    keep_alive_every: Option<Duration>,
    keep_alive_due: Option<Instant>,
    /// Attempts in a row that did not lead to an open socket.
    failures: u32,
}

impl SocketProtocol {
    pub fn new() -> Self {
        Self::default()
    }

    /// The socket is open.
    pub fn opened(&mut self) {
        self.failures = 0;
        self.keep_alive_every = None;
        self.keep_alive_due = None;
    }

    /// A text frame arrived.
    pub fn received(&mut self, text: &str, now: Instant) -> Received {
        let Ok(Value::Object(mut message)) = serde_json::from_str::<Value>(text) else {
            return Received::default();
        };
        let Some(Value::String(kind)) = message.remove("MessageType") else {
            return Received::default();
        };
        let data = message.remove("Data").unwrap_or(Value::Null);
        match kind.as_str() {
            "ForceKeepAlive" => {
                // Not a number of seconds: keep whatever was agreed before.
                let Some(seconds) = data
                    .as_f64()
                    .filter(|seconds| seconds.is_finite() && *seconds > 0.)
                else {
                    return Received::default();
                };
                let every = Duration::from_secs_f64(seconds / 2.);
                self.keep_alive_every = Some(every);
                self.keep_alive_due = Some(now + every);
                Received {
                    replies: vec![KEEP_ALIVE.to_owned()],
                    message: None,
                }
            }
            // The server's answer to ours.
            "KeepAlive" => Received::default(),
            _ => Received {
                replies: Vec::new(),
                message: Some(Incoming { kind, data }),
            },
        }
    }

    /// What is due at `now`, as text frames. Call when [`SocketProtocol::next_deadline`] passes.
    pub fn poll(&mut self, now: Instant) -> Vec<String> {
        match (self.keep_alive_due, self.keep_alive_every) {
            (Some(due), Some(every)) if due <= now => {
                self.keep_alive_due = Some(now + every);
                vec![KEEP_ALIVE.to_owned()]
            }
            _ => Vec::new(),
        }
    }

    /// When to call [`SocketProtocol::poll`] next, if at all.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.keep_alive_due
    }

    /// The socket dropped, or could not be opened. Returns how long to wait before trying
    /// again: one second at first, doubling up to a minute, until an attempt succeeds.
    pub fn closed(&mut self) -> Duration {
        self.keep_alive_every = None;
        self.keep_alive_due = None;
        let wait = FIRST_RETRY.saturating_mul(1u32.checked_shl(self.failures).unwrap_or(u32::MAX));
        self.failures = self.failures.saturating_add(1);
        wait.min(LONGEST_RETRY)
    }
}

type Handler = Box<dyn FnMut(&Value)>;

/// Who wants which kind of message. Anything can add a kind of its own later; what nobody
/// asked for is left alone.
#[derive(Default)]
pub struct SocketHandlers {
    by_kind: HashMap<String, Vec<Handler>>,
}

impl SocketHandlers {
    pub fn new() -> Self {
        Self::default()
    }

    /// Calls `handler` with the `Data` of every message of this `kind` (its `MessageType`).
    pub fn on(&mut self, kind: &str, handler: impl FnMut(&Value) + 'static) {
        self.by_kind
            .entry(kind.to_owned())
            .or_default()
            .push(Box::new(handler));
    }

    /// Hands a message to everyone who asked for its kind. `false` when nobody did, so the
    /// caller can note it; it is not an error.
    pub fn dispatch(&mut self, message: &Incoming) -> bool {
        match self.by_kind.get_mut(&message.kind) {
            Some(handlers) => {
                handlers
                    .iter_mut()
                    .for_each(|handler| handler(&message.data));
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{cell::RefCell, rc::Rc};

    fn secs(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn the_server_s_first_message_is_answered_and_sets_the_pace() {
        let start = Instant::now();
        let mut socket = SocketProtocol::new();
        socket.opened();
        assert_eq!(socket.next_deadline(), None);

        // As a real 12.4.0 server sends it.
        let first = r#"{"MessageId":"7778e71a2c60487dbfea60bea9354979","Data":60,"MessageType":"ForceKeepAlive"}"#;
        let received = socket.received(first, start);
        assert_eq!(
            received,
            Received {
                replies: vec![KEEP_ALIVE.to_owned()],
                message: None
            }
        );
        // Then every half of what the server allows.
        assert_eq!(socket.next_deadline(), Some(start + secs(30)));
        assert_eq!(socket.poll(start + secs(29)), Vec::<String>::new());
        assert_eq!(socket.poll(start + secs(30)), [KEEP_ALIVE]);
        assert_eq!(socket.next_deadline(), Some(start + secs(60)));
        // Late is not made up for by sending twice.
        assert_eq!(socket.poll(start + secs(95)), [KEEP_ALIVE]);
        assert_eq!(socket.next_deadline(), Some(start + secs(125)));
    }

    #[test]
    fn other_messages_come_out_for_the_handlers() {
        let mut socket = SocketProtocol::new();
        let text = r#"{"MessageType":"UserDataChanged","MessageId":"x","Data":{"UserId":"u","UserDataList":[]}}"#;
        let received = socket.received(text, Instant::now());
        assert_eq!(received.replies, Vec::<String>::new());
        assert_eq!(
            received.message,
            Some(Incoming {
                kind: "UserDataChanged".into(),
                data: json!({ "UserId": "u", "UserDataList": [] })
            })
        );
        // A kind this client has never heard of, and one without data.
        let received = socket.received(r#"{"MessageType":"AddedInALaterVersion"}"#, Instant::now());
        assert_eq!(
            received.message,
            Some(Incoming {
                kind: "AddedInALaterVersion".into(),
                data: Value::Null
            })
        );
    }

    #[test]
    fn what_keeps_the_connection_up_and_what_cannot_be_read_goes_no_further() {
        let now = Instant::now();
        let mut socket = SocketProtocol::new();
        for text in [
            r#"{"MessageType":"KeepAlive","MessageId":"x"}"#,
            "",
            "not json",
            "[1, 2]",
            r#"{"Data": 1}"#,
            r#"{"MessageType": 7}"#,
            r#"{"MessageType":"ForceKeepAlive","Data":"soon"}"#,
            r#"{"MessageType":"ForceKeepAlive","Data":0}"#,
        ] {
            assert_eq!(socket.received(text, now), Received::default(), "{text}");
        }
        assert_eq!(socket.next_deadline(), None);
    }

    #[test]
    fn retries_back_off_to_a_minute_and_start_over_after_a_success() {
        let mut socket = SocketProtocol::new();
        let waits: Vec<u64> = (0..9).map(|_| socket.closed().as_secs()).collect();
        assert_eq!(waits, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
        // Far more failures than a shift can hold must not wrap around.
        for _ in 0..100 {
            assert_eq!(socket.closed(), secs(60));
        }
        socket.opened();
        assert_eq!(socket.closed(), secs(1));
    }

    #[test]
    fn a_dropped_socket_owes_no_keep_alive() {
        let now = Instant::now();
        let mut socket = SocketProtocol::new();
        socket.received(r#"{"MessageType":"ForceKeepAlive","Data":60}"#, now);
        socket.closed();
        assert_eq!(socket.next_deadline(), None);
        assert_eq!(socket.poll(now + secs(300)), Vec::<String>::new());
    }

    #[test]
    fn handlers_get_the_messages_of_their_kind() {
        let seen = Rc::new(RefCell::new(Vec::new()));
        let mut handlers = SocketHandlers::new();
        for name in ["first", "second"] {
            let seen = seen.clone();
            handlers.on("Playstate", move |data| {
                seen.borrow_mut().push((name, data.clone()))
            });
        }
        let seen_library = seen.clone();
        handlers.on("LibraryChanged", move |data| {
            seen_library.borrow_mut().push(("library", data.clone()))
        });

        let pause = Incoming {
            kind: "Playstate".into(),
            data: json!({ "Command": "Pause" }),
        };
        assert!(handlers.dispatch(&pause));
        assert_eq!(
            *seen.borrow(),
            [
                ("first", json!({ "Command": "Pause" })),
                ("second", json!({ "Command": "Pause" }))
            ]
        );
        // Nobody asked for this one.
        assert!(!handlers.dispatch(&Incoming {
            kind: "Sessions".into(),
            data: Value::Null
        }));
        assert_eq!(seen.borrow().len(), 2);
    }

    #[test]
    fn the_socket_is_at_the_server_s_address_with_the_token_in_a_header() {
        use crate::{ClientIdentity, Session};
        let identity = ClientIdentity {
            client: "Blitfin".into(),
            device: "Test".into(),
            device_id: "device-1".into(),
            version: "0.1.0".into(),
        };
        let session = Session {
            user_id: "00000000000000000000000000000001".into(),
            user_name: "someone".into(),
            server_id: "server".into(),
            access_token: "t0k3n".into(),
        };
        for (server, socket) in [
            (
                "http://media.example:8096",
                "ws://media.example:8096/socket",
            ),
            (
                "https://media.example/jellyfin/",
                "wss://media.example/jellyfin/socket",
            ),
        ] {
            let mut client = Jellyfin::new(server, identity.clone()).unwrap();
            assert_eq!(client.socket_request().err(), Some(Error::NotSignedIn));
            client.resume(session.clone()).unwrap();
            let request = client.socket_request().unwrap();
            assert_eq!(request.url, socket);
            assert!(!request.url.contains("t0k3n"));
            let [(name, value)] = &request.headers[..] else {
                panic!("one header")
            };
            assert_eq!(name, "Authorization");
            assert!(value.ends_with(r#"Token="t0k3n""#), "{value}");
            // A browser has no headers to give: the token goes into the address.
            let address = client.socket_address_with_token().unwrap();
            assert_eq!(address, format!("{socket}?ApiKey=t0k3n"));
        }
    }

    #[test]
    fn nobody_signed_in_has_no_socket_address_for_a_browser_either() {
        let identity = crate::ClientIdentity {
            client: "Blitfin".into(),
            device: "Test".into(),
            device_id: "device-1".into(),
            version: "0.1.0".into(),
        };
        let client = Jellyfin::new("http://media.example:8096", identity).unwrap();
        let address = client.socket_address_with_token();
        assert_eq!(address.err(), Some(Error::NotSignedIn));
    }
}
