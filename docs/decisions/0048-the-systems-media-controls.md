# 0048: The system's media controls and keys, through `souvlaki`

Status: accepted (2026-12-11), for macOS and Linux. Plan §6.5: "Media controls: MPRIS
(Linux), SMTC (Windows), Now Playing (macOS) — evaluate the `souvlaki` crate. Media keys".

## What was looked at

`souvlaki` 0.9.3 (MIT) does all three behind one interface: what plays and whether it is
paused go in, what the system asks for comes out.

| | For it | Against it |
|---|---|---|
| macOS | works on 27.2.1: the system has what it is told | built on `objc` 0.2 and `block` 0.1.6, next to the `objc2` family the window toolkit uses; `block` makes every build end with a warning that a later compiler will refuse it (a static of a type without values, rust-lang/rust#74840); and it reads where to seek to out of a private field by name, which ends the program if the field is not there |
| Linux | with its `use_zbus` feature it speaks to the bus through `zbus`, which the window toolkit brings along already: no C library | its thread looks for something to do every 10 ms for as long as it lives; and it fails loudly where there is no bus, or where the name is taken |
| Windows | there | wants the window's handle |

Writing the same by hand is about 150 lines for macOS (`objc2-media-player`), 250 for
Linux (`zbus`), and Windows again later.

## Decision

- **`souvlaki` it is, behind `platform::now_playing::NowPlaying`**, which is all the rest of
  the program sees of it. The lines against it are met where they can be, and the way out
  is one file: `objc2-media-player` for macOS the day `block` stops building, a service of
  our own on Linux if the thread's waking shows in the benchmark (plan §6.7).
  - A test fails on a macOS without the private field, before a user finds out.
  - On Linux nothing is started where the session has no bus, and each process takes a
    name of its own (`org.mpris.MediaPlayer2.blitfin.instance<pid>`), so two at once do not
    collide.
  - It lives only while the player's window part does: nothing wakes while browsing.
- **The system is told** the title, the length, the place and whether it is paused, when
  one of them changes; the place when it moved by a second or more. Nothing plays: stopped.
  Leaving the player takes the entry away.
- **What the system asks is asked as `CommandSource::MediaKeys`**: play, pause, toggle,
  next, previous, a place to go to, a step (ours where it does not say how far). Stop goes
  back where there is somewhere to go back to (Blitfin), and stops otherwise (Blit). A
  place or a step from outside goes no further than the end.
- **Both programs have it**, since it is in the player's window part. Blit still does not
  depend on the `jellyfin` crate.
- **A scripted run stays off the system's list** unless `BLIT_MEDIA_CONTROLS=1` asks: the
  machine it runs on may be playing somebody's music, and the keys would go to the run.
  It says `listed=true` when it is on it.

## Verification

2026-12-11, macOS 27.2.1.

| Check | Result |
|---|---|
| test of what is told | only what changed: what plays, paused or not, the place by a second or more |
| test, against the system | the private field is there, and is a double |
| test, against the system, run by hand (it lists the test for a moment) | the system's centre has the title, the length and the place; its state goes paused, playing, stopped |
| test of the player's window | toggle, play, pause, a place, steps of 15 s and of ours; a place and a step past the end stop at the end |
| Blit, a scripted run as usual | not listed |
| Blit, a scripted run with `BLIT_MEDIA_CONTROLS=1`, space | `listed=true`, paused |

On Linux the entry's thread did not show: paused for four seconds, Blit took no more
processor time listed than not (7 and 13 hundredths of a second, which is what one run
differs from the next by).

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- **Nobody pressed a media key**, and nobody looked at the system's own panel: a script
  cannot press one without the whole machine hearing it. `docs/qa-checklist.md` has it.
- Run on Linux since, on a session bus, asked through `playerctl` (`docs/linux-runs.md`,
  at `87600f5`). No desktop's own panel or media keys were tried there either.
- **Windows** holds nothing: the window's handle is not passed yet (ADR 0005).
- **The web** has the Media Session API; nothing uses it yet.
- No picture, and no name of a series or an artist: the title alone.
- The volume the system sets (MPRIS has one), an address to open, coming to the front and
  quitting are not taken.
- At a speed other than 1 the system's clock runs off until it is told again, a second
  later.
- At Blitfin's grid nothing is listed, so a media key there does nothing.
