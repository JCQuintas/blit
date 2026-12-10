# What was run on Linux

The programs are built and tried on macOS as they are written. Now and then the whole tree is
taken to Linux and run there. This file says when and what, so that a decision record need not
repeat it.

How: a throwaway Arch container (mpv 0.42.0, the pinned Rust) on a machine with an NVIDIA card,
a headless sway as the compositor, the programs driven by their scripted check. Blitfin reaches
the development Mac's test server through an SSH tunnel for the length of a run. The container,
its image and its directory are removed afterwards. Only Wayland under sway; see
`docs/qa-checklist.md` for what that leaves.

## 2026-12-04, at `389ad3b` (the grid)

Recorded in `docs/decisions/0021-browsing.md`: format, lint, 147 tests and the build clean;
Blit's controls and keys; Blitfin's grid, playing from it and coming back.

## 2026-12-04, at `4dbee8b` (signing out)

Format, lint and the build clean, and 175 tests pass, at `1712a03`; the one commit after it was
built and run but its tests were not rerun there.

| Run | Result |
|---|---|
| Blitfin with nothing known | the empty form |
| address, name, a wrong password, then the right one, typed by the script | home |
| start again | home, on the kept sign-in |
| down to the libraries, into Shows, the series, the first season | `Home › Shows › Spike Show › Season 1`, two episodes |
| play the first episode, step forward, wait | the second follows (`item 2/2`) |
| `w f` on a movie, twice | both marks on, then both off |
| ctrl-shift-o | the form, with the address and the name |
| sign in again; a script on the Mac plays the 1080p clip from 20 s, seeks to 40 s, sets the volume to 40, pauses | paused at 40.83 s, volume 0.40; the server lists the session as controllable |
| Blit on a file with two audio tracks and subtitles, `a s` | `Tone B (por)`, subtitles `eng` |

One thing learned about the method: files copied to the container with their own timestamps
are taken for unchanged by cargo when a build there finished after they were last edited. The
changed crates have to be touched before building again.

## 2026-12-10, at `0a53130` (the order of a library)

Format, lint and the build clean; 182 tests pass (the ones that need the Jellyfin server skip
themselves there: only the scripted runs below reach it).

| Run | Result |
|---|---|
| Blit on the file with subtitles, `s` | subtitles `eng`, 203 frames; in the picture the line sits above the control bar |
| Blitfin, signed in by its arguments, then again on the kept sign-in | home with "Next up", "Latest in Movies", "Latest in Shows" and the libraries; the first card selected |
| `/`, "long" typed | one result, the long clip |
| into Movies | `order=name`, "Spike 4K HDR10" first |
| `o` | `order=added`, "Spike Long 480p" first |
| a new run, into Movies | still `order=added`; the settings file says `added` |
| `o` three times more | `order=name`; the settings file says `name` |
| the long clip left half-watched, then enter on it | 96.46 s after about three seconds |
| shift-enter on it | 2.88 s |
| Blitfin at log level `info` | "the picture cache holds 79840 bytes", which is what its 8 files add up to |

Keeping the display on while something plays (ADR 0030) is not built for Linux, so there was
nothing to run for it.

The same day, the tree that became the next commit (the page about one item, ADR 0031), in the
same container: format, lint and the build clean, 185 tests pass.

| Run | Result |
|---|---|
| the long clip left at 90 s; `i` on it at home | its page: `2026 · 6 min · PG · ★ 7.2 · Test pattern, Slow`, `With Linus Example (The Bars)`, "left off at 1:30 · enter goes on from there · shift-enter starts it over" |
| enter there | 93.08 s after about three seconds |
| shift-enter there | 3.04 s |
| search for the show, alt-enter, then enter | its page ("enter opens it"), then its two seasons |
| a movie's page, down to the card under "More like this", `i` | that movie's page, one level further |

## 2026-12-10, at `531047b` (subtitle files)

A new container on the same host (Arch, mpv 0.42.0, headless sway, the NVIDIA card). Format,
lint and the build clean; 190 tests pass, among them the ones that drive real mpv: subtitle
files added one after the other in the order asked, one of them switched to, a missing one
said so without ending playback.

| Run | Result |
|---|---|
| into Movies | `shown=everything`, three items |
| `u` | `shown=unwatched`, three items (nothing there is watched) |
| `u` again | `shown=favourites`, none |
| the long clip, which has two subtitle files | `English - SUBRIP - External (eng)` on from the start; in the picture "Second 90" sits above the control bar |
| `s`, three runs | `Portuguese - SUBRIP - External (por)` each time |
| `s s` pressed together | no subtitles |
| `s s s` pressed together | English again |
| "Next up" on home, enter | the second episode as `item 2/2`: its season came along |

The same day, the tree that became the next commit (choosing the quality, ADR 0032), in the
same container: format, lint and the build clean, 192 tests pass. On the 1080p clip, keys
pressed halfway through the run:

| Run | Keys | Quality | Delivered | Position at the end |
|---|---|---|---|---|
| 6 s | none | Original | as it is | 5.27 s |
| 10 s | `q` | 20 Mbps | as it is | 9.03 s |
| 14 s | `q q` | 8 Mbps | as it is | 13.03 s |
| 14 s | `q` five times | 1 Mbps | converted | 11.99 s |
| 12 s, `--max-bitrate 2500000` | `q` | 2 Mbps | converted | 8.52 s |

The container, its image and the scratch directory were removed afterwards.

## 2026-12-10, at `bb0b3c3` (what follows, tracks, quality kept)

A new container on the same host (Arch, mpv 0.42.0, headless sway, the NVIDIA card), the
Mac's test server reached through a tunnel. Format, lint and the build clean; 202 tests
pass. The server as it makes a user unless said, and reset between the groups:

| Run | Result |
|---|---|
| S01E01 by a search, looked at 14 s in | `item 1/4`, the card over the picture: "Next in 7 s", "Spike Show S01E02", both buttons |
| escape with the card up | `item 1/1`, no card, still playing at 15.21 s |
| `n` with the card up | `item 2/4` at 2.88 s |
| S01E02 by a search, left to run out | S02E01 as `item 3/4`: the next season follows |
| S02E01, then `p` | S01E02 as `item 2/4` |
| the 1080p clip, `q q` | 8 Mbps; the next run starts at 8 Mbps; four more `q`, and the run after starts at Original |
| S02E01, nothing pressed | English audio, no subtitles |
| S02E01, `a`, `s`, then `n` | S02E02 with Portuguese audio and English subtitles |
| the same, S02E01 left to run out | S02E02 with the same at 3.46 s |
| S02E01, `a` and `s`; then again with nothing pressed | the server's pick for it becomes (2, 3), and the second run starts with Portuguese audio and English subtitles |
| a user who prefers Portuguese audio and always wants Portuguese subtitles, S02E01 | both Portuguese; "Linha 10" in the picture |
| that user, `s` to none, then `n` | S02E02 with Portuguese audio and no subtitles |

The first time, the run that leaves S02E01 to run out came straight after the one with `n`
and gave English audio and Portuguese subtitles: the server had kept the first run's choice
for S02E01, the keys moved on from there, and that is what was carried. Run again with the
server reset, it gave the row above.

The same day and container, the tree that became the next commit (seek-bar pictures,
ADR 0033): format, lint and the build clean, 208 tests pass. The window is 1920x1080 there,
and the pointer was put on the seek bar by `point:<x>,-34`:

| Run | Result |
|---|---|
| the long clip, `point:960,-34` | `pointed="3:12 with its picture"`; in the picture one frame of the clip above "3:12", the one stamped 00:03:10 |
| `point:130,-34` | `0:04 with its picture` |
| `point:-270,-34` | `5:48 with its picture`, the picture's right edge at the bar's end |
| S02E01, `point:960,-34` | `0:10 with its picture`: the second of its two |
| the long clip at 100 kbps, converted | `3:12 with its picture` |
| `point:960,-34`, then `point:960,300` | nothing pointed at, no picture |

The container, its image and the scratch directory were removed afterwards.

## 2026-12-10, after `d0f5213` (game controllers)

ADR 0035, the tree that became the commit after that one. The same host, a fresh Arch container (kernel package 7.3.8, QEMU 11.1.4,
python-evdev). Format, lint and the build clean, 227 tests pass; `libudev` is what the build
needs beyond what it needed before. Built without debugging information and incremental
files: with them the build filled that host's disk, which had 17 GB free.

The host runs a game session that takes every controller for its own, so none was made
there. A virtual machine inside the container (KVM, the container's files as its own, the
container's kernel) had them instead: made through `/dev/uinput` of that kernel by a script,
each with the name, the numbers and the codes its Linux driver gives the real one. What
`cargo run -p app --example pads` printed, against what was pressed:

| Run | Result |
|---|---|
| Xbox 360, DualSense, Switch Pro, a Logitech F310 on "D", one no list knows: each plugged in while it listened, every button, the D-pad and both sticks | 24 of 24 presses right for each, of the right kind; four told apart by SDL's list, the last by the driver's codes |
| the Xbox one there before the program started | 24 of 24 |
| both again with udev running in the machine | the same |
| the Xbox one with `BLIT_PAD_ACCEPT=east` | A goes back, B accepts |
| the unknown one with a line of its own in `SDL_GAMECONTROLLERCONFIG` that changes A and B | told apart by SDL's list, A and B changed |

Without udev the reader's library also listed the machine's mouse as a controller; nothing
came from it.

Blitfin in a window in that machine (sway without a screen, drawn by the processor, no
keyboard on the seat, 1280x720), against the test server through a tunnel:

| Run | Result |
|---|---|
| the Xbox one: `RT`, D-pad left, `A`, `RB`, `Y`, first try | the program ended at the first press: "cannot update Root while it is already being updated" |
| the same after the fix | `at="Home › Stacks › Cobalt Lines (1961)"`, the page reading "A plays it", the line "A open  Menu more  B back" |
| the DualSense: `R2`, D-pad left, cross, options, D-pad down | the list of what else, on its second row; the line "✕ pick  ○ close" |

The host's own controllers stayed one, before and after. The container, its image and the
scratch directory were removed afterwards.
