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
