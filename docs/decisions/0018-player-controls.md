# 0018: Player controls

Status: accepted (2026-12-04). First real controls in the window both programs share
(ADR 0016). Applies ADR 0004 to it.

## Decision

- **Layout.** A bar along the bottom: pause, time, seek bar, length, volume when it is not
  full, mute, full screen. A line at the top says what plays and how; a problem gets its own
  line under it. Icons are six small SVG files built into the program
  (`crates/app/icons`, `crates/app/src/icons.rs`).
- **Keys are GPUI actions** (`crates/app/src/keys.rs`), bound in the key context `Player`:
  space pauses, left and right step 10 s, up and down change the volume by a twentieth, `m`
  mutes, `f` toggles full screen, escape leaves it. Being actions, they can be rebound later
  without touching the window.
- **Pointer.** A click on the picture pauses; a double click also toggles full screen (the pause
  it toggled twice is back where it was). The bar takes its own clicks: nothing behind it
  hears them.
- **The seek bar is its own view** (`crates/app/src/seek_bar.rs`) with its own state, the
  position, and says where the user wants to go as an event. A press on it starts a drag that
  is followed all over the window; playback seeks once, where the pointer is let go. While
  held, the bar shows where it would go. Seeking on every move would be a request per move
  against a server that converts.
- **The time under the pointer is said above the bar** (added 2026-12-10), while the pointer
  is over it or holds it: where a click would go. The bar keeps it, like the drag, and
  nothing is asked of the player by pointing.
- **Every one of these goes through the session as a command**, like everything else (plan
  §4.5). The window only works out the target.
- **A seek shows at once.** `PlaybackSession` takes the target as the position as soon as the
  command is applied, without waiting for the player, and forgets when the position was
  sampled. Two steps pressed in a row therefore add up, and the bar does not jump back while
  the player catches up.
- **The controls go away** three seconds after the last pointer move or key, while something
  plays. They stay while paused, loading, during a drag, and when there is a problem to read.
  A scripted run keeps them, so that its picture of the window shows them.
- **Render boundaries (ADR 0004).** Only the seek bar is a separate view. Nothing else in this
  window is expensive enough to cache, so the root still renders on every position report,
  four times a second. When something heavy sits next to the player (a queue, a now-playing
  bar over a library), it has to be a cached view; the position already lives in a view of its
  own for that.

## Verified

- Tests drive the real window code in GPUI's test window with the fake player
  (`crates/app/src/window.rs`): every key reaches the player as the right call, steps stop at
  both ends, a click on the bar seeks there without pausing, a drag seeks once on release
  even when let go outside the bar, a click on a button does only its own thing and the keys
  still work after it, and the controls hide, return and stay as described. Taking the click
  blocking out of the bar makes the button test fail.
- The time under the pointer (2026-12-10): a test moves the pointer a quarter along the bar
  and finds the time of that place said above the bar and around the pointer, no seek asked
  for, and nothing said once the pointer is off the bar. Only in the test window: the
  scripted check has no pointer.
- The scripted check can press keys halfway through (`--keys "right right"`), through GPUI's
  own key dispatch. With real mpv on macOS:

| Program | Stream | Keys | Result |
|---|---|---|---|
| Blit | file | `right right down` | 25.67 s after 6 s, volume 0.95, bar and icons over the picture |
| Blit | file | `space m` | paused at 2.73 s, muted; play icon and crossed speaker shown |
| Blit | file | `f` | window full screen (7680×3304), picture keeps its shape, bar along the bottom |
| Blitfin | direct | `right right right` | 37.12 s after 8 s |
| Blitfin | converted (HLS) | `right right right` | resumed near 78 s, 123.31 s after 14 s, length 6:00 |

## Not done, not verified

- No real pointer or keyboard was used: keys went in through GPUI's dispatch, clicks only in
  tests. Whether a click over the picture reaches GPUI on macOS, where the picture is a native
  view, was not tried by hand.
- (Linux on Wayland was run later; see ADR 0021.) On X11 the picture covers the bar
  (ADR 0017).
- The pointer is not hidden with the controls: GPUI has no cursor style for that at this pin.
- No volume slider, no speed. (Track menus came with ADR 0024, next and previous with
  0025, pictures on the bar with 0033.)
- A step forward near the end goes to the end, which ends the item.
