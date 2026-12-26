//! The server's socket, kept open on the network threads, and what arrives on it that asks
//! something of this program. A page's socket is its browser's (`in_a_page`).

use crate::network;
use futures::channel::mpsc;
use jellyfin::{GroupMessage, Incoming, Jellyfin, RemoteCommand, SocketProtocol};
use std::sync::Arc;
use web_time::Instant;

#[cfg(not(target_arch = "wasm32"))]
use futures::{SinkExt as _, StreamExt as _};
#[cfg(target_arch = "wasm32")]
use in_a_page::connection;
#[cfg(not(target_arch = "wasm32"))]
use tokio_tungstenite::tungstenite::{
    Message,
    client::IntoClientRequest as _,
    http::{HeaderName, HeaderValue},
};

/// What arrives on the socket that this program does something about.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Heard {
    /// Another client asks something of this one.
    Asked(RemoteCommand),
    /// The server says something to a member of a group that watches together.
    Group(GroupMessage),
    /// The server says that what it has is no longer what it was, or what this user has
    /// seen of it: what was asked of it before may be answered otherwise now
    /// (docs/decisions/0072).
    Changed,
}

impl Heard {
    fn read(message: &Incoming) -> Option<Self> {
        // To every session of the user whose marks changed, and to everybody's when the
        // library did. What changed is not read: whatever is shown is asked for again.
        if matches!(message.kind.as_str(), "UserDataChanged" | "LibraryChanged") {
            return Some(Self::Changed);
        }
        let asked = RemoteCommand::read(message).map(Self::Asked);
        asked.or_else(|| GroupMessage::read(message).map(Self::Group))
    }
}

/// Keeps a socket to the server open for as long as anyone listens on the other end of
/// `asked`, opening it again when it drops, and passes on what other clients ask for and
/// what the server says to a group.
pub(crate) async fn listen(client: Arc<Jellyfin>, asked: mpsc::UnboundedSender<Heard>) {
    let mut protocol = SocketProtocol::new();
    while !asked.is_closed() {
        if let Err(problem) = connection(&client, &mut protocol, &asked).await {
            log::warn!("the server's socket, which remote control comes over, is down: {problem}");
        }
        // Longer after every failure in a row.
        network::sleep(protocol.closed()).await;
    }
}

/// One life of the socket. Returns when it ends, with the reason unless nobody listens any more.
#[cfg(not(target_arch = "wasm32"))]
async fn connection(
    client: &Jellyfin,
    protocol: &mut SocketProtocol,
    asked: &mpsc::UnboundedSender<Heard>,
) -> Result<(), String> {
    let request = client.socket_request().map_err(|error| error.to_string())?;
    // Nothing below puts the request into a message: its header carries the access token.
    let mut handshake = request
        .url
        .as_str()
        .into_client_request()
        .map_err(|error| format!("its address: {error}"))?;
    for (name, value) in &request.headers {
        let name = HeaderName::from_bytes(name.as_bytes()).map_err(|error| error.to_string())?;
        let mut value = HeaderValue::from_str(value).map_err(|error| error.to_string())?;
        value.set_sensitive(true);
        handshake.headers_mut().insert(name, value);
    }
    let (mut socket, _) = tokio_tungstenite::connect_async(handshake)
        .await
        .map_err(|error| format!("opening it: {error}"))?;
    protocol.opened();
    // Every time it opens: a server that was restarted has forgotten.
    client
        .announce_remote_control()
        .await
        .map_err(|error| format!("saying what this client can be asked: {error}"))?;

    loop {
        if asked.is_closed() {
            return Ok(());
        }
        // Wait for the server, but no longer than until the next sign of life is due.
        let frame = match protocol.next_deadline() {
            Some(due) => {
                let due = tokio::time::Instant::from_std(due);
                match tokio::time::timeout_at(due, socket.next()).await {
                    Ok(frame) => frame,
                    Err(_) => {
                        for text in protocol.poll(Instant::now()) {
                            let sent = socket.send(Message::text(text)).await;
                            sent.map_err(|error| error.to_string())?;
                        }
                        continue;
                    }
                }
            }
            None => socket.next().await,
        };
        let frame = frame
            .ok_or("the server closed it")?
            .map_err(|error| error.to_string())?;
        let Message::Text(text) = frame else {
            continue;
        };
        let received = protocol.received(text.as_str(), Instant::now());
        for reply in received.replies {
            let sent = socket.send(Message::text(reply)).await;
            sent.map_err(|error| error.to_string())?;
        }
        let command = received.message.as_ref().and_then(Heard::read);
        if let Some(command) = command
            && asked.unbounded_send(command).is_err()
        {
            return Ok(());
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod in_a_page {
    use super::{Heard, Instant, Jellyfin, SocketProtocol, mpsc, network};
    use futures::{StreamExt as _, future::Either};
    use wasm_bindgen::{JsCast, closure::Closure};
    use web_sys::{MessageEvent, WebSocket};

    /// What a browser's socket says of itself.
    enum Event {
        Open,
        Text(String),
        Over,
    }

    /// The socket with the ears on it. Dropped, the browser closes it and calls nobody.
    struct Socket {
        socket: WebSocket,
        _said: Closure<dyn FnMut(MessageEvent)>,
        _opened: Closure<dyn FnMut()>,
        _over: Closure<dyn FnMut()>,
    }

    impl Drop for Socket {
        fn drop(&mut self) {
            self.socket.set_onmessage(None);
            self.socket.set_onopen(None);
            self.socket.set_onclose(None);
            self.socket.set_onerror(None);
            let _ = self.socket.close();
        }
    }

    /// One life of the socket, in the steps of the program's own above: a browser's socket
    /// calls back where that one is waited on, and takes the token in its address, having
    /// no way to send a header.
    pub(super) async fn connection(
        client: &Jellyfin,
        protocol: &mut SocketProtocol,
        asked: &mpsc::UnboundedSender<Heard>,
    ) -> Result<(), String> {
        // Nothing below puts the address into a message: it carries the access token.
        let address = client
            .socket_address_with_token()
            .map_err(|error| error.to_string())?;
        let socket =
            WebSocket::new(&address).map_err(|_| "opening it: the browser would not".to_owned())?;
        let (hears, mut heard) = mpsc::unbounded();
        let said = {
            let hears = hears.clone();
            Closure::<dyn FnMut(MessageEvent)>::new(move |message: MessageEvent| {
                if let Some(text) = message.data().as_string() {
                    let _ = hears.unbounded_send(Event::Text(text));
                }
            })
        };
        let tells = |what: fn() -> Event| {
            let hears = hears.clone();
            Closure::<dyn FnMut()>::new(move || {
                let _ = hears.unbounded_send(what());
            })
        };
        let (opened, over) = (tells(|| Event::Open), tells(|| Event::Over));
        socket.set_onmessage(Some(said.as_ref().unchecked_ref()));
        socket.set_onopen(Some(opened.as_ref().unchecked_ref()));
        // A browser says why a socket failed to nobody but its own console.
        socket.set_onclose(Some(over.as_ref().unchecked_ref()));
        socket.set_onerror(Some(over.as_ref().unchecked_ref()));
        let socket = Socket {
            socket,
            _said: said,
            _opened: opened,
            _over: over,
        };
        let Some(Event::Open) = heard.next().await else {
            return Err("opening it: the server would not, or was not there".to_owned());
        };
        protocol.opened();
        // Every time it opens: a server that was restarted has forgotten.
        client
            .announce_remote_control()
            .await
            .map_err(|error| format!("saying what this client can be asked: {error}"))?;

        let send = |text: String| {
            let sent = socket.socket.send_with_str(&text);
            sent.map_err(|_| "the browser would not send on it".to_owned())
        };
        loop {
            if asked.is_closed() {
                return Ok(());
            }
            // Wait for the server, but no longer than until the next sign of life is due.
            let frame = match protocol.next_deadline() {
                Some(due) => {
                    let left = due.saturating_duration_since(Instant::now());
                    let waited = Box::pin(network::sleep(left));
                    match futures::future::select(heard.next(), waited).await {
                        Either::Left((frame, _)) => frame,
                        Either::Right(_) => {
                            for text in protocol.poll(Instant::now()) {
                                send(text)?;
                            }
                            continue;
                        }
                    }
                }
                None => heard.next().await,
            };
            let text = match frame {
                Some(Event::Text(text)) => text,
                Some(Event::Open) => continue,
                Some(Event::Over) | None => return Err("the server closed it".to_owned()),
            };
            let received = protocol.received(&text, Instant::now());
            for reply in received.replies {
                send(reply)?;
            }
            let command = received.message.as_ref().and_then(Heard::read);
            if let Some(command) = command
                && asked.unbounded_send(command).is_err()
            {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Heard;
    use jellyfin::Incoming;
    use tokio::{io::AsyncWriteExt as _, net::TcpListener};

    #[test]
    fn word_of_a_change_is_heard_whatever_it_says_changed() {
        let said = |kind: &str| {
            Heard::read(&Incoming {
                kind: kind.to_owned(),
                data: serde_json::json!({ "ItemsAdded": ["a"] }),
            })
        };
        assert!(matches!(said("LibraryChanged"), Some(Heard::Changed)));
        assert!(matches!(said("UserDataChanged"), Some(Heard::Changed)));
        // What the server says to whoever looks after it is nothing to the screens.
        assert!(said("ScheduledTaskEnded").is_none());
    }

    /// A server that does not speak TLS, asked over `wss`. The answer has to be an error and
    /// not a panic: TLS for the socket is set up apart from TLS for everything else, and a
    /// wrong setup shows the first time a secure socket is opened.
    #[test]
    fn a_secure_socket_to_something_that_is_not_one_is_an_error() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            tokio::spawn(async move {
                while let Ok((mut stream, _)) = listener.accept().await {
                    let _ = stream.write_all(b"this is not TLS\r\n").await;
                }
            });
            let opened =
                tokio_tungstenite::connect_async(format!("wss://127.0.0.1:{port}/socket")).await;
            assert!(opened.is_err());
        });
    }
}
