//! The server's socket, kept open on the network threads, and what arrives on it that asks
//! something of this program.

use futures::{SinkExt as _, StreamExt as _, channel::mpsc};
use jellyfin::{Jellyfin, RemoteCommand, SocketProtocol};
use std::{sync::Arc, time::Instant};
use tokio_tungstenite::tungstenite::{
    Message,
    client::IntoClientRequest as _,
    http::{HeaderName, HeaderValue},
};

/// Keeps a socket to the server open for as long as anyone listens on the other end of
/// `asked`, opening it again when it drops, and passes on what other clients ask for.
pub(crate) async fn listen(client: Arc<Jellyfin>, asked: mpsc::UnboundedSender<RemoteCommand>) {
    let mut protocol = SocketProtocol::new();
    while !asked.is_closed() {
        if let Err(problem) = connection(&client, &mut protocol, &asked).await {
            log::warn!("the server's socket, which remote control comes over, is down: {problem}");
        }
        // Longer after every failure in a row.
        tokio::time::sleep(protocol.closed()).await;
    }
}

/// One life of the socket. Returns when it ends, with the reason unless nobody listens any more.
async fn connection(
    client: &Jellyfin,
    protocol: &mut SocketProtocol,
    asked: &mpsc::UnboundedSender<RemoteCommand>,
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
        let command = received.message.as_ref().and_then(RemoteCommand::read);
        if let Some(command) = command
            && asked.unbounded_send(command).is_err()
        {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::{io::AsyncWriteExt as _, net::TcpListener};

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
