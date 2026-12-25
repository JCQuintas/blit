# What was run on Linux

The programs are built and tried on macOS as they are written. Now and then the whole tree is
taken to Linux and run there. This file says when and what, so that a decision record need not
repeat it.

How: a throwaway Arch container (mpv 0.42.0, the pinned Rust) on a machine with an NVIDIA card,
a headless sway as the compositor, the programs driven by their scripted check. Blitfin reaches
the development Mac's test server through an SSH tunnel for the length of a run. The container,
its image and its directory are removed afterwards. Only Wayland under sway; see
`docs/qa-checklist.md` for what that leaves.

## 2026-12-04, at `c7c51d5` (the grid)

Recorded in `docs/decisions/0021-browsing.md`: format, lint, 147 tests and the build clean;
Blit's controls and keys; Blitfin's grid, playing from it and coming back.

## 2026-12-04, at `7668646` (signing out)

Format, lint and the build clean, and 175 tests pass, at `2cb99b3`; the one commit after it was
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

## 2026-12-10, at `f444deb` (the order of a library)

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

## 2026-12-10, at `6548afa` (subtitle files)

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

## 2026-12-10, at `79929c2` (what follows, tracks, quality kept)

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

## 2026-12-10, after `555dd62` (game controllers)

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

## 2026-12-10, at `578edad` (signing in, a series' tracks, conversions, another client)

ADRs 0038 to 0044. The same host, a fresh Arch container (mpv 0.42.0, sway 1.12, the NVIDIA
card, 1920x1080), the Mac's test server reached through a tunnel. Built without debugging
information, on half the cores. Format, lint and the build clean; 251 tests pass (those that
need the server skip themselves there).

Signing in (ADRs 0038, 0039, 0040), each group with settings of its own:

| Run | Result |
|---|---|
| the address typed, `shift-enter`; the test user lets the code in from the Mac | a code shown; Home, 5 libraries |
| the next start | Home, without asking |
| signing out by controller | the form; no token kept |
| by controller: north, a code shown, back | the form again, no code |
| two made-up servers answering in the container | `kept=0 nearby=2 on=0`; in the picture both under "Found on this network" |
| accept on the first; right and enter for the second | its address in the field, each time |
| by controller alone: north on the first found, a code, let in | Home; signed out after, no token kept |
| the network itself asked (a broadcast, twice) | sent without error; nobody answered there |
| the first user, then the second, by name and password | Home as each |
| the next start | the second user |
| `ctrl-shift-s` | the form, `kept=2`, both offered in the picture |
| then enter | Home as the first user, no password asked; the next start is that user |
| by controller: the list, switch user, accept on who is offered | Home as the second user |
| that one signs out | the form, the other offered, one token kept; the next start goes in as the other |
| the other signs out | the form; no token kept |

Tracks (ADRs 0041, 0042), the server reset between the groups:

| Run | Result |
|---|---|
| S02E01, nothing kept | English audio |
| S02E01, `a`; S02E02 after; a movie after | Portuguese; starts in Portuguese; the movie as the server has it |
| S02E01 by controller: the audio list, down, accept; the subtitles' list, down, accept | Portuguese audio, English subtitles |
| S02E02 after; then the subtitles' list, the row for none; S02E01 after | starts with both; none; starts without subtitles, in Portuguese |
| S02E01 at 100 kbps, nothing kept | converted, "English - AAC - Mono - Default" |
| the same, `a` | "Portuguese - AAC - Mono", still converted, playing on |
| S02E02 converted after; then as it is | Portuguese both times |
| the audio list of a conversion, opened by controller | in the picture both rows, the check by the Portuguese one, "A pick  B close" |
| S02E01 converted, by controller: the subtitles' list, down, accept; S02E02 converted after | English subtitles; starts with them |

Another client (ADRs 0043, 0044): a script on the Mac asking the server, Blitfin in the
container:

| Run | Result |
|---|---|
| S02E01 as it is: audio 2, subtitles 4 | the server lists 9 commands; Portuguese audio and subtitles; kept for the series |
| S02E02 converted: audio 1 | English, still converted |
| at home: three sent to play, then next | `2/3`, the second of them |
| a movie plays: one sent last, two next, then next | `2/5`, the first of the two |
| at home: a series as one id | `1/4`, its first episode |

The container, its image and the scratch directory were removed afterwards.

## 2026-12-11, at `188c72b` (sound passed through, skipping, a remote, the system's controls)

ADRs 0045 to 0048. The same host, a fresh Arch container (mpv 0.42.0, sway 1.12, the NVIDIA
card, 1920x1080; D-Bus 1.16.6 and playerctl 2.4.1 for the last part), the Mac's test server
reached through a tunnel. Built without debugging information, on half the cores. Format,
lint and the build clean; 262 tests pass (those that need the server skip themselves there).
This was the first time the Linux half of the system's controls was compiled at all.

Sound passed through (ADR 0045), Blit on a clip with Dolby Digital sound, to no device:

| Run | Result |
|---|---|
| as it is | `passed=false` |
| the audio list, down, enter | `passed=true`, playing on |
| the same by controller: north, down, accept | `passed=true`; the picture's title says "sound passed through" |
| on, then off the same way | `passed=false` |
| Blitfin, a movie with stereo sound, the switch by controller | kept as `1`; nothing to pass, `passed=false` |
| the next start, the audio list open | two rows, in the picture the switch on |
| off by keys | kept as `0` |

Skipping (ADR 0046), through the stand-in that answers for the server's segments:

| Run | Result |
|---|---|
| S02E01, an intro from 1 s to 12 s | `skip="Skip intro"` at 5 s; in the picture the card at the bottom right |
| enter | at 14.5 s after 7 s |
| accept on a controller, then start | skipped, then paused at 12.8 s |
| from home, the card of what is next, credits from 2 s: accept | `2/4` goes on to `3/4` |
| one episode alone, credits from 2 s: accept | it ends; home |
| converted at 100 kbps, enter | at 14 s, still converted |
| a movie with a recap | `skip="Skip recap"` |
| the list of things to do, by controller | "Skip intros by themselves" among the five rows |
| accept on it; S02E01 after, nothing pressed | kept as `1`; at 16 s after 6 s |
| accept on it again; S02E01 after | kept as `0`; the card again |

Another client's remote (ADR 0047), the Mac as the other client, asking the server:

| Run | Result |
|---|---|
| at home: a message for 8 s | on screen at the end, "Dinner", "In five minutes"; the server lists 21 commands |
| at home: down, down, right, select | the movie under the selection plays |
| at home: "go to search", then text | the search open with the text, one result |
| at home: the menu | the list of things to do open |
| a movie from 90 s: on, on, back; a message without a heading | at 112.5 s after 14 s; "Message from Server", "Phone for you" over the picture |
| a movie plays: back | home |
| a movie plays: text | plays on, not muted |
| a movie plays: the menu, then down | plays on, not paused; the volume at 0.95 |

The system's controls (ADR 0048), on a session bus started in the container, asked with
`playerctl` the way a desktop's media keys and panel ask:

| Run | Result |
|---|---|
| no bus in the session, asked to be listed | plays; not listed; nothing fails |
| a scripted run that does not ask | "No players found" |
| the bus in its usual place, not named | `blit.instance<pid>`; identity "Blit"; the file's name and 20 s; "Playing" |
| after it ended | "No players found" |
| `play-pause` | "Paused", and the place stands still; the run ends paused |
| `pause`, `play` | "Paused", "Playing" |
| a place (12 s), a step on (3 s), a step back (5 s) | 12.0 s; 15.9 s a second later; 11.8 s a second after that |
| a place past the end | nothing, as MPRIS has it |
| paused, a step past the end | 20.0 s, the end |
| `stop`, Blit | "Stopped"; nothing loaded |
| two of Blit at once | two entries |
| Blitfin from the card of what is next: `next`, `next`, `previous` | S01E02, S02E01, S02E02, S02E01 again, `3/4` |
| Blitfin, a movie: `stop` | home; "No players found" while Blitfin runs on |
| Blit paused, listed and not: processor time over 4 s | 0.07 s and 0.13 s: the entry's thread does not show |

The marks these runs left on the Mac's test server were put back.
The container, its image and the scratch directory were removed afterwards.

## 2026-12-11, after `3858a45` (the display kept on, picture subtitles, a small window)

ADRs 0030, 0049 and 0050, the tree that became the commit after that one. The same host, a
fresh Arch container (mpv 0.42.0, sway 1.12, the NVIDIA card, 1920x1080), the Mac's test
server reached through a tunnel. Built without debugging information, on half the cores.
Format, lint and the build clean; 266 tests pass.

The display kept on (ADR 0030), by asking sway once a second whether a window asks for it
(`inhibit_idle` in its tree): `y`, `n`, or `-` where there is no window.

| Run | Result |
|---|---|
| Blit plays a clip, is paused 10 s in for 6 s, plays on, ends after 20 s | `--yyyyyyyyyyynnnnnnyyyy---`; at 13.8 s of the clip |
| Blitfin plays a movie, goes home 14 s in, plays what is selected there 8 s later | `--nyyyyyyyyyyyyynnnnnnnnnyyyyyyy---`; the second one's picture seen, 146 frames |
| the same, what goes over the wire | a place below the window made, the display asked for on the window's surface; both taken back on the way home; both made again for the second one |
| Blit, its window closed by the compositor | ends with 0; the asking, the place below the window and the picture's surface taken back |
| Blit told to quit with its window open | ends with 0 |

Subtitles that are pictures (ADR 0049), the last episode of the second season under a
limit of 100 000 bits a second, the server made to forget before each run:

| Run | Result |
|---|---|
| the French ones from the list | "French - PGSSUB (fra)", a track of the player's; three squares at 11 s, sharp, above the controls; kept `fra` |
| the German ones by controller | "German - DVDSUB (in the picture)"; three squares at 10 s in the converted picture, the controller's line above; kept `deu` |
| those, then the English ones of text | "English - SUBRIP (eng)"; kept `eng` |
| the key four times | "German - DVDSUB (in the picture)" |
| played as it is, the German ones | the track `deu`, the player's to draw: three squares at 11 s, sharp |

A small window above the others (ADR 0050), which is not for Linux:

| Run | Result |
|---|---|
| Blit, the key | the window as it was (1920 by 1080, as sway lays it out) |
| Blit, the quality list's button on a controller | no list |
| Blitfin, that list down to its end | "6 of 6: 1 Mbps": no row for it |

Seen on the way: every run ends with two errors from the window toolkit's own graphics
(`eglDestroyContext` and `eglTerminate`, code 0x3008), also one that only shows the grid.
They come as the program is already leaving and nothing follows from them.

What the keys are on (ADR 0051), the tree that became the commit after `0fbd13d`, built
again in the same container:

| Run | Result |
|---|---|
| a movie, the subtitles list, up, the pointer moved onto its last row | "1 of 3: None"; in a picture: a ring and the shade on that row, the shade alone under the pointer, the check on the English ones |
| home, the list of things to do, by controller | five rows, on the first; in a picture: a ring on it |
| "Switch user" at home | the form, on who signed in before (`on=0`); in a picture: the ring there, the caret in the password field, the button dim |
| from home, down, enter, a controller's button, to 17 s of the episode | "Spike Show S02E01 in 4 s"; in a picture: "Play now (RB)", "Stop after this (B)" |

The marks these runs left on the Mac's test server were put back.
The container, its image and the scratch directory were removed afterwards.

Blit's list, how a library is shown, and lists in a narrow window (ADRs 0053, 0034, 0050),
the tree at `fee4e66`, in a container made anew: built, formatted, 270 tests passed with
26 left out, lint clean. Blit with a folder of the scratch clip under several names:

| Run | Result |
|---|---|
| the folder, the keys one down, the pointer on the first row | 4 entries, three folders first, then the clip; a text file and a file whose name starts with a dot not among them; in a picture: the ring on the second row, the shade under the pointer, the keys named at the bottom |
| a folder of 80, to its end by controller | on "Film 080.mkv"; in a picture: the list at its end, "A open   B up a folder" |
| an empty folder | "nothing to play in this folder" |
| into a folder by the keys, its last file played, escape | the list of that folder, on that file |
| the same by controller, and back once more | the folder above, on the one left |
| the clip from the list | plays, 79 frames |
| the clip on the command line, escape | plays on, 121 frames |
| nothing given | the home folder, where there is no `Videos`: 0 entries |
| a folder that is not there | "No such file or directory", how it is used |

Blitfin, signed in to the Mac's test server through a tunnel, one settings folder:

| Run | Result |
|---|---|
| Movies narrowed to a genre, only what is unwatched | 1 item |
| run again, Movies | the same, 1 item |
| run again, the library of 120 | no genre there, unwatched ones only: 120 |
| Movies: any genre, a year, another order, everything | `order=added`, 2026, 3 items |
| run again, Movies | the same |
| Movies: any year | 3 items; nothing left in what is kept of narrowing |
| the screen made 400 by 225, an episode, the quality list by controller | in the table of ADR 0050: within the window at both ends, and the control bar's buttons, which this run changed |

The benchmark's tool (ADR 0054), the tree that became the commit after `3a13e3c`, with the
debug builds and runs of 8 seconds, to see that it works there and not for its numbers:

| Run | Result |
|---|---|
| Blit's list, Blit playing the clip | memory and the processor's share read from `/proc`; 192 frames, "decoded by nvdec", none left out |
| Blitfin signed in, at home, paging through the library, playing an episode | the same, with when the window was drawn and when home had items; 181 frames, none left out |
| the table | written under `docs/bench/` in the container, where it stayed |

Keeping the display on by asking the desktop (ADR 0030), the tree that became the commit
after `1cd027f`: built, formatted, lint clean, 271 tests passed with 26 left out, the new
one among them, with a bus of its own (`dbus-daemon` 1.16.6). Then Blit with the scratch clip, 16 seconds,
paused 8 seconds in for 4, on a bus of the run's own with a stand-in for a desktop's screen
saver that writes down what it is asked:

| Run | Result |
|---|---|
| under Wayland, nobody on the bus to answer | plays, ends with 0; "the desktop was not asked" at `BLIT_LOG=info`, once for each time it would have been |
| under Wayland, the stand-in on the bus | asked by "blit", "playing video", as playing starts; told 8 s later, at the pause; asked again 4 s later; told 4 s later, at the end |
| the same under X11 (sway's Xwayland) | the same four, 7, 4 and 4 s apart |
| no bus at all | plays, ends with 0; "not asked", the bus's address not there |

The marks these runs left on the Mac's test server were put back.
The container, its image and the scratch directory were removed afterwards.

## 2026-12-17, the tree that became `5c96081` (a Flatpak of each)

ADR 0056. Another machine: four cores of 2015 (an i5-6500T), Intel graphics that decode
H.264 and HEVC in eight bits, no desktop. A fresh, privileged Arch container (Flatpak
1.18.6, flatpak-builder 1.4.12, sway 1.12 without a screen at 1920x1080, Xwayland 24.1.15,
gnome-keyring 51.1), Flatpak's installation in the scratch directory, the runtime and SDK
(freedesktop 26.08) from Flathub, the Mac's test server reached through a tunnel. Nothing
was compiled outside Flatpak's SDK: format, lint and the tests are the Mac's (278 pass).

`tools/package/flatpak.sh` built both at the lowest priority, the program's part in eleven
minutes each: `Blitfin-0.1.0-x86_64.flatpak` of 12.5 MB and `Blit-0.1.0-x86_64.flatpak` of
10.2 MB, 50 and 40 MB installed. Three builds stopped before one went through, and a
fourth package built and did not play; ADR 0056 says over what.

Installed from the files, with a session bus of the run's own. Pictures of the screen were
taken from outside the sandbox, and the bus and the compositor asked from there.

| Run | Result |
|---|---|
| what Blitfin's package may do, as Flatpak reads it back | the network, `ipc`; Wayland, X11 as a fallback, PulseAudio; `dri`, `input`; to talk to `org.freedesktop.secrets` and `org.freedesktop.ScreenSaver`, to own `org.mpris.MediaPlayer2.blitfin.*` |
| Blit's | the same without the keyring, and the host's files to read |
| inside Blitfin's | 21 files: the program, libmpv, libass, libplacebo, uchardet, libXpresent, the entry, eight licence texts, four files of uchardet's for CMake, two of Flatpak's own; nothing the loader misses; FFmpeg from the runtime's codecs extension; `/dev/dri` and `/dev/input` there |
| Blitfin, nobody signed in | the form |
| signed in, tokens in a file | home: six rows, 20 pictures; the settings under `~/.var/app/dev.jcquintas.blitfin/config/blitfin` |
| plays the 1080p movie, 12 s | as it is, `vaapi`, 351 frames, none left out or late; `listed=true`, and `org.mpris.MediaPlayer2.blitfin.instance2` on the bus; the window asks the compositor for the display |
| signed in with the keyring's name taken away, then started again | "the sign-in could not be kept"; the form, with the name filled in |
| the same as packaged | one item in the keyring; home without a password |
| Blitfin with no Wayland to find | plays under X11 through Xwayland, `vo=gpu`, `vaapi`; the picture over the controls (ADR 0017) |
| the 4K movie, HEVC in ten bits | plays as it is, decoded by the processor (the card has no ten bits), 273 frames, none left out |
| the runtime's FFmpeg, asked from the sandbox | H.264, HEVC, AV1 (dav1d), VP8, VP9, MPEG-2, MPEG-4, VC-1; AAC, AC-3, E-AC-3, DTS, TrueHD, FLAC, Opus, Vorbis, MP3; the subtitles of text and both kinds that are pictures |
| Blit with a file | plays, `vaapi`, 298 frames in 10 s, none left out; `listed=true`, `org.mpris.MediaPlayer2.blit.instance2` on the bus; the window known as `dev.jcquintas.blit` |
| Blit with a folder, then `enter` | `screen=files`, the one clip; plays it |
| Blit writing beside the clip, from inside | refused: read-only |
| Blit with no Wayland to find | plays under X11; the window's class is `dev.jcquintas.blit` |
| the entry Blit's package gives a desktop | `flatpak run … --file-forwarding dev.jcquintas.blit @@ %f @@`, the kinds of files, `StartupWMClass` |
| a stand-in for a desktop's screen saver on the bus, Blit plays 8 s | asked by "blit", "playing video", as playing starts; told at the end |
| the same with the screen saver's name taken away | not asked; "the desktop was not asked" at `BLIT_LOG=info`; plays on |
| the same with Blitfin as packaged | asked by "blitfin", told at the end |
| `--shot` inside the sandbox | "no picture of the window: grim: No such file or directory"; the run goes on and ends with 0 |

Every run warns twice over asking the desktop's portal for settings, of which the
container has none, and once that GPUI found no font for `.SystemUIFont`; the text is
drawn all the same. Neither was compared with a run outside a Flatpak. Under X11 GPUI also
says it found no pointer, there being none.

Not tried: sound, a game controller (the machine's input devices are not the container's
to read), a desktop, a person. The marks these runs left on the Mac's test server were put
back. The container, its image and the scratch directory were removed afterwards.

## 2026-12-21, at `85c3ef8` (the Flatpaks with their icons)

ADR 0059. The machine of the Flatpaks before (four cores of 2015), and the same way: a
fresh, privileged Arch container (Flatpak 1.18.6, flatpak-builder 1.4.12, the runtime and
SDK freedesktop 26.08 from Flathub, `desktop-file-utils` for its checker, sway without a
screen at 1920x1080), Flatpak's installation in the scratch directory, the tree sent as an
archive of the commit. `tools/package/flatpak.sh` built both at the lowest priority: Blit
in 796 s with the runtime, mpv's parts and Rust, its own `cargo build --release` 8 min 35 s
of that; Blitfin in 763 s, its own 9 min 55 s. `Blit-0.1.0-x86_64.flatpak` is 10.2 MB and
`Blitfin-0.1.0-x86_64.flatpak` 12.6 MB, 40 and 50 MB installed, as before.

| Run | Result |
|---|---|
| the icon in what each build made | `files/share/icons/hicolor/scalable/apps/dev.jcquintas.<name>.svg`, 1291 bytes, and the same under `export/`; byte for byte the drawing in `tools/package/icons/` |
| the entry for a desktop in each build | `Icon=dev.jcquintas.blit`, `Icon=dev.jcquintas.blitfin`; `Exec=` as it was |
| `desktop-file-validate` on each entry: in `files/`, in `export/`, and installed | says nothing and ends with 0, all six times |
| each file installed with `flatpak install --user` | the icon among the installation's `exports/share/icons/hicolor/scalable/apps/`, a link that leads to the drawing; the entry in `exports/share/applications/` names it, its `Exec=` rewritten by Flatpak to `flatpak run ...` as before |
| Blit as packaged, nothing to play, `--check 4` | a first frame, `window 1916 by 1056`, `screen=files`, no items; ends with 1, as a list with nothing in it does |
| Blitfin as packaged, nobody signed in, `--check 4` | a first frame, `window 1916 by 1056`, `screen=sign-in`, nothing filled in; ends with 1, as the form does |

The same warnings as before: the portal has no settings, and no font for `.SystemUIFont`.

Not tried: signing in, playing anything, X11, and the icon where a desktop shows one, there
being no desktop. The files were not kept. The container, its image and the scratch
directory were removed afterwards, and the disk had as much free as before.

## 2026-12-26, at `0283183` (two windows in one group; Blit's list, how subtitles look, the typeface)

ADR 0071, 0053, 0068, 0069. The borrowed machine that also holds the Windows virtual
machine, idle that day: a fresh Arch container with the machine's `/dev/dri` (mpv 0.42.0,
sway without a screen at 1920x1080, so Wayland only, and `grim` for pictures of all of
it), the tree sent as an archive of the commit, both programs built there without debug
information at the lowest priority (`-j3`; Blitfin's last step 5 min, Blit after it 41 s;
toolchain, what cargo fetched and what was built came to 4.8 GB). The server was the Mac's
test server (Jellyfin 12.4.0), reached through a tunnel from the container's loopback, so
every request and all the media crossed the network between the two machines.

Two of Blitfin side by side, each signed in as another user, each with settings and a
cache of its own (`BLITFIN_SECRETS=file`). The first started a group from the list of
more; the second opened the same list five seconds later and joined the group it found
there; the first searched for the long film, opened its page and played it, paused after
fourteen seconds, played on four seconds later and went ten seconds ahead (`right`). The
second pressed nothing after joining. The film has its time and the number of its frame
in the picture, and `grim` took both windows in one picture.

| Run | Result |
|---|---|
| both, `--check 120` and `--check 117` | both end with 0; `method=Some(DirectPlay)`, `dropped=0 delayed=0` in each; the second says `together="<name>'s group" members=2` |
| before anything plays | the first: the sign with "1" beside the search, and under the pointer "Watching together", "Nobody else is here yet". The second: the list "Watch together", "Start a group" and the first's group with its name |
| the first searches | its window: the field with "Long", "Movies", one card; no sign and no face in the bar, as a search has it. The second's home: the sign with "2" |
| seven seconds into the film | both players, each with the sign and "2" at its top right: `00:00:06.583`, frame 158, in both |
| six seconds later | `00:00:12.583`, frame 302, in both |
| after the pause of four seconds, playing on | `00:00:16.125`, frame 387, in both (20.6 without the pause) |
| after `right` on the first | `00:00:35.333`, frame 848, in both |

The same frame in both windows in four pictures of four: a frame is a 24th of a second.
When the second's run ended, the first was told so and said it in its player.

Blit by itself, the same container:

| Run | Result |
|---|---|
| a folder, `--check 6` | exit 0, `screen=files at="/work/media" items=2 selected=Some("Shows")`; in the picture the folder's name in the narrow cut, "1 folder · 1 file", "in /work", the folder's row with its sign in the brand's colour and the sign that leads on, the file's with "353 kB" at its end, "Up" at the right |
| the same, `enter wait:1 enter` | `at="/work/media/Shows/Spike Show (2026)" items=2 selected=Some("Season 01")` |
| the episode with four subtitles, `s`, then `shift-s`, down to the list's last row, `up up enter down enter down enter` | before: "Line 10" white with a dark line around it. The list: "None", "English" ticked, "Portuguese", "French", "German"; under "Look" the six blocks of "Size", "Colour" with "Yellow", "Edge" with "Shadow", "Background" with "Dim". The line under it, and "Line 15" after the list went: yellow, no line around it, on a dim box, in mpv's own picture |

Archivo in all of these: the names of the programs in its wide cut, a film's and a
folder's name in capitals in the narrow one, the rest in the regular one, drawn from the
files the programs carry (the container had no Archivo of its own).

The warnings of every run here: no portal for settings, no accessibility bus.

Not tried: sound, a game controller, X11, a desktop, more than two in a group, a person.
The marks the runs left on the Mac's test server were put back and no group was left on
it. The container and the scratch directory were removed afterwards; the image stayed,
having been on the machine before.
