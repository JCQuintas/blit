# 0085: Where there are no keys nothing offers them, and a phone's player turns the screen

Status: accepted, 2026-12-27. Tried in the SDK's emulator (Android 16, its own turning
locked upright) and on a simulated iPhone (iOS 26.3). Not on a device.

## Context

From the app on a phone:

> we show "keyboard shortcuts" in the android app in multipel places, we should probably
> remove that from mobile/tv builds. We should also probably have a "turn video" button
> so that users can watch in full screen even if they dont have auto-rotate on

"Keyboard shortcuts" is a row of the list of more and of the player's options
(0067: where the line of keys is found by somebody who does not know its key). A phone
has no keys and a television's remote has arrows, and the row showed a line of keys
nobody there can press.

A phone held upright shows a film as a band across its middle. Whoever keeps the
phone from turning by itself, as many do, had no way to the whole screen: the app has
the whole screen already, so the player's button for that is not there
(`picture::can_fullscreen`).

What the programs people know do (0067's rule): YouTube's button for the whole screen
turns the phone's screen on its side whatever the phone's own turning is set to, and
back; VLC and MX Player have a button for turning on the player; Netflix, Disney+ and
Prime Video play on the side only. A button on the player, where the one for the whole
screen stands elsewhere, is the first of these.

## Decision

- **`platform::keyboard()` says whether there are keys to learn**: not in the app
  (`blitfinApp` on the page's window), nor in a page where a finger is the pointer
  (`pointer: coarse`), a phone's browser. Where it says no, the list of more and the
  player's options leave "Keyboard shortcuts" out, and what a touch brings up over a
  button of the player (its name, which a resting pointer gets) has no key after it.
  `?` stays bound: there is nothing to press it with.
- **The player's bar has "Turn sideways"** (`BarButton::Turn`, `bar=turn`, the sign
  `Icon::Turn`: a phone and an arrow) at its right end, where the button for the whole
  screen is elsewhere, and in a narrow window too, which is when it is wanted. It is
  there where `platform::turns()` says the screen can be turned: the app says
  (`blitfinApp.turns()`), yes on a phone and no on a television, on a big screen (from
  Android 16 an app is not asked there) and on an iPad. Pressed, the screen stands on
  its side whichever way the phone is held and whatever its turning is set to
  (`platform::turn(true)`, `blitfinApp.turn`); pressed again ("Turn back"), or when the
  player ends, it is the phone's again. It is a button of the bar, so the keys and a
  controller get to it as to the others (0081).
- **Android**: `setRequestedOrientation`, `SENSOR_LANDSCAPE` and back to `UNSPECIFIED`.
  **iOS**: while turned, on its side is the only way the page's controller lets the
  screen stand, and iOS goes there by itself; turned back, upright is asked for, since
  iOS stays where it is while that is still allowed.

## Known to be missing

- A page in a phone's browser does not turn: a browser turns a page only while it has
  the whole screen, and an iPhone's not at all.
- Turned back on an iPhone held on its side with its turning free, the screen stands
  upright until the phone is moved.
- A tablet is left to whoever holds it.
- A keyboard plugged in to a phone or a television finds its keys working and nothing
  that says so.

## How it was checked

| Run | Result |
|---|---|
| the gate (`cargo fmt`, `clippy`, `test`, and `clippy` for a browser and for Windows) | clean |
| emulator, phone, `user-rotation lock 0`: the player's bar | play, options, and the turn sign; touched: 2400 by 1080, the whole bar; touched again: 1080 by 2400 |
| the same, turned, then Android's "back" | the grid, upright |
| the same: the player's options, and the list of more | "Quality", "Speed", "Subtitle appearance"; "Search", "Play from the start", "Watch together", "Settings", "Switch user", "Sign out": no "Keyboard shortcuts" in either |
| simulated iPhone: `blitfinApp.turns()`, `turn(true)`, `turn(false)`, twice, asked from the page | `true`; 402 by 778, 750 by 382, 402 by 778, and again |
| the same: the turn sign touched in the player, then the player's arrow back | 750 by 382 with the whole bar; home, 402 by 778 |
