# 0030: Keeping the display on

Status: accepted (2026-12-10), for macOS. "Screensaver/sleep inhibit during playback" from plan
§6.5. It came up in earnest: during a long scripted session the Mac's display went to sleep,
after which the player drew nothing and no picture of the window could be taken.

## Decision

- **`platform::wake::KeepAwake`** says, for as long as it lives, that the display must stay on
  and the machine must not sleep for want of input. Dropping it gives that back.
- **The player holds one while something plays and is not paused**
  (`crates/app/src/window.rs`), and lets go of it when playback pauses, ends or is stopped. So
  a paused film lets the screen sleep as usual.
- **On macOS it is an activity begun with `NSProcessInfo`** (`beginActivityWithOptions:reason:`
  with idle display sleep and idle system sleep disabled), ended on drop. The system shows it
  as two power assertions under the reason given, "playing video".
- **Elsewhere it holds nothing yet**, and says so (`KeepAwake::holds`). mpv would do this by
  itself if it owned a window; drawing through its render API, it does not, so the program
  has to.

## Verified

- A test asks the system (`pmset -g assertions`): the reason is not listed before, is listed
  while a `KeepAwake` lives, as `PreventUserIdleDisplaySleep` among others, and is gone after.
- Blit with real mpv on macOS: three seconds into playing, the system lists the process with
  `PreventUserIdleDisplaySleep` and `PreventUserIdleSystemSleep` named "playing video"; after
  space pauses it, nothing is listed; nor after it ends.

## Not done, not verified

- **Linux and Windows.** Linux needs the idle-inhibit protocol on the window's Wayland surface
  (the player's second connection to the display is the place, ADR 0017) or the screen saver's
  D-Bus interface on X11; Windows needs `SetThreadExecutionState`.
- Nobody waited the ten minutes to see the display stay on; the system's own list is what was
  checked.
- Sound alone will want the machine kept awake but not the display. There is no sound-only
  playback yet.
