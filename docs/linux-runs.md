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
