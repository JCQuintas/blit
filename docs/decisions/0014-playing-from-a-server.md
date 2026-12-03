# 0014: Playing from a Jellyfin server in the app, and the network bridge

Status: accepted (2026-12-02). Connects the Jellyfin client (ADRs 0009, 0010), the playback
session (0008) and the mpv player (0011, 0013) in the `app` crate. Implements the "tokio bridge"
of plan Step 2 and D5.

## Decision

- **The app owns a small tokio runtime; nothing else knows tokio.** The HTTP client needs one
  and GPUI's executors are not one. `app::server::Network` runs a request on two network threads
  and returns a future that any executor can await, so UI code awaits network results from
  GPUI tasks. `jellyfin` and the other shared crates stay free of tokio.
- **Players say what they can take.** `Player::capabilities` is the query the plan asks for
  (§5.5): the app reads it from the player and gives it to playback negotiation. For mpv:
  any file as it is; conversions as HLS with MP4 segments, listing H.264, HEVC, AV1 and VP9 for
  video and AAC, AC-3, E-AC-3, Opus, FLAC and MP3 for audio. Listed codecs can be passed through
  untouched; the first of each list is what the server encodes to, so H.264 and AAC lead. No
  converted audio for music yet.
- **The session asks, the app answers.** On `SourceNeeded` the app negotiates with the server on
  the network threads and calls `provide_source` with the address and the `Authorization` header.
  This is the path ADR 0008 designed; it had only run against the fake player before.
- **The server is told what plays.** `player::reporting::ReportSchedule` decides when from the
  session's state alone (start, every ten seconds, at once on pause and resume, the end with
  the last position seen); it does no I/O and its timing is unit-tested. The app sends what is
  due through the `jellyfin` crate, without waiting for the answer, and a failure is only noted.
  On quitting it sends the end and waits up to three seconds for it.
- **For now the app is told what to play on the command line**:
  `blitfin --server <address> --user <name> [--item <part of its name>] [--max-bitrate <bits/s>]`.
  The password comes from the environment variable `BLITFIN_PASSWORD`, not from an argument,
  which every other program on the machine could read. Sign-in and browsing screens replace this.

## Verified

Against the disposable 12.4.0 server, on macOS, with the scripted check:

- Both clips play as they are: 1080p H.264 at 5.30 s with 165 frames after 6 s, 4K HDR10 HEVC at
  5.50 s with 139 frames.
- With `--max-bitrate 2000000` the server converts and the HLS stream plays: 10.06 s and 304
  frames after 12 s, and the window says so.
- A wrong password, an unknown item and an unreachable server each end with a message that says
  which it was, and exit code 1.
- The whole workspace, this app included, also builds, lints and passes its tests on Ubuntu 24.04
  in a container (no window was opened there).
- Playback starts where the user left off. The app starts an item at the position the server
  gives for it, and the session knows that position before the player reports anything, so no
  early report says "at the beginning". With a six-minute clip (the server keeps a place only for
  items of 300 seconds or more, stopped between 5 % and 90 %): played 26 s and quit at 24.92 s,
  the server then gave 24.92 s, and the next run began there. The same held for a converted
  stream, where the picture's own timecode matched the position.
- Each installation has its own device id: random, made up on first use and kept in the settings
  directory. Run as two installations at once, the app got two ids and both kept reporting; one
  installation kept its id from run to run.
- Reports arrive: asked through `GET /Sessions` while the app played, the server named the item,
  a position that kept up, and the play method; after the app quit it showed nothing playing.
  The three calls are also checked one by one in `crates/jellyfin/tests/live.rs`.

## Not done

- No stored token: every start signs in with the password. A second sign-in from the same device
  id makes the 12.4.0 server drop that device's earlier token (tried: the first token then
  answers 401), so two running copies of one installation still sign the first one out. Reusing
  a stored token instead of signing in again ends that; it belongs with the sign-in screen and
  the store of servers and users.
- No report on a seek (the next periodic one covers it within ten seconds), none while paused,
  and no keep-alive for a paused conversion.
- Whether the end report makes the server stop a running conversion was not observed.
- Only video items; only the first match by name.
