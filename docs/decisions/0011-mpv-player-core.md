# 0011: The mpv player core

Status: accepted (2026-12-02). Implements D2 and the `player-mpv` part of plan §4.3, §5.1 and §9,
without video output: surfaces come next, per platform (ADRs 0002, 0005, 0006).

## Context

`player-mpv` puts libmpv behind the `Player` trait. The Step 0 spike used a small hand-written
binding and noted that the product should use a maintained one. This record covers the binding
choice and what was learned about mpv while building and testing the core.

## Decision

- **The binding stays hand-written** (`src/ffi.rs`, the only file with `unsafe`). It declares the
  fourteen functions and three structs the crate uses, read from `mpv/client.h`; all of them are
  unchanged within client API 2. A binding crate would add a code generator or a version check
  that has to be kept in step with mpv, for an interface this small and this stable. Everything
  above `ffi.rs` is safe Rust, and no mpv type leaves the crate.
- **Linking** uses the system's libmpv. `build.rs` asks pkg-config only for the library
  directory, which also works with Homebrew's mpv.
- **Events come from one thread.** A dedicated thread waits for mpv's events, turns them into
  `PlayerEvent`s and calls the function given at construction. That function should hand the
  event over and return. Errors from calls that cannot return one (`set_paused`, `seek`, ...)
  are queued and delivered by the same thread, as `PlayerEvent::Error`.
- **`snapshot` never asks mpv.** The event thread stores every position mpv announces together
  with the instant it arrived; `snapshot` returns that. Position *events* are limited to four a
  second, and one is sent at once after a seek.
- **Per-file settings travel with `loadfile`**: start position, tracks, no video for audio
  items, and the request headers. `loadfile` gained an argument in mpv 0.38, so the argument
  list depends on the client API version found at run time.
- **Startup options** on top of libmpv's embedding defaults: no video output until a surface is
  attached, `ytdl=no` (an address is never handed to an external downloader), and
  `prefetch-playlist=yes` (the appended item is opened ahead of time).
- **`Player::append` holds one item**, via mpv's playlist: appending clears the rest of the
  playlist first, and `clear_appended` (added to the trait with this work) does only that.

## Learned from mpv, and pinned by tests

- **Read the track list in one piece.** Reading `track-list/N/...` field by field while mpv
  switched audio tracks produced a list with two tracks selected, about once in six runs. The
  whole `track-list` property read as a string is JSON and consistent.
- **An option named twice in `loadfile`'s option list keeps only the last.** Two
  `http-header-fields-append` entries sent one header. All headers therefore go into one
  `http-header-fields` value: a comma-separated list in which a comma inside an item is written
  `\,` and nothing else is special (`get_nextsep` in mpv's `options/m_option.c`). A header ending
  in a backslash, or containing a control character, cannot be written that way and is refused.
- **Headers do not leak into the next file.** A file loaded without headers after one loaded
  with them is requested without them.
- **The ahead-of-time open of an appended file ignores that file's own options**, so its first
  request carries no headers. If the server refuses it, mpv opens the file again when its turn
  comes, with the headers, and it plays; only the gapless change is lost. Jellyfin 12.4 does not
  ask for credentials on stream addresses (ADR 0010), so today nothing is lost. Setting headers
  for the whole player instead would keep the gapless change against a server that does ask,
  at the price of sending them with everything mpv fetches; not done.
- **mpv seeks exactly for absolute seeks by default.** `seek` still says `absolute+exact`, so it
  does not depend on that default.

## Testing

`crates/player-mpv/tests/playback.rs`: 22 tests on two checked-in clips (`tests/media`, 24 kB and
8 kB, made by `make.sh`), with no sound and no picture, in real time (about four seconds in
all). They cover loading, tracks, end of file, pause, exact seek, playback rate (the second half
of the plan's §5.7 seam test), track switching, start position, gapless append, taking an
appended item back, replacing it, errors, an external subtitle file, and request headers against
a local server. In its final form the suite ran 20 times in a row without a failure.

## Not done, not verified

- Video output was not part of this step. macOS followed in ADR 0013; elsewhere
  `attach_surface` returns an error.
- The tests ran on macOS with mpv 0.42 (client API 2.6) and, in a container, on Ubuntu 24.04 with
  its own libmpv (client API 2.2, which takes the older `loadfile` form): 22 of 22 on both.
  Windows has not linked this crate.
- `Buffering` is wired to mpv's `paused-for-cache` but no test stalls a stream to see it.
- (Done since, 2026-12-04.) mpv's warnings and errors go to the `log` facade under the target
  `mpv`, and the app prints them. mpv names the address when a load fails, and the address of a
  converted stream carries the access token, so the query of every address is cut before the
  text is logged. A test loads an unreachable address with a token-like query on real mpv and
  finds the complaint in the log without the token; with the cut removed, it fails.
- Audio device choice and volume normalisation. (Passthrough done since: ADR 0045.)
- CI installs libmpv on Linux and macOS and leaves this crate out on Windows. The workflow has
  not run: the repository has no remote yet.
