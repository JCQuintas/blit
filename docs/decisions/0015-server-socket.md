# 0015: The server's WebSocket

Status: accepted (2026-12-04). Implements the protocol half of plan §5.4. The half that owns a
real socket in the app is not written yet.

## Context

A Jellyfin server pushes things to its clients over a WebSocket: remote control, "this item
changed", and later the commands that keep viewers in sync. The OpenAPI spec has the messages
(`MessageType`, `MessageId`, `Data`, and the type names in `SessionMessageType`) but not the
socket itself, which is no REST path.

Asked of a real 12.4.0 server with a hand-made handshake:

- The socket is at `/socket`.
- The `Authorization` header lets a client in. So does the token as `ApiKey` in the address,
  which is all a browser can do. The old `api_key` and no credentials get 403.
- The first message is `{"MessageType":"ForceKeepAlive","Data":60}`: how many seconds the server
  waits for a sign of life.

## Decision

- **No I/O in the `jellyfin` crate for this either** (`src/socket.rs`), so one implementation
  serves a desktop socket and a browser's. Three parts:
  - `Jellyfin::socket_request` gives the address and the header. The token stays out of the
    address on desktop (plan §5.6).
  - `SocketProtocol` is what one connection needs: it answers `ForceKeepAlive` at once and then
    asks for a keep-alive every half of the server's time, as the web client does; it hands
    every other message on; and after a drop it says how long to wait before trying again, one
    second at first, doubling to a minute, starting over once an attempt succeeds. Callers pass
    the time in, as with the playback session (ADR 0008).
  - `SocketHandlers` is the registry the plan asks for: anyone registers for a `MessageType`
    and gets its `Data`. A kind nobody asked for is reported to the caller, not treated as an
    error, so a newer server's messages do no harm.
- **`Data` stays untyped for now.** Each consumer decodes what it registers for. Typed payloads
  come with the first consumers (remote control, cache invalidation), from the spec's schemas.

## Verified

- Unit tests for the keep-alive pace, the hand-over of messages, unreadable input, the back-off
  and the registry.
- Live, against the 12.4.0 server (`tests/live.rs`): the header is accepted, the keep-alive
  exchange happens, and after an item is played and stopped through the API the server pushes a
  `UserDataChanged` naming that item. Three runs in a row.

## Not done

- (Done since for the desktop, ADR 0022.) The app opens no socket yet. That needs a WebSocket
  client in `app` (native) and in the web entry point, driving `SocketProtocol`; the retry
  timing above has only run in unit tests.
- The address with `ApiKey` for browsers.
- (Done since, ADR 0022.) Telling the server what this client can be asked to do
  (`POST /Sessions/Capabilities/Full` in the spec). What exactly the server needs before it offers a client as a remote-control target
  has not been looked into.
