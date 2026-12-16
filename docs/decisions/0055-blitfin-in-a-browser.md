# 0055: Blitfin in a browser

Status: accepted (2026-12-16). Plan §5.6, built, with what differs from it said below.
`docs/web.md` is the guide to building, handing out and using the page.

## Decision

- **The page loads Blitfin's own program.** There is no `web/` crate (plan §3): with the
  target `wasm32-unknown-unknown`, `crates/blitfin`'s `main` reads from the page's address
  what a command line would say (`?server=…&user=…&item=…`; never a password), and
  everything after that is the code the desktop runs. `web/` holds what is not Rust: the
  page, its build script, hls.js (by npm) and the browser tests. Blit has no page: a page is
  given no files by their paths.
- **`crates/player-html` is the player**, over a `<video>` element it makes and puts first
  in the page, under the window's canvas, which is transparent as on Linux (ADR 0017).
  - It reads a conversion's HLS itself where the browser says it can (Safari; Chromium 159
    too, as seen), else through hls.js if the page loaded it (the global `Hls`), else it
    says it takes no conversions.
  - What it takes is asked of the browser, format by format (`canPlayType`, and
    `MediaSource.isTypeSupported` for what hls.js is to feed).
  - Subtitles are WebVTT files beside the video (`<track>`). It holds the browser to the one
    that was picked: a browser turns tracks on by itself, by the system's setting for
    captions. While the window's controls show, their lines are moved up over them
    (`VTTCue.line`): a browser draws them over the video, and knows nothing of the canvas.
  - The next item is opened when the one before it ends: with a gap.
  - It sends no headers, which an element cannot. The server's addresses for streams need
    none: they are open, or carry the token themselves.
- **A player can say that it picks no tracks inside a file**
  (`PlayerCapabilities::picks_no_tracks`): it plays the first audio there and shows none of
  the subtitles. So a browser's.
  - The server is told as its own web client tells it: a condition on the audio of videos,
    `IsSecondaryAudio` equals `false`. Seen on 12.4.0: asked for a file's second audio, it
    then answers with a conversion that has it (`TranscodeReasons=SecondaryAudioNotSupported`),
    and without the condition with the file as it is, which a browser would play with the
    first.
  - The tracks the client counts for such a player are what it finds: the first audio, and
    the subtitle files. Subtitles of text inside the file come as such files anyway, since
    files are all the player says it reads; ones that are pictures are offered as for a
    conversion (ADR 0049), and asking for one makes it one
    (`TranscodeReasons=SubtitleCodecNotSupported`).
  - Blitfin offers the other audio of a file played as it is as it does a conversion's
    (ADR 0042), and what was picked for a series (ADR 0041) is asked for the same way.
- **Two seams in Blitfin** keep the rest free of the difference: `network.rs`, what runs
  requests (tokio's runtime on the desktop; the page's own loop in a browser, where a
  request is the browser's `fetch`), and `kept.rs`, where settings, tokens and pictures are
  kept. The server's socket has a second form over the browser's `WebSocket`, with the token
  in its address as `ApiKey`: a page sets no headers on a socket.
- **Settings and tokens are kept in the page's `localStorage`**, under `blitfin.` and
  `blitfin.secret.`. The plan said IndexedDB. Both belong to the page's address and are
  read by any script there; `localStorage` answers at once, which the storage traits'
  callers at the start want, and what is kept is a few short texts. What follows for where
  to hand the page out is in `docs/web.md`.
- **Pictures are left to the browser's own cache.** The plan said a cache of the page's
  (IndexedDB or the Cache API). The server says of every picture that it may be kept for a
  year and never changes (`Cache-Control: public, max-age=31536000, immutable`; its address
  has the picture's tag in it), so the browser keeps them, and a second cache would keep
  them twice.
- **The system's part** (`crates/platform`): the display is kept on by a screen wake lock,
  media keys and what plays go through the media session. Both by name at run time
  (`js_sys::Reflect`): `web-sys` has them only behind its switch for unstable interfaces.
- **The window's part** (`crates/app`): one font is given to the window (IBM Plex Sans,
  under the Open Font License, beside its licence in `crates/app/fonts`): a page has no
  system fonts to ask for. Time is `web_time`'s (`std`'s clock panics there). Controllers
  are asked every 16 ms from the window's own loop (`gilrs` over the browser's Gamepad
  interface) in place of a thread. Full screen is the page's
  (`documentElement.requestFullscreen()`): GPUI's own would take the canvas alone and leave
  the video behind.
- **The build** (`web/build.sh`) is `cargo build` with a profile for size (`web`: optimized
  for size, one unit, link-time optimization) and `wasm-bindgen --target web`, into
  `target/web`. `wasm-bindgen` is held to 0.2.129 in `crates/blitfin/Cargo.toml`, the
  version of the tool at hand: crate and tool have to be the same.
- **Tests**: `web/smoke.mjs` is the plan's smoke test (sign in, open a library, play a
  conversion, time moves) and `web/look.mjs` a driver for looking, with a pretend
  controller. CI builds the page and fails where it is over its size
  (`BLITFIN_WEB_BUDGET`); it does not run the smoke test, which takes a Jellyfin server
  with media, as the live tests do (`CLAUDE.md`).

## What was seen

On this Mac, 2026-12-16, in the browsers Playwright brings, without windows, against the
test server (12.4.0):

| | Chromium 159 | Firefox 159 | WebKit 27.2 |
| --- | --- | --- | --- |
| drawn with | WebGPU | WebGL 2 (this Firefox says WebGPU is blocked) | WebGPU |
| signing in, home with its pictures | yes | yes | yes |
| an MP4 as it is, from where it was left, subtitles on | yes | yes | yes |
| a Matroska episode, converted | the browser's own HLS | hls.js | the browser's own HLS |

In Chromium also: the second audio picked from the list (asked for with
`AudioStreamIndex=2`), subtitles that are pictures (`SubtitleStreamIndex=5`), a limit of
1 Mbit/s on the 1080p film (converted to 960x540, on from where it was), a step forward,
pause, full screen (the page's whole element), the media session (playing, paused, the
title), the server's socket (open, messages both ways), leaving the player (the element is
gone), and a pretend controller of the standard layout: down, accept, start. In WebKit also
signing out: the token is gone from the page's storage and the socket closed. No error in
any page's console.

The page is 4.57 MB gzipped: the program 14.0 MB as it is and 4.35 MB gzipped, what starts
it 27 kB, hls.js 190 kB, built in three and a quarter minutes. The spike's page, a bar of
controls and nothing else, was 2.99 MB. CI is to fail above 6 MB, which a doubling would
reach and a new screen would not. `web/smoke.mjs` passes against it in all three browsers:
signing in, a library of 120 items, the episode converted and moving.

## Not done, and not seen

- **Styled subtitles (ASS)** come as plain text: the server makes WebVTT of them. The plan
  names a libass built for the web as the other way; it is a library to bring along.
- **Audio inside a file is never switched in the browser**, though Safari could
  (`audioTracks`): one way for all of them, at the cost of a conversion.
- **No gapless change of items**, no picture cache of the page's own, nothing kept for
  being offline, and the tab's title stays "Blitfin".
- **The wake lock is not asked for again** after the page was hidden, when the browser lets
  go of it.
- **Not seen**: Safari, Firefox and Chrome themselves in this round, by hand; any phone;
  sound (no browser here had a window or a device); the display kept on; a media key; a
  real controller; signing in with a code; a file with two audio tracks that a browser
  plays as it is (none among the fixtures: the server's side of it is in the live tests,
  the client's in unit tests); a server behind `https`. `docs/qa-checklist.md` has them.
- **Not measured**: the page against Jellyfin's own web client (plan §6.7).
