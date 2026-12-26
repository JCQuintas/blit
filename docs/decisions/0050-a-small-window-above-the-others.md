# 0050: A small window above the others, on macOS

Status: accepted (2026-12-11), for macOS; not seen by anybody yet (see below). Its row in
the options is called "Picture in picture" since 0078. Plan §6.3:
"always-on-top/PiP-style mini window where the platform allows".

## What the platforms allow

- **GPUI** (the pinned revision) puts a window above the others only when it is made
  (`WindowKind::Floating`), and only on macOS does that mean a level: on Wayland and X11 it
  says which window is the parent and nothing more. Nothing changes it afterwards.
- **macOS**: a window's level can be set at any time (`-[NSWindow setLevel:]`).
- **Wayland**: a program cannot ask. Which windows stay above is the compositor's and the
  user's to say (a window's menu in GNOME and KDE, a rule in sway).
- **X11**: a program can ask the window manager (`_NET_WM_STATE_ABOVE`). Not built: the
  picture covers the controls there (ADR 0017), and it takes a connection to the display
  that nothing here has.

## Decision

- **One switch for both**: the window made small and kept above the others, or put back
  as it was. Small is 400 points wide at most, in the shape the window has; back is the
  size it had. Where it sits is left alone.
- **`t`** does it. For a controller, whose buttons are all taken in the player, it is the
  **last row of the quality list** ("Small, above other windows"), as the switch for
  passing sound through is the last row of the audio list (ADR 0045). The pointer gets to
  it there too. The list and its button are there for that row alone where the source has
  no qualities, as in Blit.
- **Offered only where the platform has a way** (`on_top::ALLOWED`), which is macOS. Elsewhere
  the key does nothing and the row is not there.
- **Not in full screen**: the row is not there and the key does nothing. Going full screen
  from a small window puts it back as it was first.
- **A narrow window's control bar has no buttons for audio, subtitles and sound**: pause,
  the seek bar, the quality list (which has the way back) and full screen are left. With
  all of them the small window's seek bar was some 35 points wide. Their keys and a
  controller's buttons work as ever. Narrow is under 560 points, whatever made the window
  so: first it went by the small window alone, and on Linux, where a compositor lays
  windows out as it likes, one as narrow had the stub again.
- **A list is no higher than the window has room for above the control bar**, in any
  window, and scrolls to the row the keys are on. In the small window Blitfin's seven
  qualities ran out of the top, the row the keys were on with them; in a big one a file
  with dozens of subtitles would have.
- The level is set through the window's own `NSWindow`, as a scripted run's picture is
  taken through it (`shot::ns_window`).
- A scripted run now says how big the window ended up, and "above the others" where the
  window itself says so: `check: window 400 by 225, above the others`.

## Why not

- A second window made as `Floating`, with the player moved into it: the picture is tied
  to the window it was started in.
- A button of its own on the control bar: five are there already, and the bar of a small
  window is the one that has no room.
- The system's own picture-in-picture on macOS (`AVPictureInPictureController`): it wants
  the frames handed to it in a layer of its kind, which is another way to output video.

## Verification

2026-12-11, macOS. **The screen was locked while this was built**: a locked Mac draws no
window and makes none full screen, so no picture was taken and nobody saw the window. What
could be asked was asked of the window itself.

| Check | Result |
|---|---|
| test of the player's window | no key and no row where the platform has no way; by the key, 400 wide in the shape it had, and back; by a controller, the last row of the quality list, there for it alone, and the same row back; full screen puts a small window back first and offers no such row |
| Blit, a movie, no keys | `window 960 by 540` |
| `t` | `window 400 by 225, above the others` |
| `t t` | `window 960 by 540` |
| controller: the list's button, accept | `window 400 by 225, above the others` |
| the same twice | `window 960 by 540` |
| Blitfin, an episode, controller: the list's button, down to the end | the seventh row of seven, "Small, above other windows" |
| the same, then accept | `window 400 by 225, above the others`; plays on as it is, at the quality it had |

Gate: format, lint for both targets and the tests pass.

Later the same day, the screen unlocked, in pictures of Blit's window and on the real
screen:

| Check | Result |
|---|---|
| `t`, a picture | 400 by 225: heading and control bar fit, nothing on top of anything; the seek bar a stub between the two times |
| the same after the three buttons were left out there | the seek bar some 140 points wide; quality and full screen beside it |
| `t`, the list's button on a controller | the list over the bar, its one row ringed and checked, the controller's line under the heading |
| `t t`, a picture | 960 by 540 with all its buttons again |
| Blitfin, an episode, `t` | the same bar; nothing before or after it in the queue, so no buttons for those |
| the same, the list's button on a controller | seven rows: before, out of the window's top with the first row, the one the keys are on; after, within the window, on "Original", the rest scrolled to |
| the same, down six times | on the last row, ringed, in view |
| test: a list of 61 rows | within the window, the row the keys are on in view at either end |
| `t`, then `f` | `window 3840 by 1620`: full screen, not above the others |
| `f`, then `t` | full screen still |
| `t`, `f`, `f` | `window 960 by 540` |
| Linux, the screen made 400 by 225, Blitfin, an episode, the list's button on a controller | six rows within the window, on "Original"; the seek bar a stub, all five buttons beside it |
| the same, down to the list's end | on "1 Mbps", ringed, in view |
| the same after the bar went by the window's width | the seek bar some 140 points wide, quality and full screen beside it; on macOS the small window as before |

## Not done, not verified

- **Not seen**: whether the window really stays above another program's (a picture is of
  the one window; the level was read from the window itself). In `docs/qa-checklist.md`.
- A long list scrolls by the keys, a controller and the wheel; nothing shows how much of
  it is out of sight.
- **With full screen**, the key pressed while the window is still on its way into full
  screen is not guarded against.
- With something before and after in the queue, two more buttons are in a narrow bar and
  the seek bar is that much shorter. Not seen.
- Not above another program's full screen, and on one desktop ("space") only: that takes
  more than the level.
- Where it sits: wherever it was. A corner of the screen would be the usual place.
- Not kept: the next start is a window as ever.
- Linux: nothing, as said above; X11 could. Run there since (2026-12-11,
  `docs/linux-runs.md`): the key does nothing and no list has the row. Windows: nothing is
  built there (ADR 0005).
