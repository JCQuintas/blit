# 0030: Keeping the display on

Status: accepted (2026-12-10), for macOS; for Linux under Wayland since 2026-12-11 (below).
"Screensaver/sleep inhibit during playback" from plan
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
- **Under Wayland the compositor is asked, for the window's surface** (added 2026-12-11):
  the idle-inhibit protocol (`zwp_idle_inhibit_manager_v1`), over the picture's own
  connection to the display, which has the window's surface at hand
  (`player_mpv::WaylandVideo::keep_awake`, ADR 0017). On the same terms: while something
  plays and is not paused, and no longer once the player goes, whether the window stays
  (Blitfin back at its grid) or not. A compositor without the protocol is not asked, and
  nothing fails.
- **What the picture made under Wayland goes with it** (the same day): its surface and
  the surface's place below the window were left behind before, one more with every
  playback, for as long as the window lived.

## Verified

- A test asks the system (`pmset -g assertions`): the reason is not listed before, is listed
  while a `KeepAwake` lives, as `PreventUserIdleDisplaySleep` among others, and is gone after.
- Blit with real mpv on macOS: three seconds into playing, the system lists the process with
  `PreventUserIdleDisplaySleep` and `PreventUserIdleSystemSleep` named "playing video"; after
  space pauses it, nothing is listed; nor after it ends.

- Under Wayland (2026-12-11, sway 1.12, `docs/linux-runs.md`), the compositor asked once a
  second whether a window keeps the display on: Blit, not before its window is there, yes
  for the ten seconds it plays, no for the six it is paused, yes again, and the window
  gone at the end. Blitfin: yes while a movie plays, no for the nine seconds back at home,
  yes when the next thing plays. What went over the wire says the same: asked for the
  window's surface, taken back at the pause, at the way home and when the window is
  closed, where the picture's surface goes too.
- Closing the window as a user does, and quitting with the window open, both end the
  program with 0 there.

## Not done, not verified

- **X11 and Windows.** X11 needs the screen saver's D-Bus interface; Windows needs
  `SetThreadExecutionState`.
- **GNOME and KDE** were not tried: only sway. Whether their compositors take the asking
  is for a person to see (`docs/qa-checklist.md`).
- Nobody waited the ten minutes to see the display stay on; the system's own list is what was
  checked.
- Sound alone will want the machine kept awake but not the display. There is no sound-only
  playback yet.
