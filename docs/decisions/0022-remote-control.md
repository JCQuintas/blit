# 0022: Remote control

Status: accepted (2026-12-04). Plan §6.4: other clients can tell Blitfin what to do.

## Decision

- **The client says what it can be asked** (`Jellyfin::announce_remote_control`,
  `POST /Sessions/Capabilities/Full`): it plays video, supports media control, and takes the
  general commands `VolumeUp`, `VolumeDown`, `Mute`, `Unmute`, `ToggleMute`, `SetVolume` and
  `ToggleFullscreen`. A 12.4.0 server then lists the session with `SupportsRemoteControl`.
  (Since ADR 0043 also `SetAudioStreamIndex` and `SetSubtitleStreamIndex`.)
- **What is asked is read into one type** (`jellyfin::RemoteCommand::read`, from the socket's
  `Playstate`, `GeneralCommand` and `Play` messages): pause, unpause, toggle, stop, seek, next,
  previous, the volume and mute commands, full screen, and a request to play items. Anything
  else reads as nothing. The reader is written by hand against the spec's `PlaystateRequest`,
  `GeneralCommand` and `PlayRequest`; those are not reachable from any operation, so the code
  generator does not emit them.
- **Blitfin keeps the socket open on its network threads** (`crates/blitfin/src/remote.rs`),
  with tokio-tungstenite driving the `SocketProtocol` of ADR 0015: it answers the server's
  keep-alive, opens the socket again after it drops (waiting longer after each failure in a
  row), and announces itself each time it opens. Commands go to the window over a channel.
- **Commands for playback go the same way as the user's own**: into the session as
  `PlaybackCommand`s, marked `CommandSource::RemoteSession` (`PlayerView::request`). The window
  itself answers full screen, stop (back to the grid) and play (the item is looked up by id and
  played from where the other client said, replacing what plays).
- **Secure sockets trust what the system trusts** (`rustls-tls-native-roots`). This is set up
  apart from the HTTP client's TLS.

## Verified

- A live test (`crates/jellyfin/tests/live.rs`) has a second signed-in client send pause,
  play/pause, seek, set volume, toggle mute and play through a real 12.4.0 server; the first
  reads each off its socket as it was meant, and the server lists it as controllable with its
  commands.
- Blitfin on macOS, with a script as the other client going through the server:

| Asked | Result |
|---|---|
| play the 1080p clip from 20 s, while the grid shows | it plays; the server shows it as playing |
| seek to 40 s, volume 40, pause | paused, volume 0.40, at 40.83 s |
| play the long clip from 100 s; volume 40, volume up, toggle mute, play/pause | paused, volume 0.45, muted, at 102.75 s |
| play one thing, then another | the second replaces the first; the server shows the second |
| stop | back at the grid; the server shows nothing playing |

- Tests: every command's reading, including what is refused; requests from outside reach the
  player like the user's own; opening a secure socket to something that does not speak TLS is
  an error and not a panic.

## Not done, not verified

- **No real secure socket was opened**: the test server speaks plain HTTP. Only the failing
  case was run.
- **No real second client** (Jellyfin's web or mobile app) was used, only the server's own
  endpoints from a script and from the live test.
- One item at a time: the other items of a play request, and "play next" or "play last" while
  something plays, are dropped with a warning. That needs a queue that outlives a player view.
  (Not so since ADR 0044: the whole list plays, and what is sent to play next or last is
  added to what plays.)
- `Rewind`, `FastForward`, shuffles and mixes, messages to display, track selection, and
  everything that moves around the UI (`MoveUp`, `Select`, `GoHome`) are not taken. (Tracks
  since ADR 0043; the steps, the keys that move around, text and messages since ADR 0047.)
- Next and previous reach the session, which has one item. (Since ADR 0044 it has all
  that was sent.)
- The reconnecting was not exercised against a server that goes away; its timing is unit-tested
  (ADR 0015).
- Full screen was not asked for in the real runs.
- Run on Linux since (`docs/linux-runs.md`).
